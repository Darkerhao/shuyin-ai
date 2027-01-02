# 书引 AI 流程、交互、性能与动效深度优化清单

审查日期为 2027-01-02，基线为 `c4305ec`（承接 [2027-01-01 审查与修复清单](PERFORMANCE-UI-UX-REVIEW-20270101.md) 之后的最新代码）。共梳理 4 个批次（P0～P3）、18 项具体优化：其中 **P0（后端性能与前端防呆，6 项）**、**P1（全站动效丝滑度与 GPU 合成，6 项）**、**P2（高频创作性能与交互，4 项）** 与 **P3（深度流程与架构演进，含语音包 MP3 瘦身与四大核心页面子组件拆分）** 现已全部落地并通过全量自动化回归验证。

所有优化不改变现有浅深色主题、封面金色与视频紫色等模块识别色、数据本地化边界及最终人工发布规则。

---

## P0 · 后端性能瓶颈与前端防呆（已完成）

### 01 · SQLite 启用 WAL 模式与内存缓存调优

`database.rs::initialize` 此前仅设置 `busy_timeout(3s)` 与 `foreign_keys=ON`，在 Windows NTFS 上以默认 `DELETE` 日志模式与 `synchronous=FULL` 运行，导致 400ms 自动暂存和后台任务写入频繁触发同步 `fsync()` 并延长单一全局 `Mutex<Connection>` 持有时间。

**实现**：在打开数据库时启用 `journal_mode=WAL`、`synchronous=NORMAL`、`temp_store=MEMORY`、`cache_size=-16000`。备份继续使用 `VACUUM INTO` 生成一致快照，原生兼容 WAL；无 schema 变更或迁移。

- [x] 打开数据库后 `PRAGMA journal_mode` 为 `wal`（`database::tests::enables_wal_journal_mode_on_open`）。
- [x] 既有备份、全量备份与历史版本恢复回归全部通过。

[数据库初始化](../src-tauri/src/database.rs#L48-L66) · [WAL 单测](../src-tauri/src/database.rs#L343-L355) · [备份快照](../src-tauri/src/database/backup.rs#L81-L86)

### 02 · 释放 SQLite 全局锁后再执行素材文件 `stat`

`assets.rs::list_assets_for` 在 `with_connection` 持锁闭包内循环调用 `std::fs::metadata(&asset.file_path)`。素材数量多或位于慢速磁盘／同步盘时，文件元数据探测会阻塞全局数据库读写。

**实现**：查询完 `assets` 记录后立即退出 `with_connection` 释放锁，再在锁外逐项探测 `exists_status`、`file_size` 与 `modified_at`。

- [x] 素材状态、缺失标记与重定位回归全部通过，不再在 DB 锁内触发磁盘 `stat`。

[素材列表](../src-tauri/src/database/assets.rs#L281-L320)

### 03 · 备份与全量备份命令迁入 `spawn_blocking`

`commands.rs` 中 `create_full_backup`、`inspect_full_backup`、`restore_full_backup` 虽声明为 `async fn`，却直接同步拷贝 GB 级文件未包裹 `spawn_blocking`；`create_backup` 与 `restore_backup` 为同步 `pub fn`，直接在主事件循环线程执行 `VACUUM INTO` 与完整校验。

**实现**：5 条备份／恢复命令统一改为 `async fn` + `tauri::async_runtime::spawn_blocking`。

- [x] Rust 编译、Clippy（`-D warnings`）及备份全量测试通过。

[备份命令](../src-tauri/src/commands.rs#L193-L234) · [单库备份命令](../src-tauri/src/commands.rs#L343-L355)

### 04 · 封面导出校验改为 36 字节轻量读取（替代 15 MB 整读）

`workflow.rs::project_progress` 与 `automation.rs::prepare_automation_render` 此前为检查已导出封面是否有效，直接调用 `read_cover_export` 将每张最高 15 MB 的完整 PNG 读入 `Vec<u8>` 后立即丢弃。

**实现**：在 `covers.rs` 新增 `validate_png_file` 与 `verify_cover_export`，仅核对 `metadata().len()` 处于 `[45, 15MB]`、读文件头 24 字节（PNG 签名 + IHDR 宽高）并 `seek(End(-12))` 读尾 12 字节（IEND），与 `validate_png` 语义完全等价。

- [x] 合法 PNG 通过，坏尾、错尺寸、截断与文件缺失均被拒绝（`m3_tests::verify_cover_export_checks_header_trailer_and_dimensions`）。
- [x] 五步导航进度与自动渲染前置校验均已切换至 `verify_cover_export`。

[轻量校验](../src-tauri/src/database/covers.rs#L266-L359) · [导航进度](../src-tauri/src/database/workflow.rs#L122) · [自动渲染校验](../src-tauri/src/database/automation.rs#L1261) · [单测](../src-tauri/src/database/m3_tests.rs#L740-L766)

### 05 · 自动制作主按钮防呆提示、定时失效禁用与并行初始化

`AutomationSetup.vue` 主按钮叠加 13 个禁用条件却缺少原因说明；且 `scheduleError` 未放进 `:disabled`，仅在 `start()` 顶部静默 `return`，导致定时过期或不足两小时时点击按钮毫无反馈。此外 `onMounted` 先串行等待 `loadCollectionOptions()`（期间还将全局 `busy` 置为 `true` 锁死整块面板），再读取模型列表。

**实现**：
- 抽出 `startBlockReason` 按优先级提示当前唯一首要阻塞项，并以 `aria-describedby` 关联主按钮；
- 新增 `effectiveScheduleError`（排队任务隐藏定时控件时不误拦截），并纳入 `startDisabled`；
- `onMounted` 改为 `Promise.all` 并行加载合集候选与模型列表，合集读取使用独立 `collectionLoading`，仅禁用合集相关控件（保留合集保存期间 `busy` 锁防重）。

- [x] 未勾选授权、未选模型、定时不足两小时时，主按钮禁用并在旁展示清晰原因；勾选或修正后原因消失且按钮可用（`tests/automation.test.ts`）。

[自动制作面板](../src/components/AutomationSetup.vue#L70-L246) · [主按钮与提示](../src/components/AutomationSetup.vue#L842-L858) · [回归测试](../tests/automation.test.ts#L758-L779)

### 06 · 深色主题冷启动消除白闪（FOUC）

`style.css` 以 `:root:not(.dark)` 定义浅色，而 `index.html` 原先未内联主题脚本，深色用户在 ES 模块执行 `initializeTheme()` 前会闪现浅色底。

**实现**：在 `index.html` `<head>` 增加 1 行同步脚本，首帧渲染前即按 `localStorage.shuyin.theme === 'dark'` 写入 `.dark`。

- [x] 构建产物 `dist/index.html` 包含同步脚本，既有主题读写与容错单测（`tests/theme.test.ts` 5/5）全部通过。

[入口 HTML](../index.html#L8) · [主题钩子](../src/composables/useTheme.ts#L1-L34)

---

## P1 · 全站动效丝滑度与 GPU 合成优化（已完成）

### 07 · 全部浮层组件补齐克制的进出场动效

`Dialog`、`AlertDialog`、`Select`、`Popover`、`DropdownMenu`、`Tooltip` 此前无开关过渡，弹出与关闭均瞬间硬切。

**实现**：基于 Reka UI 的 `data-state` / `data-side` 属性与 `--reka-*-content-transform-origin` 变量，在 `style.css` 定义统一的纯合成层关键帧（遮罩 150ms/120ms，弹窗 180ms/120ms，浮层菜单与提示 140ms/100ms 沿触发边反向微滑 4px），并在 `prefers-reduced-motion: reduce` 下自动禁用。

- [x] 4 组浮层组件均已补充 `transform-origin` 类，生产 CSS 正常产出对应关键帧，既有弹窗/菜单焦点与键盘单测全部通过。

[全局动效规则](../src/style.css#L504-L525) · [Select](../src/components/ui/select/SelectContent.vue#L40) · [Popover](../src/components/ui/popover/PopoverContent.vue#L25) · [DropdownMenu](../src/components/ui/dropdown-menu/DropdownMenuContent.vue#L25) · [Tooltip](../src/components/ui/tooltip/TooltipContent.vue#L25)

### 08 · 折叠区平滑展开收起与路由轻淡入

所有 `CollapsibleContent` 与 `.disclosure-trigger::after` 此前均为瞬时跳变，`<RouterView>` 切页无进场过渡。

**实现**：利用 `--reka-collapsible-content-height` 为 `CollapsibleContent` 添加 200ms/160ms 高度与透明度过渡（展开末帧恢复 `overflow: visible` 以免裁切焦点轮廓）；为 `.disclosure-trigger::after` 补充 180ms 旋转过渡；为 `App.vue` 的路由容器 `.route-stage` 添加仅进场的 140ms 轻微淡入上浮（不延迟退出、不影响焦点管理）。

- [x] 构建与全部路由/焦点测试（`tests/ui-refinement.test.ts` 18/18）通过。

[折叠与路由动画](../src/style.css#L199-L200) · [路由容器](../src/App.vue#L341)

### 09 · 书架 3D 书封悬停跟手化与 rAF 合帧

`BookCard.vue` 此前在每次 `pointermove` 直接调用 `getBoundingClientRect()`，且悬停期间沿用 `240ms` 慢过渡，导致鼠标移动时 3D 倾斜明显滞后。

**实现**：`pointerenter` 缓存边界并切换 `.is-tilting`（跟手 `55ms linear` + 仅悬停期开启 `will-change: transform`）；`pointermove` 通过 `requestAnimationFrame` 合并同帧多次事件；`pointerleave` / `pointercancel` 取消待执行帧并恢复 `280ms cubic-bezier(.22, 1, .36, 1)` 柔和回弹。

- [x] 书架卡片交互、右键菜单与导出回归全部通过。

[书封卡片](../src/components/BookCard.vue#L23-L61) · [书封样式](../src/components/BookCard.vue#L237-L238)

### 10 · 音频波形与进度条纯 GPU 合成 + 消除滚回闪烁

`AudioWaveform.vue` 此前在 60fps `rAF` 中修改 `playhead.style.left`（触发 Layout）与 SVG `clipPath` `<rect width>`，且滚出视口再滚回时无条件执行 `peaks.value = []` 造成闪烁；`Progress.vue` 使用 `transition: width` 触发 Layout。

**实现**：
- `AudioWaveform.vue` 将播放头改为全宽合成层 `transform: translate3d(X%, 0, 0)`，已播波形改为独立 SVG 图层 + `clip-path: inset(0 Y% 0 0)`；记录 `loadedSource`，同源重入视口时保留已有 `peaks` 不闪空、不重解码；
- `Progress.vue` 确定态改为 `transform: scaleX(...)` + `origin-left`。

- [x] `tests/audio-waveform.test.ts`（4/4，含新增 GPU 定位与重入视口零闪烁测试）通过。

[音频波形](../src/components/AudioWaveform.vue#L15-L70) · [进度条](../src/components/ui/progress/Progress.vue#L17-L29) · [波形单测](../tests/audio-waveform.test.ts#L54-L82)

### 11 · 五步导航切步进度缓存与 `PageLoading` SVG 渐变隔离

`App.vue` 切换步骤时重挂载 `ProjectNavigation`，此前 `progress` 每次归零再请求，导致步骤绿勾闪空再跳出；`PageLoading.vue` 的 SVG `<linearGradient>` 使用固定全局 ID，多实例重叠时存在引用冲突风险。

**实现**：
- `ProjectNavigation.vue` 引入按 `router` 隔离的 `WeakMap` 进度缓存（stale-while-revalidate），同书切步瞬间展示上次状态并后台校验，查询失败时同步清零缓存与状态；
- `PageLoading.vue` 改用 Vue `useId()` 生成唯一渐变 ID。

- [x] 切步期间保留已缓存完成态、后台返回后刷新、失败时回退“状态待同步”（`tests/ui-refinement.test.ts`）。

[五步导航](../src/components/ProjectNavigation.vue#L1-L72) · [加载动效](../src/components/PageLoading.vue#L1-L150) · [导航缓存单测](../tests/ui-refinement.test.ts#L296-L310)

### 12 · 全局与编辑器平滑滚动（尊重减少动态效果）

**实现**：`style.css` 为 `html` 启用 `scroll-behavior: smooth`（`prefers-reduced-motion: reduce` 已有 `scroll-behavior: auto !important` 兜底）；`scroll.ts::revealInScroller` 支持 `scrollTo({ top, behavior })` 并在 jsdom 等环境安全回退至 `scrollTop`。

- [x] `tests/video.test.ts`（57/57）全部通过，保留原有 `scrollIntoView({ block: 'start' })` 契约。

[滚动工具](../src/lib/scroll.ts#L1-L17) · [全局平滑滚动](../src/style.css#L149)

---

## P2 · 高频创作性能与交互增强（已完成）

### 13 · 封面工坊 Canvas 排版与导出全链路提速

- **实现**：
  - [coverRenderer.ts](../src/services/coverRenderer.ts#L46-L86)：`fitText()` 增加原字号 O(1) 快速路径，超限时改用二分查找（最多 7 轮替代最坏 120 轮）；`renderCover()` 仅在宽高变化时重置 `canvas.width/height`，同尺寸重绘改用 `clearRect` 避免重建 GPU 纹理；`decodeBackground()` 优先使用 `URL.createObjectURL` 替代 33% 膨胀的 `FileReader.readAsDataURL`，并在 [CoverThumbnail.vue](../src/components/CoverThumbnail.vue)、[CoversPage.vue](../src/modules/covers/CoversPage.vue) 与 [automation.ts](../src/services/automation.ts) 统一通过 [objectUrl.ts](../src/lib/objectUrl.ts) 及时回收 `blob:` URL；
  - [CoversPage.vue](../src/modules/covers/CoversPage.vue#L283-L380)：单尺寸编辑仅重绘当前激活缩略图（可直接从主画布缩绘至 1/3 分辨率），全尺寸同步/加载/共用背景时再刷全部 3 张；背景拖拽 `moveDrag` 通过 `requestAnimationFrame` 合帧；
  - [covers.ts](../src/services/covers.ts) + [cover_commands.rs](../src-tauri/src/cover_commands.rs#L106-L181)：封面导出改为 Base64 载荷（消除数百万整数 JSON 数组编解码），且 `save_cover_version`、`read_cover_background`、`read_cover_export` 统一迁入 `async` + `spawn_blocking`。
- **验收标准**：
  - [x] 封面预览字号/换行结果与旧版一致，同尺寸重绘不重新分配画布缓冲区（`tests/coverRenderer.test.ts` 25/25）；
  - [x] 批量导出与自动化封面测试通过（`tests/covers.test.ts`、`tests/automation.test.ts` 与 Rust 417 项）。

### 14 · 全局任务轮询减噪与 `automationRuns` 差量复用

- **实现**：
  - [automation.ts](../src/services/automation.ts#L97-L119) 新增 `reconcileRuns`，快照未变时复用原数组与对象引用，消除 `AutomationSetup` watcher 每 1.5s 假触发；
  - [AutomationTasks.vue](../src/components/AutomationTasks.vue#L79-L118) 在空闲且窗口隐藏时暂停轮询、空闲可见退避至 5s，存在活跃自动任务时保持 1.5s 轮询（确保最小化挂机仍正常执行封面导出），切回可见或启动任务立即唤醒；
  - [RunningTasks.vue](../src/components/RunningTasks.vue#L15-L44) 在窗口隐藏时暂停轮询、空闲可见退避至 10s，切回可见立即补刷；
  - [WritingPage.vue](../src/modules/writing/WritingPage.vue#L199-L216) 与 [第 473 行](../src/modules/writing/WritingPage.vue#L473-L476) 仅在存在活跃音频任务时触发 15s/30s 定时，并将挂载初始化的 `refreshAutomation()` 与 `load()` 改为并行。
- **验收标准**：
  - [x] 未变化快照复用原数组与条目引用（`tests/automation.test.ts`）；
  - [x] 自动制作阶段推进、暂停、语音提醒、封面自动导出与创作页加载回归全过。

### 15 · 字幕校对提效：缓存 LCS Diff、批量查找替换与键盘校对流

- **实现**：
  - [subtitles.ts](../src/modules/video/subtitles.ts#L28-L96)：`subtitleOriginalDiff` 增加 512 条上限的缓存；新增 `replaceAllSubtitleMatches` 在单次线性扫描内仅替换字幕正文并保留全部 BOM、CRLF 与时间码；
  - [VideoSubtitleEditor.vue](../src/modules/video/VideoSubtitleEditor.vue#L28-L92)：在 `compared` 计算属性中预计算缓存 diff；工具栏新增「批量替换」面板（实时命中句数/次数统计、一键全部替换、单句仍可恢复原文）；字幕编辑框支持 `Alt+空格`（试听/停止当前句）、`Alt+↑/↓`（切换上下句并聚焦）、`Alt+R`（恢复当前句原文），输入法组字期间自动屏蔽。
- **验收标准**：
  - [x] 批量替换保留全部时间码与未命中条目，支持单条恢复原文（`tests/video-subtitles.test.ts` 全部通过）；
  - [x] 快捷键在播放/停止、恢复原文与上下句聚焦跳转下均通过单测验证。

### 16 · 大文本轻量化、输入法防抖、全站 `Ctrl / ⌘ + S` 与轻量封面校验

- **实现**：
  - 新增零数组分配字数统计 [text.ts](../src/lib/text.ts) 与通用保存快捷键 [useSaveShortcut.ts](../src/composables/useSaveShortcut.ts)；
  - [ProjectChapters.vue](../src/modules/projects/ProjectChapters.vue)、[NarrationPanel.vue](../src/modules/writing/NarrationPanel.vue)、[ProjectPage.vue](../src/modules/projects/ProjectPage.vue)、[WritingPage.vue](../src/modules/writing/WritingPage.vue)、[PublishingPage.vue](../src/modules/publishing/PublishingPage.vue) 改用 `countChars` 与字段级浅比较 `dirty`（消除 3～10 万字逐字 `JSON.stringify` 与数组分配）；
  - 全站编辑页补齐 `Ctrl / ⌘ + S`（新增覆盖 `ProjectPage`、`ProjectChapters`、`PublishingPage`、`ModelsPage`，弹窗开启及输入法组字时不触发）；
  - [ProjectsPage.vue](../src/modules/projects/ProjectsPage.vue) 与 [PublishQueuePage.vue](../src/modules/publishing/PublishQueuePage.vue) 搜索框增加中文输入法 `compositionstart`/`compositionend` 保护，避免拼音组字期间频繁 `router.replace` 与查询 SQLite；
  - [PublishingPage.vue](../src/modules/publishing/PublishingPage.vue#L392) 确认前封面校验切换至 `readCoverExport(props.id, id, true)`（Rust 端仅 36 字节头尾校验、0 字节 IPC 载荷）；
  - [VideoSubtitleSettings.vue](../src/components/VideoSubtitleSettings.vue) 字幕字号滑块统一升级为 `Slider` 组件，1920×1080 蓝金预览 Canvas 改为 `requestAnimationFrame` 合帧重绘。
- **验收标准**：
  - [x] 全部编辑页与大文本表单单测（`projects`、`chapters`、`narration`、`ai`、`publishing`、`publish-queue`、`video`）全过；
  - [x] `ProjectPage` 支持 `Ctrl+S` 且弹窗开启时拦截（`tests/ui-refinement.test.ts`）。

---

## P3 · 深度流程与架构演进（已完成）

### 17 · 其余重 I/O 同步命令异步化 & Rust 事件推送

- **实现**：
  - 将 [publish_commands.rs](../src-tauri/src/publish_commands.rs)（`list_publish_queue`/`list_publish_history`/`list_publish_tasks`/`prepare_publish_task`）、[video_commands.rs](../src-tauri/src/video_commands.rs)（`read_video_image`/`list_video_jobs`）、[commands.rs](../src-tauri/src/commands.rs)（`workflow_snapshot`/`list_assets`/`list_music_assets`/`delete_chapter`）与 [automation.rs](../src-tauri/src/automation.rs)（`automation_snapshot`）统一迁入 `async fn` + `tauri::async_runtime::spawn_blocking`，消除磁盘/SQLite 重查询阻塞主 IPC 线程；
  - 在 [completion.rs](../src-tauri/src/completion.rs) 新增轻量事件推送 `workflow_changed`（`workflow-changed`）与 `automation_changed`（`automation-changed`，同步通知 `workflow-changed`），并在自动流程启动/控制/推进/封面回调、视频任务启动/继续/试片/取消、单人配音启动/结束/取消及全部 `completion::notify` 写入点推送；
  - [AutomationTasks.vue](../src/components/AutomationTasks.vue) 与 [RunningTasks.vue](../src/components/RunningTasks.vue) 订阅对应 Tauri Event（桌面端注册、卸载清理）即时触发刷新，空闲可见兜底轮询进一步放宽至 15s / 30s（活跃自动任务保持 1.5s 轮询以确保最小化挂机稳定导出封面）。
- **验收标准**：
  - [x] `cargo fmt --check`、`cargo clippy --locked --all-targets -- -D warnings` 与 Rust 全量测试（含权限集成测试）全部通过；
  - [x] `tests/automation-tasks.test.ts` 与 `tests/automation.test.ts` 全过。

### 18 · 自动队列环境探针缓存、多章节批量管理与音频/语音缓存调优

- **环境探针缓存**：
  - [video/environment.rs](../src-tauri/src/video/environment.rs) 新增 10 分钟内存缓存（`inspect_cached` / `store_cache` / `invalidate_cache`），按 `(VideoSettings, needs_transcription, mode)` 缓存已通过（`ready`）的探测报告并校验关键可执行文件/目录仍存在；失败报告绝不缓存；
  - [automation.rs](../src-tauri/src/automation.rs) `start_automation` 改用 `inspect_cached`，连续排队多章不再重复阻塞执行 Node + Python 探针；[video_commands.rs](../src-tauri/src/video_commands.rs) 在显式「一键检查环境」或 `save_video_settings` 修改路径时主动失效缓存。
- **多章节批量管理与快速流转**：
  - 后端 [database/chapters.rs](../src-tauri/src/database/chapters.rs) 新增 `delete_chapter` 事务方法，删除前核查全部 8 张关联表（`writing_versions`/`ai_tasks`/`audio_jobs`/`video_jobs`/`automation_runs`/`cover_versions`/`publish_tasks`/`assets`），有创作记录或素材时拒绝删除并保护成果，未使用章节连同对应 `editor_drafts` 一并删除；通过 [commands.rs](../src-tauri/src/commands.rs) 暴露并在 [permissions/projects.toml](../src-tauri/permissions/projects.toml) 授权；
  - 新增纯函数拆分工具 [chapterSplit.ts](../src/lib/chapterSplit.ts)，支持中文「第X章/节/回/篇/卷/部」、序言/尾声、英文 `Chapter` 与 Markdown `#`/`##` 标题识别（过滤带句末标点的普通正文句，标记超 10 万字章节）；
  - [ProjectPage.vue](../src/modules/projects/ProjectPage.vue) 新增「章节精讲管理」面板（已保存章节总览、一键编辑/进入内容创作/安全删除确认，以及「批量拆分导入章节」支持选择 TXT/Markdown 或粘贴全文、勾选过滤、在线改名与逐章容错导入），并同步更新 [ProjectNavigation.vue](../src/components/ProjectNavigation.vue) 顶部范围缓存；
  - [ProjectChapters.vue](../src/modules/projects/ProjectChapters.vue) 新增「保存并进入内容创作」快捷按钮，保存后直接进入该章内容创作页。
- **离线语音包 MP3 瘦身、波形缓存与四大核心页面拆瘦**：
  - 20 份离线语音提醒文件由 `src/assets/voice/*.wav`（4,247.8 KB）经 FFmpeg 统一转码为 64 kbps 单声道 22050 Hz `src/assets/voice/*.mp3`（**785.5 KB**，净减 **3,462.3 KB / 81.5%**），同步更新 [generate-voice-reminders.ps1](../scripts/generate-voice-reminders.ps1)、[voice-reminders.test.ts](../tests/voice-reminders.test.ts) 与 [creator-delivery.mjs](../tests/browser/creator-delivery.mjs)；
  - [voiceReminders.ts](../src/services/voiceReminders.ts) 切换至 `*.mp3`、新增按 `AudioContext` 隔离的 `WeakMap` 已解码 `AudioBuffer` 缓存（重复播报免 `fetch` 与免重解码），并将 `received` 去重集合收敛至 500 条上限；
  - [audioWaveform.ts](../src/services/audioWaveform.ts) 将波形峰值缓存由 4 条升级为 32 条真 LRU（约 64 KB）；
  - 将四大核心工作台页面按高内聚子领域拆分为 16 个清晰模块（4 页主文件共缩减 **2,567 行**）：
    - [CoversPage.vue](../src/modules/covers/CoversPage.vue)（1,964 → 1,206 行）：拆出 `CoverStyleTab.vue`、`CoverBackgroundTab.vue`、`CoverBackgroundAdjustments.vue`、`CoverHistoryPanel.vue`；
    - [PublishingPage.vue](../src/modules/publishing/PublishingPage.vue)（1,913 → 1,225 行）：拆出 `PublishCopyCard.vue`、`PublishAssetsCard.vue`、`PublishSettingsCard.vue`、`PublishRecordDialog.vue`；
    - [WritingPage.vue](../src/modules/writing/WritingPage.vue)（1,584 → 921 行）：拆出 `writingFields.ts`、`WritingRevisionPanel.vue`、`WritingAudioPanel.vue`、`WritingCandidatePanel.vue`、`WritingHistoryPanel.vue`；
    - [VideoPage.vue](../src/modules/video/VideoPage.vue)（1,514 → 1,056 行）：拆出 `VideoSetupPanel.vue`、`VideoStoryboardPanel.vue`、`VideoPreviewPanel.vue`。
- **验收标准**：
  - [x] 环境探针缓存命中、路径缺失自动失效、失败不缓存与 `invalidate_cache` 清空通过 Rust 单测；
  - [x] `delete_chapter` 删除空章节/草稿与拒绝删除已创作章节通过 Rust 单测；
  - [x] 拆章算法、「保存并进入内容创作」、波形 >4 条 LRU、离线 MP3 语音与 `AudioBuffer` 缓存及四大页面全套行为回归均通过全量 Vitest（43/43 文件、725/725 项）。

---

## P3 收尾（语音包瘦身与大页面拆瘦）验证记录（2027-01-02）

| 命令 | 结果 |
| :--- | :--- |
| `npm run lint`（`eslint . --max-warnings 0`） | 退出码 0（0 errors, 0 warnings） |
| `npm run build`（`vue-tsc --noEmit && vite build`） | 退出码 0（20 份语音打包产物为 30.76–58.55 kB `.mp3`） |
| `npx vitest run --maxWorkers=2` | **43/43 文件、725/725 项全部通过** |
| `git diff --check` | 退出码 0 |

**未覆盖范围**：本轮仅改前端组件、静态语音资源与生成脚本（未修改 Rust 源码）；尚未在桌面实机听检 20 条 MP3 语音播报与四大拆分页交互。

---

## P3 实施验证记录（2027-01-02）

| 命令 | 结果 |
| :--- | :--- |
| `npm run lint`（`eslint . --max-warnings 0`） | 退出码 0（0 errors, 0 warnings） |
| `npm run build`（`vue-tsc --noEmit && vite build`） | 退出码 0 |
| `npx vitest run tests/chapter-split.test.ts tests/chapters.test.ts tests/projects.test.ts tests/audio-waveform.test.ts tests/voice-reminders.test.ts tests/automation.test.ts tests/automation-tasks.test.ts tests/coverRenderer.test.ts tests/covers.test.ts tests/video-subtitles.test.ts tests/video.test.ts tests/publishing.test.ts tests/publish-queue.test.ts tests/narration.test.ts tests/ai.test.ts tests/ui-refinement.test.ts --maxWorkers=2` | 16/16 文件、**496/496** 项全部通过 |
| `. ./.tools/env.ps1; cargo fmt --manifest-path src-tauri/Cargo.toml --check; cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings; cargo test --manifest-path src-tauri/Cargo.toml --locked -- --quiet` | 退出码 0；`fmt` / `clippy` 零警告；Rust 单元测试 **419 passed, 0 failed, 3 ignored** + `music_permissions` 集成测试 **2/2 passed** |
| `git diff --check` | 退出码 0 |

**未覆盖范围**：尚未执行 `npm run desktop:dev` / `desktop:build` 的桌面实机目视与真机多章节连续排队验收。

## P2 实施验证记录（2027-01-02）

| 命令 | 结果 |
| :--- | :--- |
| `npm run lint`（`eslint . --max-warnings 0`） | 退出码 0（0 errors, 0 warnings） |
| `npm run build`（`vue-tsc --noEmit && vite build`） | 退出码 0（34.52s） |
| `npx vitest run tests/coverRenderer.test.ts tests/covers.test.ts tests/automation.test.ts tests/automation-tasks.test.ts tests/video-subtitles.test.ts tests/video.test.ts tests/publishing.test.ts tests/publish-queue.test.ts tests/projects.test.ts tests/chapters.test.ts tests/narration.test.ts tests/ai.test.ts tests/ui-refinement.test.ts --maxWorkers=2` + 复跑 `tests/coverRenderer.test.ts` | 13/13 文件、**480/480** 项全部通过 |
| `. ./.tools/env.ps1; cargo fmt --manifest-path src-tauri/Cargo.toml --check; cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings; cargo test --manifest-path src-tauri/Cargo.toml --locked --lib -- --quiet` | 退出码 0；`fmt` / `clippy` 零警告；**417 passed, 0 failed, 3 ignored** |
| `git diff --check` | 退出码 0 |

**未覆盖范围**：尚未执行 `npm run desktop:dev` / `desktop:build` 的桌面实机目视与长字幕/高分封面交互验收。

## P0 / P1 实施验证记录（2027-01-02）

| 命令 | 结果 |
| :--- | :--- |
| `npm run lint`（`eslint . --max-warnings 0`） | 退出码 0（0 errors, 0 warnings） |
| `npm run build`（`vue-tsc --noEmit && vite build`） | 退出码 0（20.04s） |
| `npx vitest run tests/automation.test.ts tests/ui-refinement.test.ts tests/audio-waveform.test.ts tests/theme.test.ts tests/projects.test.ts --maxWorkers=2` | 5/5 文件通过（含新增防呆、导航进度缓存与波形 GPU 合成测试） |
| `npx vitest run tests/video.test.ts` | 1/1 文件、57/57 项通过（合计 6 文件 **173/173** 项通过） |
| `. ./.tools/env.ps1; cargo fmt --manifest-path src-tauri/Cargo.toml --check; cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings; cargo test --manifest-path src-tauri/Cargo.toml --locked --lib -- --quiet` | 退出码 0；`fmt` / `clippy` 零警告；**417 passed, 0 failed, 3 ignored**（含新增 WAL 与轻量 PNG 校验测试） |
| `git diff --check` | 退出码 0 |

**未覆盖范围**：尚未执行 `npm run desktop:dev` / `desktop:build` 的 Windows WebView2 桌面端目视验收（弹窗/下拉/折叠动效、深色冷启动无闪屏、3D 书封跟手度与音频波形播放帧率建议在桌面实机走查一次）。
