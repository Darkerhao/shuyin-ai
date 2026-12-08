use super::{
    publishing::TranscriptDraft,
    revision::{self, PublishingField},
    WritingContent,
};
use serde::Deserialize;
use serde_json::{Map, Value};

pub const VERSION: &str = "content-check-v6";
pub const PROMPT: &str = include_str!("../../../prompts/content-check-v6.md");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    verified: bool,
    reason: String,
    changes: Map<String, Value>,
    #[serde(default)]
    warnings: Vec<String>,
}

pub fn apply(raw: &str, base: &WritingContent, book: &str) -> Result<WritingContent, String> {
    let check: Check =
        serde_json::from_str(raw).map_err(|_| "内容校核必须返回结论和必要修改项。")?;
    if check.reason.trim().is_empty() || check.reason.chars().count() > 500 {
        return Err("内容校核缺少有效依据。".into());
    }
    if check.warnings.len() > 5
        || check
            .warnings
            .iter()
            .any(|warning| warning.trim().is_empty() || warning.chars().count() > 500)
    {
        return Err("音频内容提醒必须为1—500字，最多5条。".into());
    }
    if !check.verified {
        return Err(format!(
            "无法完成内容校核：{}。原稿和音频已保留。",
            check.reason.trim()
        ));
    }
    let fields = check
        .changes
        .keys()
        .map(|key| {
            let field: PublishingField = serde_json::from_value(Value::String(key.clone()))
                .map_err(|_| "内容校核包含不允许修改的字段。")?;
            if matches!(
                field,
                PublishingField::AudioPrompt | PublishingField::NarrationScript
            ) {
                return Err("内容校核不能改写实际音频指导。".to_string());
            }
            Ok(field)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let content = if fields.is_empty() {
        base.clone()
    } else {
        revision::revise(
            &serde_json::to_string(&check.changes).map_err(|e| e.to_string())?,
            base,
            &fields,
            book,
            None,
        )?
    };
    let mut value = serde_json::to_value(&content).map_err(|e| e.to_string())?;
    let object = value.as_object_mut().ok_or("发布材料结构无效。")?;
    object.remove("format");
    object.remove("narrationScript");
    let audio = object
        .remove("audioPrompt")
        .and_then(|v| v.as_str().map(str::to_owned))
        .ok_or("原音频指导缺失。")?;
    // Reuse the existing final publishing validation, including all three cover prompts.
    serde_json::from_value::<TranscriptDraft>(value)
        .map_err(|_| "发布材料结构不完整。")?
        .into_content(audio)?;
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> WritingContent {
        serde_json::from_value(serde_json::json!({"format":"publishing","title":"原标题","description":"原介绍","tags":"#读书 #主题 #理解","audioPrompt":"实际使用的指导，不可变","coverTitle":"封面标题","coverSubtitle":"书籍副标题","coverPromptLandscape":"4:3 横向场景","coverPromptPortrait":"3:4 纵向场景","coverPromptWidescreen":"16:9 宽阔场景","coverDesign":{"titleSize":136,"subtitleSize":50,"textColor":"#ffffff","subtitleColor":"#ffffff","accentColor":"#abcdef","backgroundColor":"#123456","overlayOpacity":0.7}})).unwrap()
    }
    #[test]
    fn keeps_consistent_content_and_only_applies_explicit_changes() {
        let mut value = serde_json::to_value(base()).unwrap();
        value["narrationScript"] = Value::String("已定稿的完整口播。".into());
        let original: WritingContent = serde_json::from_value(value).unwrap();
        assert_eq!(
            apply(
                r#"{"verified":true,"reason":"一致","changes":{}}"#,
                &original,
                "书"
            )
            .unwrap(),
            original
        );
        let changed = apply(
            r#"{"verified":true,"reason":"字幕谈的是阅读","changes":{"title":"阅读"}}"#,
            &original,
            "书",
        )
        .unwrap();
        let mut expected = serde_json::to_value(original).unwrap();
        expected["title"] = Value::String("阅读".into());
        assert_eq!(serde_json::to_value(changed).unwrap(), expected);
    }
    #[test]
    fn audio_quality_warnings_do_not_reject_valid_publishing_materials() {
        let original = base();
        let checked = apply(
            r#"{"verified":true,"reason":"发布文案与实际讲述一致","changes":{},"warnings":["04:30—05:14 的心理分析缺少章节依据，请在发布前试听。"]}"#,
            &original,
            "三国演义",
        )
        .expect("音频内容疑点应保留为提醒，不应中断已校核文案的制作");
        assert_eq!(checked, original);
    }

    #[test]
    fn rejects_rewritten_audio_invalid_content_and_extra_fields() {
        for raw in [
            r#"{"verified":true,"reason":"替换","changes":{"narrationScript":"换讲稿"}}"#,
            r#"{"verified":true,"reason":"替换","changes":{"audioPrompt":"换指导"}}"#,
            r#"{"verified":true,"reason":"","changes":{}}"#,
            r#"{"verified":true,"reason":"调整","changes":{"title":""}}"#,
            r#"{"verified":true,"reason":"调整","changes":{"coverPromptWidescreen":"4:3错误"}}"#,
            r#"{"verified":true,"reason":"一致","changes":{},"passed":true}"#,
            r#"{"reason":"无法核对","changes":{}}"#,
            r#"{"verified":false,"reason":"字幕缺少有效讲述","changes":{}}"#,
            r#"{"verified":false,"reason":"不能确定","changes":{"title":"猜测标题"}}"#,
            r#"{"verified":false,"reason":"缺少可核对的讲述","changes":{},"warnings":["人物心理推断待试听"]}"#,
            r#"{"verified":true,"reason":"一致","changes":{},"warnings":"未试听"}"#,
            r#"{"verified":true,"reason":"一致","changes":{},"warnings":["  "]}"#,
            r#"{"verified":true,"reason":"一致","changes":{"audioPrompt":"换指导"},"warnings":["仅提醒"]}"#,
        ] {
            assert!(apply(raw, &base(), "书").is_err());
        }
        for warnings in [
            serde_json::json!(["疑".repeat(501)]),
            serde_json::json!(vec!["疑点"; 6]),
        ] {
            let response = serde_json::json!({"verified":true,"reason":"一致","changes":{},"warnings":warnings});
            assert!(apply(&response.to_string(), &base(), "书").is_err());
        }
    }
}
