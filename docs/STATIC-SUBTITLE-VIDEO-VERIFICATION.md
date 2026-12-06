# 静态图文视频实现与验证

## 字幕颜色与样式增强（2026-12-06）

截图中的静态字幕设置已增加文字取色器、六种常用色、效果取色器、加粗，以及描边／投影／底板／纯文字四种样式。底板固定 72% 不透明度；保留原字体、字号和位置选项，减少低频参数。预览、试片和正式成片应用相同颜色／样式；即时预览仍可能与导出字体和换行略有差别，以试片为准。

设置随原任务和草稿保存；修改会使旧试片失效。Rust 对缺少字段的旧任务补白字黑描边、不加粗默认值，拒绝无效 HEX 颜色或未知样式；底板预留内边距，加粗参与测量，继续执行全部字幕的两行限制。没有数据库迁移、依赖或权限变更。

本轮实际命令与结果：

| 命令 | 结果 |
| --- | --- |
| `npm run lint` | 通过 |
| `npm run build` | TypeScript 与 Vite 构建通过；保留现有大于 500kB 分包提示 |
| `npm exec vitest run -- tests/video.test.ts` | 52 项通过；初次新增的两项测试误选新建区控件，改为定位编辑区后通过 |
| `. ./.tools/env.ps1; cargo test --manifest-path src-tauri/Cargo.toml --locked static_` | 4 项通过，含旧配置缺省、校验、设置持久化与备份恢复 |
| `. ./.tools/env.ps1; npm run check:rust` | fmt 和 Clippy 全 targets、`-D warnings` 通过 |
| 使用下方相同 `SHUYIN_TEST_FRAMETELL`、`SHUYIN_TEST_FFMPEG` 与 Node 24 执行 `node --test tests/video-static.test.mjs` | 6 项通过、0 跳过；真实编码完整短片、试片及四种样式，逐帧检查黄色文字与不同效果，原声摘要和字幕间隙不变 |
| `git diff --check` | 通过 |

`ego-browser` 在 1352px 视口以隔离 Tauri 夹具操作真实 Vue 页面，验证暖黄文字、底板、加粗、新建后编辑区保留、深浅主题及无横向溢出。结果无页面错误；中途热更新丢失测试夹具，重新注入并加载后完成验证。证据保存在 `output/subtitle-style-20261206/`，包括 `browser-result.json`、`ui-dark.png`、`ui-light.png`。补拍控件局部图时页面再次刷新导致目标消失，没有生成该补拍图片。

验收对应：颜色／样式可调、即时反馈、任务与草稿保留、旧数据缺省和实际导出均已覆盖。未提交代码、未构建或替换桌面安装包，未执行完整应用回归与长篇真实旁白验收。下一步建议在桌面新构建中用实际旁白试听试片，再生成全片。

日期：2026-12-06。实现位于当前工作区，未提交、未打安装包、未替换用户安装程序。

## 实现范围

「视频制作 → 制作方式 → 静态图文」已接入手动制作。支持本地／已有背景图、直接导入或选择 SRT、本地识别复用、主动 AI 字幕校对、48—120px 字号、靠下／居中、铺满／完整显示、暂存恢复、按字幕起点试片及正式生成。

静态任务不自动调用模型、不生成分镜。固定背景与透明字幕图片由 FFmpeg 合成，字幕间隙清空，保留原声完整时长与既有响度处理。所有字幕均检查两行容量，不能容纳时报告具体条目，不缩字、不删字。已有任务默认动画，自动制作仍沿用动画流程。

背景在保存和渲染时核对资产范围及摘要。外部更换图片后仅修改字号不能静默接受新图片，必须重新选择；引用图片受删除保护。任务、草稿与备份复用原表，无 SQL 迁移、依赖新增或手动版本修改。

主要代码：`src/modules/video/VideoPage.vue`、`VideoStaticSettings.vue`、前端视频协议／草稿／进度／环境模块；`src-tauri/src/video.rs`、`video_commands.rs`、数据库视频与资产模块；`src-tauri/video/static-video.mjs`、`render.mjs`、`runtime.mjs`。全局续作与创作进度改用“确认视频”，避免静态任务显示为分镜。

## 实际验证

| 命令 | 结果 |
| --- | --- |
| `npm run lint` | 通过 |
| `npm run build` | 通过，包含 `vue-tsc --noEmit` 和 Vite 构建 |
| `npm exec vitest run` | 初次 590 通过、更新页面 1 项 5 秒超时 |
| `npm exec vitest run -- tests/updates.test.ts` | 16 项全部通过，未放宽测试超时 |
| `npm exec vitest run -- --maxWorkers=2` | 39 个文件、591 项全部通过 |
| `npm run check:rust`（先加载 `.tools/env.ps1`） | fmt 与 Clippy `-D warnings` 通过 |
| `npm run test:rust` | 356 passed，3 ignored |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked static_` | 3 项通过，覆盖图片变化后保存拒绝 |
| 下方 Node 视频测试命令 | 61 项通过，无跳过，实际运行 FFmpeg／浏览器渲染 |
| `git diff --check` | 通过 |

视频测试环境和命令：

```powershell
$env:SHUYIN_TEST_FRAMETELL = 'D:/MyWork/project/JIAZI-PROJECT/whiteboard-teacher-video/engine'
$env:SHUYIN_TEST_FFMPEG = 'D:/MyWork/software/ffmpeg/current/bin/ffmpeg.exe'
& D:/MyWork/software/shuyin-video-node/v24.22.2/node.exe --test tests/video-render.test.mjs tests/video-audio.test.mjs tests/video-static.test.mjs
```

`test:video` 已纳入静态专项测试。未设置上述依赖环境变量时，依赖真实本地工具的用例按原规则跳过，不能将这种运行称为真实渲染通过。

## 真实输出与浏览器证据

- 真实生成 6 秒、1920×1080、24fps 的完整视频，以及从 1 秒开始的 2.5 秒试片；声音测试使用合成正弦音轨，不是真实旁白。
- 解码逐帧检查字幕在 0／0.5／2／3／4.5 秒等边界的显示和消失，包含开头、间隙和结尾空白；试片正确裁剪／平移时间轴。
- 对比背景区域帧数据确认画面保持固定；原音频 SHA-256 不变。
- 120px、32 字超两行时，即使超限字幕不在当前试片窗口内也拒绝导出。中文及单引号目录路径通过。
- 已查看 72px 靠下、120px 居中导出帧，字幕完整；120px 双行使用标点与宽度平衡换行。
- 通过 `ego-browser` 操作真实 Vue 页面，使用隔离 Tauri 接口夹具验证无模型创建、SRT 选择、96→120px 调整、居中和保存；保存请求包含正确配置，无页面未处理错误，1364px 视口无横向溢出。夹具不是原生后端端到端验证。

本机证据目录（`output` 不入 Git）：

- `output/static-video-20261206/`：lint、build、Vitest、Rust、视频测试日志及浏览器请求／截图。
- `output/static-video-acceptance/48-bottom-1796556275450/`、`72-bottom-1796556279724/`、`120-center-balanced/`：实际 MP4、抽帧和输入输出 JSON。

## 验收对应与实际边界

设计 A1—A3 的无模型门禁及主动校对由前后端回归测试覆盖；真实外部 AI 校对／本地转写没有在本轮执行。A4—A9 的固定画面、排版与时间轴使用短片实际验证。A10—A13 的配置失效、恢复、资产保护、备份与旧模式通过单元／组件测试覆盖。静态环境代码跳过 WebGL2，但没有在一台完全不支持 WebGL2 的机器上测试。A15 的 30—60 分钟真实旁白尚未执行。

即时排版预览使用前端字体，导出固定使用引擎霞鹜文楷；两者字体与换行不承诺逐像素一致，页面明确要求以试片为准。试片签名覆盖计划与渲染源码、读取时检查背景摘要；外部单独替换引擎字体不会自动使已显示的试片失效。每次实际生成均创建新的运行目录并读取当前字体，更新字体后应重新生成试片。未引入跨任务静态渲染缓存。

当前 Windows 视频执行限制沿用原实现，未扩展其他操作系统运行能力。安装包端到端、人工试听以及长片资源消耗仍需后续桌面验收；本次结果不能视为安装版已经更新。建议下一步在新版桌面构建中用一段实际旁白完成试片和全片验收。
