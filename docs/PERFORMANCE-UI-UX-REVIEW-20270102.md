# 书引 AI 流程、交互、性能与动效深度优化清单

审查日期为 2027-01-02，基线为 `c4305ec`（承接 [2027-01-01 审查与修复清单](PERFORMANCE-UI-UX-REVIEW-20270101.md) 之后的最新代码）。共梳理 4 个批次（P0～P3）、18 项具体优化：其中 **P0（后端性能与前端防呆，6 项）** 与 **P1（全站动效丝滑度与 GPU 合成，6 项）** 已在同日完成落地与前后端自动化复测；**P2（高频创作性能与交互，4 项）** 与 **P3（深度流程与架构演进，4 项）** 列为待实施切片，保留源码定位与验收标准供后续按批推进。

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

## P2 · 高频创作性能与交互增强（待实施）

### 13 · 封面工坊 Canvas 排版与导出全链路提速

- **现状定位**：
  - [coverRenderer.ts](../src/services/coverRenderer.ts#L46-L70)：`fitText()` 从 `requestedSize` 逐像素线性 `size--`（最坏 120 轮 `Intl.Segmenter` + `measureText`）；
  - [coverRenderer.ts](../src/services/coverRenderer.ts#L159)：每次 `renderCover` 无条件重设 `canvas.width/height`，反复销毁重建 8 MB 级 GPU 纹理；
  - [CoversPage.vue](../src/modules/covers/CoversPage.vue#L283-L320) & [第 357 行](../src/modules/covers/CoversPage.vue#L357)：每次按键/拖滑块同步以全输出分辨率重绘主画布 + 全部 3 个缩略图（≈700 万像素），缺少 `requestAnimationFrame` 合帧；
  - [coverRenderer.ts](../src/services/coverRenderer.ts#L132-L145) & [CoverThumbnail.vue](../src/components/CoverThumbnail.vue#L17)：`FileReader.readAsDataURL` 产生膨胀 33% 的 Base64 字符串常驻内存；
  - [coverRenderer.ts](../src/services/coverRenderer.ts#L212)：导出 PNG 用 `Array.from(new Uint8Array(...))` 生成数百万整数 JSON 数组跨 IPC 传输。
- **建议**：`fitText` 改二分查找（最多 7 轮）；仅尺寸变化时重置画布宽高；`paint()` 用 rAF 合帧且仅更新当前尺寸缩略图（或直接从主画布缩绘）；图片解码改用 `URL.createObjectURL` + 及时 `revokeObjectURL`；导出改用 Tauri 2 原生二进制载荷（`InvokeBody::Raw`）。
- **验收标准**：
  - [ ] 封面预览字号/换行结果与旧版像素一致，极端长文案渲染耗时显著下降；
  - [ ] 批量导出三尺寸封面通过 `tests/coverRenderer.test.ts`、`tests/covers.test.ts` 与 Rust `m3_tests`，无 Base64/ObjectURL 泄漏。

### 14 · 全局任务轮询减噪与 `automationRuns` 差量复用

- **现状定位**：[AutomationTasks.vue](../src/components/AutomationTasks.vue#L81-L87) 与 [RunningTasks.vue](../src/components/RunningTasks.vue#L19) 在空闲及窗口隐藏（`document.hidden`）时仍分别每 1.5s / 3s 轮询；[automation.ts](../src/services/automation.ts#L107) 未像 `useWorkflow.ts` 那样做 `reconcile`，每次整数组替换导致 [AutomationSetup.vue](../src/components/AutomationSetup.vue#L156-L173) watcher 每 1.5s 假触发；[WritingPage.vue](../src/modules/writing/WritingPage.vue#L199-L216) 无活跃音频任务时仍每 15s 轮询且 [第 473 行](../src/modules/writing/WritingPage.vue#L473-L476) 串行等待 `refreshAutomation()` 后再 `load()`。
- **建议**：为 `automation.ts` 增加 `reconcile`；`document.hidden` 时暂停轮询并在 `visibilitychange` 切回时校准；空闲无活跃任务时降低轮询频率或由前端动作唤醒；`WritingPage` 仅在存在活跃音频任务时开启 15s 定时，挂载并发初始化。
- **验收标准**：
  - [ ] 空闲及后台窗口下不再触发高频 IPC 轮询；
  - [ ] 自动制作阶段推进、暂停、错误语音提醒、封面自动导出均无漏报或延迟回归。

### 15 · 字幕校对提效：缓存 LCS Diff、批量查找替换与键盘校对流

- **现状定位**：[VideoSubtitleEditor.vue](../src/modules/video/VideoSubtitleEditor.vue#L28-L31) 单句编辑每次拼接并正则重解析全量 SRT，[第 284 行](../src/modules/video/VideoSubtitleEditor.vue#L284) 模板直接调用 O(N·M) `subtitleOriginalDiff`；缺少「批量查找替换」与纯键盘试听/切句快捷键；字幕列表外层 `max-h-[680px] overflow-auto` 易拦截外层页面滚轮。
- **建议**：按 `(original, current)` 缓存 diff 结果；提供「查找并替换（本条 / 全部匹配）」面板；支持 `Alt+Space` 试听/暂停当前句、`Alt+↑/↓` 切换上下句聚焦；优化内嵌滚动交互。
- **验收标准**：
  - [ ] 批量替换保留全部时间码与未命中条目，支持单条恢复原文并计入脏状态与自动暂存；
  - [ ] 快捷键在输入法组字及弹窗打开时不误触。

### 16 · 大文本编辑优化、搜索防抖与全站 `Ctrl / ⌘ + S` 统一

- **现状定位**：[ProjectChapters.vue](../src/modules/projects/ProjectChapters.vue#L25-L28)（最多 10 万字）、[NarrationPanel.vue](../src/modules/writing/NarrationPanel.vue#L22)（最多 3 万字）与 [WritingPage.vue](../src/modules/writing/WritingPage.vue#L76) 每次按键均执行 `[...text].length`（数组分配）与整对象 `JSON.stringify` 判脏；[useQueryState.ts](../src/composables/useQueryState.ts#L13) 搜索框逐字触发 `router.replace` 并在 [PublishQueuePage.vue](../src/modules/publishing/PublishQueuePage.vue#L65) 逐字查询 SQLite；`Ctrl/⌘+S` 仅覆盖创作页与视频页，未覆盖书籍资料、章节、封面工坊、发布准备与模型设置；[PublishingPage.vue](../src/modules/publishing/PublishingPage.vue#L392) 确认前调用 `readCoverExport` 下载完整 PNG 仅做存在校验；[VideoSubtitleSettings.vue](../src/components/VideoSubtitleSettings.vue#L86-L95) 滑块仍为原生 `input[type=range]` 且无 rAF 节流。
- **建议**：大文本字数改无分配计数、`dirty` 改字段浅比较；搜索输入 200ms 防抖；抽公共 `useSaveShortcut` 覆盖全部编辑页；发布页封面校验改用轻量 `verify_cover_export` 命令；字幕字号滑块统一替换为 `Slider` + rAF 重绘。
- **验收标准**：
  - [ ] 10 万字章节连续输入无主线程掉帧；
  - [ ] 全部编辑页支持 `Ctrl/⌘+S` 且在弹窗打开时不触发；
  - [ ] 已发布列表搜索防抖期间无冗余 SQLite 查询。

---

## P3 · 深度流程与架构演进（待实施）

### 17 · 其余重 I/O 同步命令异步化 & Rust 事件推送

- **现状定位**：[cover_commands.rs](../src-tauri/src/cover_commands.rs#L106-L143)（`save_cover_version`/`read_cover_background`/`read_cover_export`）、[publish_commands.rs](../src-tauri/src/publish_commands.rs#L75)（`prepare_publish_task`）、[video_commands.rs](../src-tauri/src/video_commands.rs#L269)（`list_video_jobs`）及 `workflow_snapshot`/`automation_snapshot` 仍为同步 `pub fn`；全局状态仍依赖前端定时轮询。
- **建议**：逐步迁入 `async` + `spawn_blocking`；在 Rust 状态写入点发出轻量 `workflow-changed` / `automation-changed` Tauri Event，从根源消除空闲轮询。

### 18 · 自动队列环境探针缓存、章节批量管理与资源瘦身

- **环境探针缓存**：[automation.rs](../src-tauri/src/automation.rs#L103-L114) 连续排队时对未变更的 `(VideoSettings, videoMode)` 增加短期（如 5–10 分钟）内存缓存，修改设置或显式检查时立即失效，避免连排 5 章连等 5 次 Node + Python 探针。
- **多章节批量管理**：在 [ProjectPage.vue](../src/modules/projects/ProjectPage.vue) 与 [ProjectChapters.vue](../src/modules/projects/ProjectChapters.vue) 补充章节列表总览、删除/重排、保存后一键进入内容创作，以及从已绑定原书按章节标题预览拆分导入。
- **静态资源与组件拆分**：`src/assets/voice/*.wav`（20 文件约 4.3 MB）转压缩格式并由 [voiceReminders.ts](../src/services/voiceReminders.ts#L60-L62) 缓存 `AudioBuffer`；[audioWaveform.ts](../src/services/audioWaveform.ts#L31) 提高波形峰值缓存上限（仅占 ~2 KB/条）；将 1,500～1,900 行的四大核心页面（`CoversPage`、`PublishingPage`、`WritingPage`、`VideoPage`）按子领域渐进拆分为高内聚子组件。

---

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
