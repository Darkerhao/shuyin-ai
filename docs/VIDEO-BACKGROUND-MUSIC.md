# 视频背景音乐（2026-12-07）

手动视频制作（动画、静态图文）和自动制作共用背景音乐设置。默认关闭。通过「选择本地音乐」选过的本地曲目才显示在列表中，整书和各章节可复用；生成的旁白文件不自动显示。支持 MP3、M4A、WAV、AAC、FLAC、OGG。选择后默认音量 12%，可调整为 0—50%。建议使用舒缓、无人声的古琴／古筝曲目；没有捆绑音乐版权素材或新增依赖。

## 使用与验收

2026-12-07 选曲修复：已关联的当前范围音频改为直接可见的单选列表，显示曲名、关联数量及当前选中项，不再藏在默认“不使用背景音乐”的下拉框中。再次从本地文件窗口选择同一文件时复用原素材 ID，保持当前音量；新文件才新增关联。不可用音频保留曲名并禁用选择，提示到素材管理重新定位。自动制作、手动新建和编辑共用此交互。

1. 手动制作：在制作设置中选择音乐、调整音量；已有待确认任务也能调整。原曲播放器用于选曲，保存后生成试片检查实际混音。已完成任务通过制作新版使用新设置，保留旧成片。
2. 自动制作：保存书籍后，在启动区域设置音乐；与制作方式一起冻结，未完成期间锁定。背景音乐在同书的整书和各章节之间复用，旁白与字幕仍按范围隔离。
3. 配乐设置随计划、草稿保存，恢复后保留。更改音乐或音量会使原试片失效；选择“不使用背景音乐”明确清除设置。旧任务缺少字段时继续仅使用旁白。
4. 音乐自动循环至旁白结束，整片开头和结尾各最多 2 秒淡入淡出，循环边界各最多 0.3 秒淡出／淡入以减轻突变。这是短淡化衔接，不是节拍匹配或无缝交叉混音。
5. 先将旁白与配乐分别统一响度，再按所选比例混合；最后沿用完整音轨双遍响度与 AAC 峰值检查。以完整混音为基础裁切试片，保持音乐时间位置与动态一致。没有新增人声侧链自动压低功能。
6. 原旁白、音乐与字幕不被修改；字幕识别只使用原旁白。音乐不发送给模型。正式成片沿用已有归档与发布准备流程。

## 实现与数据

- `VideoMusicSettings.vue` 共用于手动新建／编辑及自动制作，包含选曲、关联本地文件、音量、原曲试听与错误反馈。
- 本地选曲调用 `link_music_asset`，后端规范化真实路径、检查音频类型和文件可读状态，在数据库事务内查找当前书籍的同路径音频并复用，同时登记其背景音乐用途。已有音频在同书的整书与章节间复用原 ID，不移动其所属章节；不同书籍分别关联同一文件。`list_music_assets` 只返回已登记为背景音乐的本书音频，生成旁白等普通音频不会进入列表；普通 `list_assets` 继续按创作范围返回素材。普通素材登记、重新定位和重复文件校验保持原规则。
- `VideoPlan.backgroundMusic`、`StartAutomationInput.backgroundMusic` 保存 `{ assetId, sha256, volume }`。素材 ID 经后端解析为本地文件；创建／保存及渲染时校验书籍归属、类型、音量和摘要，配乐不要求属于同一章节。音乐改变或缺失时明确失败，不静默跳过。
- 原 `video_jobs.plan_json`、`editor_draft_json` 和 `automation_runs.input_json` 保存配乐设置；除本次 v30 用途索引迁移外，没有改动其 JSON 结构。备份沿用现有素材体系，新版本读取旧数据，旧程序不保证认识新增字段，降级使用升级前备份。
- SQLite v30 新增 `background_music_assets`，只记录经选曲入口登记的素材 ID，并在任务、自动输入与视频草稿引用中回填已有曲目。没有任务或草稿引用的旧音频无法区分此前是手选配乐还是生成音频，需重新从选曲入口选择后才进入列表。数据库备份按原结构校验和恢复。
- 计划和草稿引用的音乐不能取消关联；运行中的视频和未结束自动任务禁止重新定位正在使用的音乐。渲染前后复核文件摘要，历史试片读取也校验音乐。
- `video_commands.rs` 解析音乐素材，`render.mjs::muxVideoAudio` 统一服务动画／静态、试片／成片。循环长度取实际解码后 PCM 时长，避免压缩音频容器时长和有效采样不一致导致淡化位置漂移。
- 只在有音乐时增加混音准备，输出仍为 48 kHz 双声道 AAC 192 kbps；视频轨直接复制。完整混音使用任务目录临时 PCM（支持 RF64），普通失败会清理；进程被强制终止仍可能留下临时文件，沿用现有任务目录清理边界。
- 功能级别为兼容用户能力增强 `feat` / minor，版本由发布流水线判断，本轮未手动升版、提交或发布。

## 实际验证

### 仅显示入口选过的本地音乐（2026-12-15）

根因：`list_music_assets` 原先按 `asset_type='audio'` 返回整书全部音频。生成旁白也登记为 audio 素材，因此被误当作背景音乐展示。现在 v30 新增 `background_music_assets` 记录从本地选曲入口确认过的素材 ID；新选曲与标记在同一 SQLite 事务写入，列表通过该标记筛选。旧视频计划、自动任务与编辑草稿中已有背景音乐引用会在迁移时回填；未被这些持久化设置引用的历史文件无法可靠区分配乐和旁白，需重新选择一次。

实际验证：新增数据库回归确认生成旁白不入列表、选择后可跨重启显示、重复关联复用原素材 ID、取消关联保留源文件；另验证 v29 的既有任务配乐能迁移、旁白不被回填，以及 v28 备份迁移可用。`npx vitest run tests/video-music.test.ts tests/video.test.ts tests/automation.test.ts --maxWorkers=2` 104 项通过，`npm run lint` 通过。未重新打包或人工验收桌面安装版。

### 跨章节复用修复（2026-12-09）

根因：关联音乐、冻结配乐和选曲列表沿用了普通素材的章节隔离规则。同一曲目已在另一章节关联时，后端返回“该音乐已关联到本书的其他创作范围”。

修复后，同书背景音乐复用原素材 ID，列表当时读取本书全部音频（2026-12-15 已改为只列用户明确选过的曲目）。自动任务、视频新建／保存、草稿和渲染共用配乐校验，继续检查书籍归属、类型、音量和摘要。原素材所属章节、原文件和旧任务保持不变；旁白和字幕继续按范围隔离。无 SQL 迁移、新依赖或版本手动调整，影响类型为 `fix` / patch。

真实临时 SQLite／文件回归先复现截图错误，再验证章节到整书、章节到章节、整书到章节复用，重复选择、原素材归属、缺失状态、跨书拒绝和引用保护。前端验证其他章节音乐可选且不进入旁白列表。新增列表命令同时注册 handler、build 清单及主窗口权限，并验证其他窗口与远程来源拒绝访问。

尚未重新打包、安装或进行原生文件选择器人工验收，当前安装版需更新后生效。

本轮实际命令与结果（Rust 命令先加载 `. ./.tools/env.ps1`）：

- `cargo test --manifest-path src-tauri/Cargo.toml --locked music_selection_checks_type_file_and_scope`：修改业务代码前 1 项失败，返回截图中的原错误。
- `cargo test --manifest-path src-tauri/Cargo.toml --locked music`：修复后 5 项业务测试、2 项 ACL 测试通过。首次增量编译缓存目录出现拒绝访问提示，测试正常完成；后续 Clippy 与数据库测试编译通过。
- `cargo test --manifest-path src-tauri/Cargo.toml --locked database::`：252 通过，1 项需要用户本地配音配置的既有测试忽略。
- `npx vitest run tests/video-music.test.ts tests/video.test.ts tests/automation.test.ts`：103 通过；随后新增跨章节列表与旁白隔离用例。
- `npx vitest run`：与构建并行时 639 通过，更新页和语音提醒各 1 项达到原有 5 秒超时。构建结束后执行 `npx vitest run --maxWorkers=2`：全部 41 个文件、641 项通过，未修改超时阈值或测试断言。jsdom 的原生媒体 `pause()` 未实现提示不代表真实播放器验收。
- `npm run lint`、`npm run build`（含 TypeScript）、`npm run check:rust`（fmt／Clippy）、`git diff --check`：通过。构建保留主包超过 500 kB 的提示；npm 仍提示本机旧配置键。

### macOS 权限测试编译修复（2026-12-07）

发布日志在 `tests/music_permissions.rs:19` 报 `_EMBED_INFO_PLIST is already defined`，失败发生于 Rust 测试编译阶段。锁定的 `tauri-codegen 2.7.4` 在 macOS 开发构建且未启用其内部测试标记时生成 `embed_info_plist!`，`embed_plist 1.2.2` 使用 `#[no_mangle]` 定义唯一 `_EMBED_INFO_PLIST` 符号。两项 ACL 测试分别展开 `generate_context!()`，导致同一测试 crate 内重复定义。Windows 不生成该 macOS 嵌入代码，因此此前 Windows 测试未发现问题。

将宏展开收敛到 `music_context()`，两项测试各自调用并取得独立 Context，保留全部允许／拒绝权限断言。只调整测试构造方式，无业务权限、依赖、工作流或数据库变更，影响类型为 `fix` / patch。

本机先加载 `. ./.tools/env.ps1`，实际验证：

- 使用本地锁定的 `embed_plist 1.2.2/src/lib.rs` 编译 rlib，再以 `rustc --emit llvm-ir` 编译最小复现：双函数各展开一次宏时，返回同一重复符号错误；改为两次调用同一构造函数后通过。原始依赖未修改，复现文件位于 `output/macos-plist-repro/`，此项仅验证符号冲突机制，不代替 macOS 原生构建。
- `cargo test --manifest-path src-tauri/Cargo.toml --locked --test music_permissions`：2 项通过。
- `npm run check:rust`：fmt 与全 target Clippy 通过。
- `npm run test:rust`：单元测试 370 项通过、3 项既有忽略；音乐权限集成测试 2 项通过，共 372 项通过、0 失败。

尚未提交、推送或执行 macOS 原生打包。必须让包含本修复的提交进入新的发布流水线，再确认 macOS ARM64／x64 的测试和安装包生成；重跑旧提交仍会包含重复宏调用。

### 本地选曲 ACL 修复（2026-12-07）

根因：`VideoMusicSettings` 调用的 `link_music_asset` 已在 Rust 命令处理器注册，但遗漏于 `build.rs` 的应用命令清单及 `permissions/projects.toml` 的 `allow-projects`。主窗口启用了应用 ACL，因此真实桌面调用在进入素材业务逻辑前被拒绝，提示 `Command link_music_asset not allowed by ACL`。原有前端测试模拟了服务，数据库测试直接调用 Rust 方法，都没有经过这一权限检查。

修复仅补齐这两处命令声明，复用主窗口已有的 `allow-projects` 权限。音乐文件校验、范围隔离、重复选择复用及数据库保存仍走原实现；无新依赖、数据库迁移或版本手动调整，归类 `fix` / patch。符合 [Tauri 权限声明](https://v2.tauri.app/security/permissions/)及[窗口 capability 边界](https://v2.tauri.app/security/capabilities/)。

新增 `src-tauri/tests/music_permissions.rs`，用实际 `generate_context!()` 生成的 ACL 和 Tauri `RuntimeAuthority::resolve_access` 检查主窗口的关联、列表和试听命令，并验证其他窗口及远程来源不能调用音乐关联。修改前实测 1 项失败，错误与截图一致；修改后 2 项通过。该测试随 `npm run test:rust` 执行，不模拟权限结果。

本轮实际执行（Rust 命令先加载 `. ./.tools/env.ps1`）：

| 命令 | 结果 |
| --- | --- |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked --test music_permissions` | 修改前 1 失败、1 通过；修复后 2 通过 |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked music_selection` | 2 通过，覆盖重复复用、重开数据库、源文件保留、音频类型、文件缺失和创作范围 |
| `npx vitest run tests/video-music.test.ts tests/video.test.ts tests/automation.test.ts` | 97 通过；jsdom 的既有 `HTMLMediaElement.pause` 提示不代表真实播放器验证 |
| `npm run lint` | 通过 |
| `npm run build` | TypeScript 与 Vite 构建通过；保留既有主包超过 500 kB 的提示 |
| `npm run check:rust` | fmt 与全 target Clippy 通过 |
| `npm run desktop:build -- --debug --no-bundle --config output/music-acl-20261207/tauri.test.json` | 独立 identifier 的 Windows 桌面验证版构建成功 |
| `git diff --check` | 通过 |

真实桌面验收：通过 Computer Use 操作新构建的 WebView2 主窗口与 Windows 原生文件选择器，关联中文文件名的 2 秒 WAV，显示「已关联 1 首」并自动选中，原曲播放器读取 2 秒时长且进入播放状态，无 ACL 错误。调整音量至 25% 后再次从原生文件窗口选择同一文件，数量仍为 1，音量保持 25%。关闭并重新启动验证版，原曲仍在列表中并可直接选用、加载试听；只读查询独立 SQLite 确认仅一条音频素材，逐采样比对源 WAV 未变化。验证了关联的持久化，不把未启动自动任务的临时选曲参数宣称为跨重启保存。

隔离配置、控件状态记录和数据库验证结果位于 `output/music-acl-20261207/`。测试数据使用 `com.shuyin.music-acl-20261207`，验证版已关闭；未替换正在运行的 `D:\书引 AI\shuyin-ai.exe`，未提交或发布。当前安装版仍须安装包含此修复的更新后才能生效。本轮没有重新验证视频渲染或长篇音乐听感，相关逻辑未修改。

### 选曲修复验证（2026-12-07）

发布流水线补充：音乐单选列表新增原生 `input` 后，`tests/projects.test.ts` 的书籍表单测试因统计整个页面的输入框而失败（预期 2，实际 3）。测试现限定实际书籍 `form`，精确断言输入字段为 `title`、`author`，多行字段为 `notes`；保留既有元数据保存断言。此修复不调整业务页面或减少表单验收要求。

补充验证：`npx vitest run tests/projects.test.ts -t "keeps existing metadata"` 在修改前复现同一失败；修改后使用 Node 24.22.2 和下述真实视频环境执行完整 `npm test`，前端 622 项、视频 64 项、发布相关 119 项、队列 19 项全部通过，发布相关另有 1 项平台限定跳过。`npm run lint`、`npm run typecheck`、`git diff --check` 通过，完整测试日志位于 `output/music-reuse-ci-npm-test.log`。

- `npx vitest run tests/video-music.test.ts`：修改前 2 项失败，分别复现曲名未直接显示、重复选文件没有选中结果。
- `npx vitest run tests/video-music.test.ts tests/video.test.ts tests/automation.test.ts`：修复后 97 项通过，覆盖直接选曲、重复选择、保持音量、取消文件选择、不可用项、任务锁定、手动保存及自动任务冻结。
- `. ./.tools/env.ps1` 后执行 `cargo test --manifest-path src-tauri/Cargo.toml --locked music_selection`：2 项通过；`cargo test --manifest-path src-tauri/Cargo.toml --locked database::m1_tests`：16 项通过。真实临时文件／SQLite 覆盖已有音乐、新音乐、同一路径不同写法、重开数据库、重复行数量、源文件内容及类型／范围／缺失校验，也覆盖普通素材原有重复文件规则。
- `npm run lint`、`npm run build`、`npm run check:rust`：通过。构建保留既有大于 500 kB 的主包提示，npm 提示本机旧配置键。
- `ego-browser nodejs -e "await import('file:///D:/MyWork/project/JIAZI-PROJECT/shuyin-ai/output/music-reuse-check/browser-03.mjs')"`：实际组件配合隔离 IPC，直接选择已关联项、键盘将音量调到 13%、再次选择同一文件并保留音量、不可用项禁用均通过。后续脚本检查桌面和 390px 布局并截图；证据位于 `output/music-reuse-check/`。
- 无数据库迁移、新依赖或渲染逻辑变更。本次为 `fix` / patch；尚未提交、打包或替换桌面安装版，浏览器模拟文件选择不代替真实桌面文件窗口验收。

### 首次实现验证（历史记录）

从仓库根目录执行：

| 命令 | 结果 |
| --- | --- |
| `npm run lint` | 通过，零 ESLint 警告 |
| `npm run build` | 类型检查与 Vite 构建通过；保留主包超过 500 kB 的构建提示 |
| `npm run check:rust` | 格式检查、全 target Clippy 通过，零 Rust 警告 |
| `npx vitest run tests/video.test.ts tests/automation.test.ts tests/video-progress.test.ts` | 104 项通过；随后新增自动配乐用例，单独执行 `npx vitest run tests/automation.test.ts`，34 项通过 |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked background_music` | 首批 2 项配乐测试通过 |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked database::` | 241 项通过，1 项既有忽略；包含新增自动配乐冻结、重复启动、重开数据库、引用保护及取消释放测试 |
| 下述真实视频命令 | 64 项通过，0 跳过；覆盖循环、音量、淡入淡出、试片一致性、原文件／画面不变、错误清理、响度峰值以及实际静态短片编码 |

```powershell
$env:SHUYIN_TEST_FFMPEG = 'D:/MyWork/software/ffmpeg/current/bin/ffmpeg.exe'
$env:SHUYIN_TEST_FRAMETELL = 'D:/MyWork/project/JIAZI-PROJECT/whiteboard-teacher-video/engine'
& D:/MyWork/software/shuyin-video-node/v24.22.2/node.exe --test tests/video-render.test.mjs tests/video-audio.test.mjs tests/video-static.test.mjs
```

音频使用实际 FFmpeg 8.1.1。第一次完整视频测试使用系统 Node 24.11.0，被仓库原有运行时版本门禁拦截；改用指定 Node 24.22.2 后全部通过，没有放宽门禁。npm 提示用户配置中的 `python` / `msvs_version` 将来不受支持，本轮未改动机器配置。

浏览器使用 ego-browser 和隔离 Tauri 数据，已实际操作选曲、键盘 12%→15% 调节、创建静态任务、编辑为 16% 以及快捷键保存。`browser-result.json` 确认创建／保存请求含正确音乐与音量、无页面错误、无横向溢出。中途重载丢失夹具后重新注入完成验证；截图接口两次超时，未取得截图，因此不宣称完成截图视觉验收。记录保存在 `output/background-music-20261207/`。

浏览器夹具不代替安装版桌面验收。尚未重新打包／安装桌面应用，也未用真实国风曲目和长篇旁白做人工听感验收。建议下一步在新桌面构建中选择有授权的国风音乐，先试听 30 秒，再制作完整成片。
