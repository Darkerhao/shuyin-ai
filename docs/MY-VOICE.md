# 我的声音：单人讲稿配音

## 当前规则（2026-11-30）

一键生成已增加完整正式讲稿，可直接朗读或带入本地配音；讲稿上限提高为30000字。以下2026-11-29的5000字及不自动写稿描述是历史范围，当前实现与验收以 [正式讲稿验收](NARRATION-SCRIPT.md) 为准。

## 本轮范围与验收

将用户已确认的 Qwen3-TTS 本地音色接入「内容创作 → 音频制作」，用于单人科普等正式讲稿。用户输入完整台词，先保存草稿，再主动开始合成。生成文件登记为本书/本章的音频素材，复用播放器与现有「视频制作」入口。

验收：音色可导入并在重启后复用；讲稿独立暂存；启动后切页继续执行；进度可读并可取消；失败/取消不登记半成品且保留讲稿；成功只登记一次；章节隔离；备份恢复与删除在生成中受保护；可从成果直接进入视频制作。以真实本地模型验证短稿，较长讲稿分段测试另记范围。

## 最小实现

- 使用现有 `ai_tasks`（kind=`local_narration`）冻结文本和配置，保存状态与结果，不新增另一套任务表。`app_settings` 保存本机运行路径，个人音色复制到应用本地数据目录，不嵌入代码或发布包。
- 迁移 v26 仅增加 `editor_drafts.kind='narration'`，复用原草稿服务。复用已有任务恢复、工作流概览、语音完成通知、素材登记和原生进程取消机制。
- 唯一 SpeechProvider 为本地 Qwen3-TTS；固定应用内 Python worker，离线读取模型和 safetensors 音色。不执行配置提供的脚本，不上传录音，不自动下载模型。
- Windows 为本轮支持范围。Python/模型/FFmpeg 为独立运行环境，导入本机配置后保存路径；设置无效时明确提示。音色只导入安全张量与元信息。
- 讲稿上限 5000 字，按句分为不超过 220 字的段落，模型一次加载、各段复用同一音色。合成完成后统一响度，检查 WAV 后事务登记成品；取消终止整个子进程树。
- 本轮只接正式台词到配音，不将 NotebookLM 的“音频生成提示词”误作朗读文本，不扩展为自动科普写稿或改变现有一键制作的音频来源。

新增用户能力按 feat/minor 判断，版本由发布流水线统一管理，不手动升版本。实施与实际验证结果如下。

## 使用方式

在包含本功能的新版桌面程序中打开书籍或章节的「内容创作 → 音频制作」。首次导入本机配置 JSON，字段为 `pythonPath`、`modelPath`、`profilePath`、`ffmpegPath`，均为绝对路径；`profilePath` 为 safetensors，同目录同名 JSON 提供 model/reference_text。然后填写标题和正式讲稿，或导入 UTF-8 TXT/Markdown，点击「用我的声音生成」。

本次用户配置已生成在忽略目录 `output/narration-integration/my-voice-config.json`。音色由应用复制进独立 voices 子目录；成功音频以「配音标题-我的声音.wav」登记，历史音频仍可从素材列表选择。只有生成成功且事务落库才播放任务完成提醒。

模型与个人音色不纳入仓库、发行包或常规完整备份；完整备份包含已登记配音成品、讲稿草稿与任务记录。迁移机器时需另行保留个人音色并重新导入本机路径。未实现音色训练、云端上传或多角色对话。

## 实际验证

- `npm run build`：TypeScript 与生产构建通过。存在原有的 bundle 大小提醒。
- `npm run lint`：通过。
- `npx vitest run --maxWorkers=2`：39 个文件、574 项通过；包含讲稿先保存后启动、保存失败不生成、配置缺失/任务互斥、章节成果入口等。
- `python tests/narration-worker.test.py`：4 项通过，含分段不漏字、长句边界、输入长度和 FFmpeg JSON 后追加日志的回归。
- `cargo test --manifest-path src-tauri/Cargo.toml --locked --lib`：最终347项通过、3项按设置忽略，包含章节隔离、提交失败事务回滚、旧版本迁移、重启恢复与备份保护。
- `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings`：通过。
- 显式执行 `narration_live_local_provider_imports_and_registers_audio -- --ignored --nocapture`：真实本人音色、本地模型、Rust 进程控制、响度、素材登记通过（80.15 秒）。结果与音轨检查保存在 `output/narration-integration/native`，成品 5.2 秒，音频检查 0 失败，仅可选章节/内嵌字幕提醒。
- 显式执行 `cancelling_video_worker_terminates_its_descendants -- --ignored --nocapture`：复用进程控制的真实后代终止测试通过。
- ego-browser 使用真实组件及模拟 IPC：保存/生成/停止/刷新恢复通过；1120、800、390 像素无横向溢出、页面错误为0，已检查截图。这项不冒充原生模型验收。
- `cargo build --manifest-path src-tauri/Cargo.toml --locked --bin shuyin-ai`：通过。以独立 identifier `com.shuyin.desktop.narration-check` 启动真实桌面，依次通过原生 Tauri IPC 导入本人音色、建验收项目、保存讲稿、取消首个任务、再生成9.28秒配音、登记音频、获取播放器可用路径、保留讲稿并跳回音频制作页。`desktop-receipt.json` 记录完整10步，数据库v26。验收程序已关闭，没有覆盖正式安装文件。成品音频检查同样0失败。

已修复本轮真实发现的问题：FFmpeg 响度报告后追加日志造成 JSON 解析失败；Windows 重定向应用数据目录在 C/D 盘之间进行原子重命名失败，现统一解析真实目录。旧版本数据库回归夹具同时恢复 v26 之前的草稿约束，保持严格的 schema 验证。

现有限制：Windows CPU 运行；支持最多5000字分段，当前实际模型验收以短稿为准，不承诺5000字端到端时长与质量。上述证据对应本地源码与隔离桌面构建；正式安装包发布、升级和安装版验收以发布流水线及实际安装结果为准。

## 跨平台构建修复（2026-11-29）

`narration.rs` 在所有平台参与编译，成功分支引用 `Completion::Audio`；该枚举项此前仅在 Windows 定义，导致 macOS arm64、macOS x64 与 Linux 编译报 E0599。移除枚举项上过时的 `#[cfg(windows)]`，使完成事件协议在各平台一致。本地配音仍由 `NarrationSettings::validate` 限制为 Windows，不扩大功能支持范围。

本次只修改事件枚举，不变更数据库、依赖或发布流程，版本影响为 fix/patch。现有发布矩阵的 Rust 检查直接覆盖该编译问题，无需增加重复的平台判断。

验证记录：

- 忽略目录 `output/completion-platform-check` 中的最小编译夹具直接引入实际 `completion.rs`，仅替代桌面事件发送器和封面数据类型，使用与配音成功分支相同的调用。执行 `cargo check --manifest-path output/completion-platform-check/Cargo.toml --locked --offline --target <target>`，目标分别为 `x86_64-pc-windows-msvc`、`aarch64-apple-darwin`、`x86_64-apple-darwin`、`x86_64-unknown-linux-gnu`：修复前 Windows 通过，另外三项报同一 E0599；修复后四项全部通过。修复前首次生成夹具锁文件时未传 `--locked`。
- `npm run check:rust`：Windows 下格式检查与全部目标 Clippy 通过。
- `npm run test:rust`：Windows 下 347 项通过、0 失败，3 项依赖真实环境的测试按原设置忽略；测试使用独立临时目录。
- `npx vitest run tests/voice-reminders.test.ts tests/narration.test.ts`：2 个文件、22 项通过。

以上跨目标检查验证报错模块的类型与条件编译，不等于在 macOS/Linux 上完整构建或安装。完整安装包仍须在包含修复提交的新发布流水线中验证；重跑旧源码不能修复此错误。

## 长稿单段异常偏长修复（2026-11-29）

实际失败任务的讲稿为5000字，已切成25段，前10段合成409.2秒音频；第11段只有193字，却触发单段音频达到160秒的检查。该检查针对生成音频时长，不是CPU运行耗时，也不是整篇讲稿超过5000字。错误原文“请缩短讲稿”不足以反映实际问题。

本机 `qwen-tts 0.1.1` 的推理源码与本次取得的上游当前源码一致，`generate_voice_clone` 默认 `non_streaming_mode=False`。原 worker 强制改为 `True`，切换了 Base/ICL 模式中参考声音与讲稿的条件对齐方式。本轮恢复该模型默认的 `False`；这不改变应用按段合成、离线运行与成品归档方式。讲稿仍最多5000字，每段仍最多220字，生成上限仍为2048个语音token，160秒异常音频检查保持有效。

同时补齐错误回传：每段失败标明段号、总段数、字数和原始原因；worker 以非零退出码结束，并通过任务原有 `output.json` 返回 `error`。Rust 优先显示该明确错误，完整依赖日志和 traceback 仍保存在 `output.log`；worker 未能写出错误报告时保留进程错误。失败仍保留原讲稿，不登记半成品。不改变数据库、依赖、音色、模型文件或共享视频进程协议，版本影响为 fix/patch，不手动升版本。

本轮实际验证：

- `python -B tests/narration-worker.test.py`：9项通过；新增默认对齐参数、160秒异常保护、恰好5000字分段不丢字、段落错误上下文及子进程结构化错误回传。错误回传与对齐参数测试均先确认在修复前失败。
- `cargo test --manifest-path src-tauri/Cargo.toml --locked --lib`：349项通过，3项依赖真实环境的测试按设置忽略；含新增的明确错误与进程错误保留测试。
- `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings`、`cargo fmt --manifest-path src-tauri/Cargo.toml --check`、`cargo build --manifest-path src-tauri/Cargo.toml --locked --bin shuyin-ai`：通过。
- `npm run lint`、`npm run build`：通过；生产构建仍有原有的bundle大小提醒。`npx vitest run tests/narration.test.ts tests/voice-reminders.test.ts --maxWorkers=2`：22项通过。
- `cargo test --manifest-path src-tauri/Cargo.toml --locked --lib narration_live_local_provider_imports_and_registers_audio -- --ignored --nocapture`：使用本人本机音色、模型和隔离数据库，通过真实Rust进程启动、音频处理、素材登记与成功状态检查，耗时75.19秒。成品5.36秒、48kHz、单声道、16-bit PCM，无满幅削波采样；原生任务固定脚本与最终源码逐字节一致。
- 原失败的193字不改写，按此前10段的5088个语音帧及10个结束信号重放CPU采样状态；该采样状态重放方法已与真实生成前后RNG状态核对。两组对照的初始RNG状态5056字节完全相同，只改变对齐参数：旧 `True` 路径耗尽2048个语音token，末token为125而非结束token2150，产生163.76秒音频并复现原错误；恢复默认 `False` 后为551个token、44秒音频，并自然发出结束信号。旧路径此次耗时1064.02秒，新路径284.14秒，音频时长与CPU运行耗时应区别理解。另一次独立启动旧参数生成同段也曾正常得到40.88秒，因此不能把这193字判为必然过长。比较断言、音频、转写和日志等诊断证据位于忽略目录 `output/narration-generation-check`，汇总为 `comparison.json`。

本轮未重新生成完整25段，也未替换正在运行的正式安装程序；长稿全程质量、具体人名数字发音、正式安装包升级及重试仍须分别验收。已有失败任务的固定脚本不自动改写，修复在包含本次worker的新桌面构建中新建配音任务时生效。
