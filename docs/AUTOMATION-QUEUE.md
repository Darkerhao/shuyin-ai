# 自动制作顺序队列

更新于 2026-12-30。兼容功能增强，按 feat / minor 评估。

## 全自动提交抖音（2026-12-30）

在 Windows 桌面端打开整书或章节的「自动制作」，将「完成后交付方式」设为「全自动提交抖音」。登录并核对发布账号，选择合集、保存权限和发布时间，勾选本次公开投稿授权后启动。选「立即发布」会在制作完成后直接投稿。选「定时发布」会向抖音提交预约，排队任务沿用前一项的时间规则。保持应用运行，正常流程无需在抖音窗口再次点击。

默认仍为「放入待发布池」。预设能保存交付方式，不能代替本次授权。旧任务、单独进入发布详情、手动接管后的继续填写和快手均不会触发新的自动点击。请在授权前确认内容合规，自动投稿不会等待试听音频提醒。

1. 制作完成后复用任务包、上传和填写流程。点击前回读账号、成片、标题、正文、话题、横竖封面、合集、公开范围、保存权限和时间。窗口被占用、账号变化、必填声明、验证或页面变化时保留现场，按提示处理。程序不替用户确认声明或验证码。
2. 校验通过后先在 SQLite 写入防重标记，再点击唯一可用的「发布」。收到本次「发布成功」提示后释放窗口绑定并接续队列。到「发布任务 → 已提交」查看。平台审核或定时等待期间，作品未必已公开。
3. 页面中断、出现二次确认或 20 秒内未识别成功提示时，到「发布任务 → 待核对」查看，并先核对抖音窗口和作品管理。重启不会重发。确认平台未受理时可处理原网页，必要时新建任务。已提交和待核对的原任务均锁定，作品实际公开后可另行登记时间和链接。

验证范围包括本地编辑器夹具、任务授权、SQLite 升级、重启防重和状态展示。尚未用真实账号投稿。抖音网页可能变更，未验证实际账号的发布权限、声明要求、按钮、成功提示和最终公开结果。

## 生产队列与最终发布解耦（2026-12-26）

1. 自动制作新增「完成后交付方式」：新任务默认「放入待发布池（队列连续制作）」，旧任务缺省保留「制作后自动上传抖音」。
2. **放入待发布池（`pool`）**：渲染完成后自动创建发布任务、导出完整发布任务包（`publish_tasks.status = 'ready'`），发出任务包完成通知并结束本条生产流程（`automation_runs.status = 'completed'`），**立即释放执行槽启动队列下一项**；启动前无需打开或登录抖音窗口，仍支持选填绑定账号以便后续辅助上传沿用。
3. **制作后自动上传抖音（`upload`）**：保留原有打开抖音窗口上传填写至 `awaiting_publish` 的流程；但 `awaiting_publish` **不再占用单活动生产槽**，后续排队项可继续生产。同时仍先导出完整任务包，确保抖音窗口繁忙时成果已落入待发布池。
4. **重启与防重保护**：重启恢复时 `running` / `waiting_user` 转为 `paused`，`awaiting_publish` 保持原状态并递增 `run_id`，避免与新制作任务冲突；`mark_publish_task_upload_started` 仍拦截重复上传、已取消流程及已发布任务，同时允许待发布池中已 `completed` 的任务延迟执行一次辅助上传。
5. **待发布池上下文**：`PublishQueuePage` 与 `PublishingPage` 新增展示章节名、定时／保存权限／合集摘要及内容校核提醒（`contentCheckWarnings`）；列表点击只打开详情页，不自动触发上传。

## 使用与验收标准

1. 启动第一项自动制作后，可切换到另一章节或书籍，独立设置参数并点击“加入自动制作队列”。
2. 后续任务显示“排队中 · 第 N 位”；设置、章节原文、封面样式、音乐、模型及（可选）账号按加入时保存，排队不提前创建模型或音频子任务。
3. 全局一次只执行一项生产任务，按加入顺序接续。若已有绑定账号则队列共用该账号，加入时不导航或检查正在工作的抖音上传页面；执行辅助上传时保留原账号核验。
4. 当前生产任务暂停、报错或等待处理时，后面的任务保持等待。`pool` 模式完成放入待发布池、或 `upload` 模式进入 `awaiting_publish`、或停止当前流程后，队列立即接续。未完成的音频、视频或生成子任务会继续阻挡领取，避免重叠。
5. 排队任务支持“取消排队”，其他任务相对顺序不变。同一书籍／章节范围不能重复加入；相同请求键重试复用原任务。排队不能通过“继续”插队。
6. 切换页面不影响后台调度。重开应用时原执行项按已有规则暂停，队列和 `awaiting_publish` 项保留；核对并继续／停止原制作任务后再接续。应用关闭期间不会执行。

## 实现

- `src-tauri/migrations/0033_decouple_automation_publish.sql`：schema 升至 v33，将唯一索引 `automation_single_active` 收窄为 `status IN ('running','paused','waiting_user')`。
- `src-tauri/src/database/automation.rs`、`automation_presets.rs`、`publishing.rs`、`ai.rs`、`audio.rs`、`narration.rs`、`assets.rs`：支持 `publish_delivery`（`pool` / `upload`）、可选 `account`、`complete_automation_production`、非阻塞 `awaiting_publish`、重启分离恢复、延迟上传防重、待发布池章节名与内容提醒派生。
- `src-tauri/src/automation.rs`、`src-tauri/src/douyin_flow.rs`：`pool` 模式自动导出任务包后立即结束生产流程；`upload` 模式提前导出任务包并保持原上传流程。
- `src/components/AutomationSetup.vue`、`AutomationTasks.vue`、`src/services/automation.ts`、`automationPresets.ts`、`src/types/publishing.ts`、`src/modules/publishing/PublishQueuePage.vue`、`PublishingPage.vue`：默认「放入待发布池」、可选账号与「暂不绑定账号」、状态栏并发展示与「前往待发布池」入口、列表与详情展示章节及内容校核提醒。

## 数据库

迁移 `0029_automation_queue.sql` 将 schema 升至 v29，重建 automation_runs 的状态约束以接纳 queued，保留全部原有列、任务、成果关联与发布标记。队列使用表内 rowid 的插入顺序；无第二套队列数据源，无新增依赖。迁移 `0033_decouple_automation_publish.sql` 将 schema 升至 v33，仅重建 `automation_single_active` 唯一索引以排除 `awaiting_publish`，无表结构或列变更。

## 实际验证（2026-12-26，评审修复后）

已完成 [代码评审](AUTOMATION-QUEUE-REVIEW-20261226.md) 全部 10 项修复（3 项 P1、5 项 P2、2 项 P3），无新增 SQL 迁移或依赖：

- **P1-01**：自动上传进入 `publishing` 前及并发竞争时检测到抖音窗口被其他任务占用（且 `!publish_started`），安全停留在 `awaiting_publish` 待发布池并放行后续队列。
- **P1-02**：`pool` 模式新增显式 `bindAccount` 字段，未绑定账号时绝不探测或导航已打开的手动抖音窗口。
- **P1-03**：所有自动流程绑定发布任务统一写入 `douyin_collection` JSON（区分指定合集、明确不加入 `name: null` 与手动未设置 `NULL`）；未绑账号任务在上传时绑定新确认账号并按名称唯一匹配（不落入账号默认合集）。
- **P2-01 & P2-05**：抽取公共 `ensure_ready_publish_package()`，在两模式分支前执行一次定时续期、有效任务包复用（不重复建目录或通知）与损坏重建。
- **P2-02**：`AutomationSetup` 的「打开抖音并读取账号」仅在 `!!queueAccount`（队列已有账号）时禁用，允许在未绑账号的入池队列后追加自动上传任务。
- **P2-03**：`AutomationTasks` 的 `needsIntervention` 不再把 `awaiting_publish` 的正常提示语 `run.error` 当作需要干预，并发生产时折叠条正确显示「进行中 · …」。
- **P2-04**：`WritingPage` 改用共享 `isProductionQueueRun`，仅剩 `awaiting_publish` 记录时解锁同章节手动创作入口。
- **P3-01 & P3-02**：`DouyinVerification` 与 `PublishQueuePage` 在上传前即展示已保存的抖音合集意图（含明确不加入）；前后端统一复用 `PRODUCTION_SLOT_STATUSES`、`PRODUCTION_QUEUE_STATUSES` 及 `isActiveAutomationRun` / `isProductionQueueRun` / `occupiesProductionSlot` / `isAwaitingPublishRun`。

最终验证结果：
- `. ./.tools/env.ps1; cargo fmt --manifest-path src-tauri/Cargo.toml --check` → 退出码 0；
- `. ./.tools/env.ps1; cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings` → 退出码 0（零警告）；
- `. ./.tools/env.ps1; cargo test --manifest-path src-tauri/Cargo.toml --locked --lib -- --quiet` → 退出码 0（**409 passed, 0 failed, 3 ignored**）；
- `npm run lint` → 退出码 0（0 errors, 0 warnings）；
- `npm run build`（含 `vue-tsc --noEmit` 与 `vite build`）→ 退出码 0（51.31s，仍有既有大于 500 kB chunk 提示）；
- `npx vitest run --maxWorkers=2` → 退出码 0（**42/42 文件、681/681 项全部通过**）；
- `git diff --check` → 退出码 0。

## 尚未完成的桌面验收

未打包安装 Windows 桌面程序、未提交、未调用真实模型或操作真实抖音／快手账号。下一步在包含本次改动的新桌面构建中，以「放入待发布池」连续加入 3 个以上章节，验证前一条完成任务包导出后无需手动点击发布即自动启动下一章，再到「发布任务 · 待发布」核对章节名、内容提醒并逐条辅助上传。
