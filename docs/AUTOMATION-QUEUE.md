# 自动制作顺序队列

更新：2026-12-09。版本影响：feat / minor，不手动修改版本号。

## 使用与验收标准

1. 启动第一项自动制作后，可切换到另一章节或书籍，独立设置参数并点击“加入自动制作队列”。
2. 后续任务显示“排队中 · 第 N 位”；设置、章节原文、封面样式、音乐、模型及账号按加入时保存，排队不提前创建模型或音频子任务。
3. 全局一次只执行一项，按加入顺序接续。队列共用已确认的发布账号，加入时不导航或检查正在工作的抖音上传页面；执行发布时保留原账号核验。
4. 当前流程暂停、报错、等待处理或等待最终发布时，后面的任务保持等待。亲自完成发布并记录实际结果，或停止当前流程后，队列自动接续。未完成的音频、视频或生成子任务会继续阻挡领取，避免重叠。
5. 排队任务支持“取消排队”，其他任务相对顺序不变。同一书籍／章节范围不能重复加入；相同请求键重试复用原任务。排队不能通过“继续”插队。
6. 切换页面不影响后台调度。重开应用时原执行项按已有规则暂停，队列保留；核对并继续／停止原任务后再接续。应用关闭期间不会执行。

## 实现

- `src-tauri/src/database/automation.rs`：持久化 queued、同范围去重、事务领取和 FIFO 快照。
- `src-tauri/src/automation.rs` 与 `lib.rs`：应用级每秒调度，复用原 drive 状态机及单运行槽；前端轮询只读取状态。
- `src/components/AutomationSetup.vue`：锁定范围由全局收敛为当前书籍／章节，新增入队操作与等待说明。
- `src/components/AutomationTasks.vue`、`src/services/automation.ts`：queued 类型、顺序、取消与状态显示。排队项不显示正在执行的阶段。
- `tests/automation*.test.ts`、`src-tauri/src/database/automation_tests.rs`：顺序、保存、取消、重复提交、输入冻结、重启和备份升级回归。

## 数据库

迁移 `0029_automation_queue.sql` 将 schema 升至 v29，重建 automation_runs 的状态约束以接纳 queued，保留全部原有列、任务、成果关联与发布标记。原唯一活动索引继续约束 running / paused / waiting_user / awaiting_publish，仅 queued 不占用执行位。队列使用表内 rowid 的插入顺序；无第二套队列数据源，无新增依赖。

历史备份测试夹具改为从对应版本迁移生成原始表结构，并按字段名搬运；备份结构校验未放宽。

## 实际验证

- `npm run build`：通过，含 vue-tsc；仍有已有的 bundle 超过 500 kB 提示。
- `npm run lint`：通过。首轮新增提示段存在 Vue 属性换行警告，修正后通过。
- `npx vitest run tests/automation.test.ts tests/automation-tasks.test.ts tests/automation-presets.test.ts tests/automation-account-preference.test.ts --maxWorkers=2`：65 项通过。
- 先执行 `. ./.tools/env.ps1`，再运行 `cargo test --manifest-path src-tauri/Cargo.toml --locked --lib -- --quiet`：376 项通过、3 项原有忽略。首轮发现旧备份夹具结构不匹配，恢复精确旧结构后全量通过。
- 同一 Rust 环境执行 `npm run check:rust`：fmt 与 Clippy all-targets、deny warnings 通过。
- `git diff --check`：通过。
- `npm run dev -- --port 1420` + ego-browser：真实 Vue 组件的隔离夹具展示一项执行中、两项排队，1380px／768px 无横向溢出。证据保存在未纳入版本控制的 `output/automation-queue/queue.png`、`queue-narrow.png`；不代表原生 IPC 或真实账号端到端验收。

## 尚未完成的桌面验收

未制作安装包、提交、调用真实模型或操作正式发布账号。下一步使用包含本次修改的新桌面构建，依次加入三个章节，验证第一项完成发布并记录结果后第二项自动启动；再核对取消中间项、重启后继续原任务的实际表现。
