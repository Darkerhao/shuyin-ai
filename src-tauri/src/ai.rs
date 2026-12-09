use serde::{Deserialize, Serialize};
use std::{collections::HashMap, future::Future, pin::Pin, sync::Mutex, time::Duration};
use tokio::sync::watch;

pub mod content_check;
pub mod diagnostics;
pub mod images;
pub(crate) mod preview;
pub mod publishing;
pub mod revision;
mod stream;
pub const PROMPT_VERSION: &str = "publishing-v16";
pub const SYSTEM_PROMPT: &str = include_str!("../../prompts/publishing-v16.md");
pub const TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "format", rename_all = "lowercase", deny_unknown_fields)]
pub enum WritingContent {
    Markdown {
        text: String,
    },
    List {
        items: Vec<String>,
    },
    Publishing {
        title: String,
        description: String,
        #[serde(default)]
        tags: String,
        #[serde(rename = "narrationScript", default)]
        narration_script: Box<str>,
        #[serde(rename = "audioPrompt")]
        audio_prompt: String,
        #[serde(rename = "coverTitle", default)]
        cover_title: String,
        #[serde(rename = "coverSubtitle", default)]
        cover_subtitle: String,
        #[serde(rename = "coverPromptLandscape", default)]
        cover_prompt_landscape: Box<str>,
        #[serde(rename = "coverPromptPortrait", default)]
        cover_prompt_portrait: Box<str>,
        #[serde(rename = "coverPromptWidescreen", default)]
        cover_prompt_widescreen: String,
        #[serde(
            rename = "coverDesign",
            default,
            skip_serializing_if = "Option::is_none"
        )]
        cover_design: Option<Box<publishing::CoverDesign>>,
    },
}
impl WritingContent {
    pub fn validate(&self, kind: &str, count: Option<usize>) -> Result<(), String> {
        let valid = match (kind, self) {
            (
                "publishing",
                Self::Publishing {
                    title,
                    description,
                    tags,
                    audio_prompt,
                    narration_script,
                    cover_title,
                    cover_subtitle,
                    cover_prompt_landscape,
                    cover_prompt_portrait,
                    cover_prompt_widescreen,
                    cover_design,
                },
            ) => {
                cover_design
                    .as_ref()
                    .is_none_or(|design| design.validate().is_ok())
                    && !title.trim().is_empty()
                    && title.chars().count() <= 30
                    && !description.trim().is_empty()
                    && description.chars().count() <= 1000
                    && narration_script.chars().count() <= crate::narration::MAX_SCRIPT_CHARS
                    && !audio_prompt.trim().is_empty()
                    && audio_prompt.chars().count() <= 20_000
                    && [
                        (tags.as_str(), 500),
                        (cover_title, 30),
                        (cover_subtitle, 60),
                        (cover_prompt_landscape.as_ref(), 2000),
                        (cover_prompt_portrait.as_ref(), 2000),
                        (cover_prompt_widescreen, 2000),
                    ]
                    .iter()
                    .all(|(value, limit)| value.chars().count() <= *limit)
            }
            ("outline" | "script", Self::Markdown { text }) => {
                !text.trim().is_empty() && text.chars().count() <= 100_000
            }
            ("titles" | "descriptions" | "hashtags", Self::List { items }) => {
                !items.is_empty()
                    && items.len() <= 20
                    && count.is_none_or(|n| n == items.len())
                    && items
                        .iter()
                        .all(|s| !s.trim().is_empty() && s.chars().count() <= 10_000)
            }
            _ => false,
        };
        if valid {
            Ok(())
        } else {
            Err("内容结构、数量或长度不符合要求，原有版本未修改。".into())
        }
    }
}
pub fn validate_kind(kind: &str) -> Result<(), String> {
    if matches!(
        kind,
        "publishing" | "outline" | "script" | "titles" | "descriptions" | "hashtags"
    ) {
        Ok(())
    } else {
        Err("不支持的创作类型。".into())
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiError {
    pub code: String,
    pub message: String,
}
impl AiError {
    pub fn new(code: &str, message: &str) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
    pub fn database(message: String) -> Self {
        Self::new("storage", &message)
    }
}

pub fn normalize_base_url(value: &str) -> Result<String, String> {
    let url = reqwest::Url::parse(value.trim()).map_err(|_| "服务地址不是有效的 URL。")?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if (url.scheme() != "https" && !(url.scheme() == "http" && local))
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("请使用 HTTPS 服务地址（本机服务可用 HTTP），地址中不能包含密钥、账号、查询参数或片段。".into());
    }
    Ok(url.as_str().trim_end_matches('/').to_string())
}

#[derive(Clone)]
pub struct TextRequest {
    pub base_url: String,
    pub provider_name: String,
    pub model: String,
    pub reasoning_effort: Option<String>,
    pub retry_count: u8,
    pub key: Option<String>,
    pub system: String,
    pub user: String,
}
pub trait TextProvider {
    fn generate(
        &self,
        request: TextRequest,
    ) -> Pin<Box<dyn Future<Output = Result<String, AiError>> + Send + '_>>;
}
type ContentObserver = dyn Fn(&str) + Send + Sync;
pub struct OpenAiCompatible<'a> {
    client: reqwest::Client,
    on_content: Option<Box<ContentObserver>>,
    diagnostics: Option<diagnostics::Context<'a>>,
}
impl OpenAiCompatible<'_> {
    pub fn observed<'db>(
        self,
        database: &'db crate::database::Database,
        task: Option<&str>,
        stage: &str,
    ) -> OpenAiCompatible<'db> {
        OpenAiCompatible {
            client: self.client,
            on_content: self.on_content,
            diagnostics: Some(diagnostics::Context {
                database,
                task: task.map(str::to_string),
                stage: stage.into(),
            }),
        }
    }
    pub fn with_content_observer(
        mut self,
        observer: impl Fn(&str) + Send + Sync + 'static,
    ) -> Self {
        self.on_content = Some(Box::new(observer));
        self
    }
    pub fn new(timeout: Duration, base_url: &str) -> Result<Self, AiError> {
        let mut builder = reqwest::Client::builder()
            .timeout(timeout)
            .connect_timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never());
        // Local model services must stay local even when HTTP_PROXY is configured.
        let local = reqwest::Url::parse(base_url)
            .ok()
            .is_some_and(|url| matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")));
        if local {
            builder = builder.no_proxy();
        }
        let client = builder
            .build()
            .map_err(|_| AiError::new("network", "无法初始化网络客户端。"))?;
        Ok(Self {
            client,
            on_content: None,
            diagnostics: None,
        })
    }
}
fn network_error(error: reqwest::Error) -> AiError {
    if error.is_timeout() {
        AiError::new("timeout", "模型请求超时，请检查服务后手动重试。")
    } else {
        AiError::new("network", "无法连接模型服务，请检查网络、证书和服务地址。")
    }
}
impl TextProvider for OpenAiCompatible<'_> {
    fn generate(
        &self,
        request: TextRequest,
    ) -> Pin<Box<dyn Future<Output = Result<String, AiError>> + Send + '_>> {
        Box::pin(retry(request.retry_count, move || {
            let request = request.clone();
            async move {
                if let Some(observe) = &self.on_content {
                    observe("");
                }
                self.generate_once(request).await
            }
        }))
    }
}

// Retrying lives here only: callers retain cancellation and persist only the final result.
async fn retry<T, F, Fut>(count: u8, mut attempt: F) -> Result<T, AiError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, AiError>>,
{
    for retried in 0..=count {
        match attempt().await {
            Err(error)
                if matches!(
                    error.code.as_str(),
                    "network" | "timeout" | "rate_limit" | "server"
                ) && retried < count =>
            {
                tokio::time::sleep(Duration::from_secs((2_u64 << retried.min(4)).min(30))).await;
            }
            result => return result,
        }
    }
    unreachable!("the final attempt always returns")
}

impl OpenAiCompatible<'_> {
    async fn generate_once(&self, request: TextRequest) -> Result<String, AiError> {
        let mut log = diagnostics::Call::start(
            self.diagnostics.as_ref(),
            &request.model,
            &request.provider_name,
        )?;
        let result = async {
            let mut body = serde_json::json!({"model":request.model,"messages":[
                {"role":"system","content":request.system}, {"role":"user","content":request.user}
            ],"stream":true,"stream_options":{"include_usage":true}});
            if let Some(effort) = request.reasoning_effort {
                body["reasoning_effort"] = effort.into();
            }
            let response = self
                .post_response(
                    &request.base_url,
                    "chat/completions",
                    request.key,
                    body,
                    &mut log,
                )
                .await?;
            if response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| {
                    v.split(';')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .eq_ignore_ascii_case("text/event-stream")
                })
            {
                return stream::read(response, &mut log, self.on_content.as_deref()).await;
            }
            // Some compatible services return a complete JSON response even with stream=true.
            let data = Self::read_json(response, 2_000_000).await?;
            log.usage(&data["usage"]);
            let choice = &data["choices"][0];
            if choice["finish_reason"].as_str() != Some("stop") {
                return Err(AiError::new(
                    "incomplete",
                    "模型输出未完整结束或被拒绝，未保存。请调整资料后重试。",
                ));
            }
            let content = choice["message"]["content"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
                .ok_or_else(|| AiError::new("invalid_response", "模型未返回可用文本。"))?;
            if let Some(observe) = &self.on_content {
                observe(&content);
            }
            Ok(content)
        }
        .await;
        log.finish(&result)?;
        result
    }
}

impl OpenAiCompatible<'_> {
    async fn post_response(
        &self,
        base_url: &str,
        endpoint: &str,
        key: Option<String>,
        body: serde_json::Value,
        log: &mut diagnostics::Call<'_>,
    ) -> Result<reqwest::Response, AiError> {
        let mut call = self
            .client
            .post(format!("{base_url}/{endpoint}"))
            .json(&body);
        if let Some(key) = key.filter(|s| !s.is_empty()) {
            call = call.bearer_auth(key);
        }
        let response = call.send().await.map_err(network_error)?;
        log.response();
        let status = response.status().as_u16();
        if !response.status().is_success() {
            // Never surface provider response bodies/headers: some gateways echo secrets.
            return Err(match status {
                401 => AiError::new(
                    "authentication",
                    "模型服务认证失败（HTTP 401），请检查当前服务的 API Key 是否有效。",
                ),
                403 => AiError::new(
                    "forbidden",
                    "模型服务拒绝本次请求（HTTP 403）。请检查模型权限或联系服务商排查访问限制；连接测试成功不代表生成请求一定获准。",
                ),
                429 => AiError::new("rate_limit", "模型服务限流或额度不足，请稍后重试。"),
                408 | 504 | 524 => AiError::new(
                    "timeout",
                    &format!("模型服务网关等待响应超时（HTTP {status}）。请稍后手动重试；若持续出现，请联系服务商检查上游耗时和网关超时限制。"),
                ),
                300..=399 => AiError::new(
                    "redirect",
                    "服务返回重定向，请直接配置最终可信的 API 地址。",
                ),
                500..=599 => AiError::new(
                    "server",
                    &format!("模型服务暂时不可用（HTTP {status}），请稍后重试。"),
                ),
                _ => AiError::new(
                    "http",
                    &format!("模型服务返回 HTTP {status}，请检查地址与模型配置。"),
                ),
            });
        }
        Ok(response)
    }

    async fn post_json(
        &self,
        base_url: &str,
        endpoint: &str,
        key: Option<String>,
        body: serde_json::Value,
        limit: usize,
        log: &mut diagnostics::Call<'_>,
    ) -> Result<serde_json::Value, AiError> {
        Self::read_json(
            self.post_response(base_url, endpoint, key, body, log)
                .await?,
            limit,
        )
        .await
    }

    async fn read_json(
        mut response: reqwest::Response,
        limit: usize,
    ) -> Result<serde_json::Value, AiError> {
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(network_error)? {
            if body.len() + chunk.len() > limit {
                return Err(AiError::new("invalid_response", "模型响应过长，未保存。"));
            }
            body.extend_from_slice(&chunk);
        }
        let data: serde_json::Value = serde_json::from_slice(&body)
            .map_err(|_| AiError::new("invalid_response", "模型服务未返回有效 JSON。"))?;
        Ok(data)
    }
}

/// Transient cancellation signals only; SQLite remains the authority for task status.
#[derive(Default)]
pub struct ActiveTasks(pub Mutex<HashMap<String, watch::Sender<bool>>>);

#[cfg(test)]
pub(crate) mod tests;
