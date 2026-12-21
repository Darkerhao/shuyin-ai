# 自动制作背景图文视频

更新于 2026-12-21。

## 使用与范围

在「自动制作并准备发布 → 视频制作方式」选择「背景图文视频」，然后按原流程确认模型、账号、合集并启动。默认仍为动画视频；背景图文方式隐藏动画主题控件，未完成任务显示并锁定本次保存的方式。

整书和章节都沿用创作方案 → 原声音频 → 字幕识别与 AI 校对 → 文案校核 → 三尺寸封面 → 视频合成 → 发布准备。背景图文不生成分镜，复用本次成功生成的 16:9 AI 图片，沿用用户预设字幕样式与原音频完整时长。没有新增生图请求或依赖。

「AI 背景 + 本地排字」复用无字图片，按视频版式绘制校核后的封面文案。「AI 整图封面」使用含文字的整图，视频中保留这些文字。最终发布仍由用户确认。选择背景图文后，可直接设置字幕字号（48—120px）、靠下／居中、文字颜色、效果颜色、加粗及描边／投影／底板／纯文字，边调整边预览。新建任务默认使用 72px 靠下暖白字和黑色投影。沿用已有视频或自动配置时使用已保存的样式，可在字幕设置中选择「暖白」和「投影」。自动制作启动前用示例文案预览正文布局。

## 典藏蓝金视频版式

- 无字背景使用半透明深蓝渐变。左上品牌与右上书名对齐，暖白书名配浅金书名号，书名留空时隐藏。底部只显示字幕和进度线。封面栏目仅用于封面，旧视频计划中的栏目在重新渲染时也会略去。手动编辑可用换行指定主标题断句。
- 开场的柔金主标题与灰白章节副标题依次淡入。第 5 秒起，主标题在 1.5 秒内平滑缩小 27%，不透明度降至 90%。主标题最多两行，超宽时用省略号，过渡中保持相同断句。
- 靠下字幕区与进度线相距 42px。居中字幕优先在画面左侧垂直居中，当前字号两行容纳不下时使用全宽字幕区。换行时优先保留完整的《书名》，超过两行仍提示校对或调整字号。
- 铺满时背景向右侧焦点缓慢推近约 3%，用时 30 秒，再用 30 秒拉远。完整显示时保留全图。暗金进度线按完整音频时长推进。试片从对应时刻开始，界面中的线长仅作示意。
- 手动静态图文选图时，优先读取本书或本章同一背景的最新封面文案，否则使用章节名或书名。可展开「编辑视频标题与书名」调整。已知 AI 整图和本项目导出的封面跳过叠字，外部带字图片可手动关闭蓝金。旧版视频可在制作设置勾选「典藏蓝金」后用原字幕制作新版。

## 实现与数据

- 手动选图时，`video_cover_text` 按文件的规范路径匹配本书导出封面和带字 AI 整图。导出目录使用别名或 Windows 路径大小写变化时，重新导入同一张图也会跳过叠字。历史记录中的文件缺失时继续检查其他候选。
- `AutomationSetup.vue`、`services/automation.ts` 增加 `videoMode` 请求与任务回显；`AutomationTasks.vue` 在背景图文任务中显示「准备背景图文画面」「图文与成片」。
- `automation.rs` 新建环境检查使用本次选择；背景图文在封面完成后的原 storyboard 阶段直接准备渲染，不调用分镜生成。
- 自动字幕早于图片生成，继续复用原 `VideoWork::Transcript` 和校对逻辑。`video_commands.rs` 的音频 probe 使用自动任务选择的模式，因此背景图文不要求动画主题或 WebGL2。手动任务使用自身计划模式。
- `database/automation.rs::prepare_automation_render` 事务内验证字幕及三尺寸封面，将同一视频任务转换为 static，绑定宽屏图片、章节范围、文件 SHA-256 和启动时冻结的字幕样式，同时保存渲染摘要与推进阶段。失败或过期代次全部回滚，不产生第二条视频任务。
- 原 `VideoWork::Render.window` 负责两种模式的渲染校验；背景读取和实际编码沿用已有静态渲染器。摘要检测配置变化，重试保留原素材与计划。
- 选择保存在 `automation_runs.input_json.selection.videoMode`；字幕保存在 `selection.videoSubtitle`，最终配置保存在原 `video_jobs.plan_json.staticConfig`。手动/自动入口共用 `VideoSubtitleSettings.vue`，后端共用 `StaticSubtitle::validate`；旧任务缺少设置时使用原72px白字黑描边默认值。旧自动任务缺省 animation，无 SQL 迁移、新表、权限或新增依赖。

## 字幕设置补充验证（2026-12-06）

| 本轮实际命令 | 结果 |
| --- | --- |
| `npx vitest run tests/automation.test.ts tests/automation-tasks.test.ts tests/video.test.ts` | 93项通过，包含手动字幕控件提取后的回归 |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked database::automation_tests` | 55项通过 |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked video` | 83项通过，1项原有进程取消测试忽略 |
| `npm run lint` | 通过 |
| `npm run build` | 类型检查及构建通过，主包超过500kB提示保留 |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | 通过 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings` | 通过 |
| `git diff --check` | 通过 |

新增验收覆盖整书/章节启动携带96px、居中、暖黄、蓝色底板、加粗配置，任务恢复锁定、旧配置缺省、无效字号阻止保存来源和启动、切换模式保留选择、后端拒绝非法颜色/效果/位置、成片计划采用完整配置、渲染重试保持配置。原手动字幕编辑和预览失效测试同时通过。

ego-browser在1352px视口操作实际Vue组件的隔离Tauri夹具，已检查自定义字幕预览、提交请求、重新挂载后配置回显和全控件锁定、深浅主题，页面无错误或横向溢出。浏览器中使用颜色输入事件设置效果颜色；证据在 `output/automation-subtitle-20261206/`。本轮没有修改编码器，也没有重复实际视频编码；下方62项编码回归来自前一轮背景图文接入验证。真实模型和安装包全流程仍未执行。

## 背景图文接入时的实际验证

| 命令 | 结果 |
| --- | --- |
| `npx vitest run tests/automation.test.ts tests/automation-tasks.test.ts` | 38 项通过 |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked database::automation_tests` | 55 项通过 |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked video` | 83 项通过，1 项原有进程取消测试忽略（需 SHUYIN_TEST_NODE） |
| `npm run lint` | 通过；首轮发现新增模板的换行格式警告，经定向 eslint --fix 后重跑通过 |
| `npm run build` | TypeScript 与生产构建通过，存在主包大于 500kB 的构建提示 |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | 通过 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings` | 通过 |
| 下方真实视频测试命令 | 62 项通过，0 跳过 |
| `git diff --check` | 通过 |

真实视频测试使用本机现有引擎和 FFmpeg：

```powershell
$env:SHUYIN_TEST_FRAMETELL = 'D:/MyWork/project/JIAZI-PROJECT/whiteboard-teacher-video/engine'
$env:SHUYIN_TEST_FFMPEG = 'D:/MyWork/software/ffmpeg/current/bin/ffmpeg.exe'
& D:/MyWork/software/shuyin-video-node/v24.22.2/node.exe --test tests/video-render.test.mjs tests/video-audio.test.mjs tests/video-static.test.mjs
```

测试覆盖整书/章节与两种封面模式、背景复用、字幕及音频引用保持、无分镜、陈旧运行回滚、暂停恢复、失败重试、配置变更拒绝沿用摘要和旧输入兼容。视频回归实际编码静态短片和试片，验证固定背景、字幕间隙、原声音轨和样式；音轨为测试素材，不是真实长篇旁白。

使用 ego-browser 操作真实 Vue 组件的隔离 Tauri 夹具：切换背景图文、主题隐藏、启动请求包含 `videoMode: static`、任务恢复后回显并锁定、深浅主题、1352px 视口无横向溢出，未记录页面错误。首次导航等待超时后在同一页面继续并完成验收。证据位于 `output/automation-static-20261206/`（不入 Git）。

## 验收边界与下一步

入口、数据保存与兼容、整书/章节自动编排、共用渲染路径已覆盖。没有执行付费 AI 调用、真实 Notebook 音频制作、真实抖音账号上传或完整安装包端到端验收，不能视为现有桌面安装版已经更新。下一步在新桌面构建中使用实际书籍或章节运行一次完整自动制作，核对字幕、背景中的文字与最终发布材料。

版本影响：新增用户可用功能，使用 `feat` / minor；版本交由现有发布流程处理。
