# 快手发布合集与原生时间控件（2026-12-19）

## 需求

1. 发布准备的「定时发布时间」不要再自建日历+时分下拉，改用现成组件；打开默认选择当前时间。
2. 快手发布设置需要支持选择合集（对应快手官方「加入合集」）。

## 实现

### 时间控件（发布页）

- `src/modules/publishing/PublishingPage.vue` 的「定时发布时间（北京时间）」与「实际发布时间」由自建 `DateTimePicker` 改为浏览器原生 `Input type="datetime-local"`（沿用 `@/components/ui/input` 的统一样式与 `type` 属性透传），不再手写日历和小时/分钟下拉。
- 切到「定时发布」时默认填入当前北京时间（精确到分钟，格式 `YYYY-MM-DDTHH:mm:00+08:00`）；「记录发布成功」的实际发布时间此前已默认当前设备本地时间。
- 时间校验、快照与备份逻辑不变（`publishScheduleError` 仍按平台校验）。
- `src/components/ui/date-time-picker/DateTimePicker.vue` 仍被自动制作设置使用，本次保留未删。

### 快手合集

- 前端：快手发布设置新增「加入合集（选填）」文本输入，可自由填写合集完整名称，并用原生 `datalist` 提供已有本地候选（读取自 `douyin_collection_options`）供选择；留空表示不加入合集。候选读取在点击「读取快手账号」时懒加载，不新增存储键。出于发布表单的原生校验安全，合集输入不使用 `required`（早期试用共享 `SavedOptionInput` 时其 `required` 会导致整张发布表单 `submit` 被浏览器拦截，已改为普通输入）。
- 数据类型：`PublishInput` 新增可选 `kuaishouCollection`；随任务草稿、保存、快照与完整备份保留。
- 后端：新增迁移 `0032_kuaishou_collection.sql`，`publish_tasks` 增加可空 `kuaishou_collection TEXT`；`save_publish_task`/`load`/`publish_snapshot` 读写该列。
- 辅助上传：`start_kuaishou_task` 从任务快照读取合集名并传给 `kuaishou_editor.js`；脚本在快手官方「加入合集」下拉按名称匹配唯一选项并选中，填写后回读校验。无法定位控件、找不到或不可选时明确报错交由人工在快手页面核对，不静默失败或误点。

## 修改文件

- 前端：`src/modules/publishing/PublishingPage.vue`、`src/types/publishing.ts`、`tests/publishing.test.ts`。
- 后端：`src-tauri/src/database/publishing.rs`、`src-tauri/src/database.rs`、`src-tauri/src/kuaishou.rs`、`src-tauri/src/kuaishou_editor.js`、`src-tauri/src/automation.rs`、`src-tauri/src/douyin.rs`、`src-tauri/src/database/m4_tests.rs`。
- 迁移：`src-tauri/migrations/0032_kuaishou_collection.sql`。

## 数据库变更

`0032_kuaishou_collection.sql`：`ALTER TABLE publish_tasks ADD COLUMN kuaishou_collection TEXT;`。仅新增可空列，历史任务为 NULL（不加入合集），不改写既有 `douyin_collection` 或其他字段。schema v32。

## 实际验证

| 命令 | 结果 |
| --- | --- |
| `npm run typecheck` | 通过 |
| `npm run lint` | 通过（`--max-warnings 0`） |
| `npx vitest run tests/publishing.test.ts` | 49 项通过（含新增"定时默认当前时间""快手合集随任务保存"用例） |
| `npx vitest run tests/date-time-picker.test.ts`（单 worker） | 3 项通过 |
| `npx vitest run <其余相关文件> --maxWorkers=1` | 309 项通过（jsdom 高并发下个别 5s 超时的文件单 worker 全过，属环境波动非代码） |
| `cargo fmt --manifest-path src-tauri/Cargo.toml` | 已执行，无格式问题 |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked --lib -- kuaishou_collection publish_settings platform_migration` | 8 项通过（含新增合集持久化与 v30 迁移回归） |
| `npm run build` | 通过；保留既有单包 >500 kB 分块提示 |

## 未解决与风险

- 快手官方「加入合集」控件的 DOM 结构本机无页面快照可核对，`kuaishou_editor.js` 按 ant-design(v5) `.ant-select` 结构实现，并采用严格定位+失败即提示人工核对的策略。**必须用真实快手账号在辅助上传时验收**：确认能按名选中、回读一致；若官方改版或选择器不符，会停留在人工核对，不会误操作。
- 本轮未打包安装版、未替换 `D:\书引 AI` 正式程序、未操作真实快手账号或最终发布。
- 未改动自动制作设置（`AutomationSetup.vue`）的定时控件，它仍使用共享 `DateTimePicker`；若需与发布页统一为原生控件可另行处理。

## 合集下拉修复（2026-12-24）

- 核对快手当前官方前端实现：`加入合集` 使用 ant-design `Select` + `rc-virtual-list`，下拉高度 256、每项约 24 像素，只挂载当前视口附近的选项。原脚本只检查下拉刚打开时的首屏 DOM，目标合集排在第 10 项之后就会报「未找到或不可选」。
- `kuaishou_editor.js` 现在先等待合集选项加载，再按列表可视高度逐页滚动 `.rc-virtual-list-holder`，每页按精确合集名匹配并检查禁用状态；滚动到末尾仍未找到时才提示核对名称，已选合集仍直接回读确认。
- 新增 `tests/kuaishou-editor.test.ts` 虚拟列表回归：首屏不含目标合集，脚本滚动后选中并回读成功。

## 验收标准对应

| 标准 | 对应证据 |
| --- | --- |
| 时间控件改用现成组件、打开默认当前时间 | 发布页改用原生 `datetime-local`；切定时默认填当前北京时间；typecheck/lint/vitest 通过 |
| 快手支持选择合集 | 发布设置合集输入、任务保存、快照与 v32 迁移；Rust 持久化回归通过 |
| 合集随任务/备份保留 | `kuaishou_collection_persists_across_snapshot_and_reopen` 通过 |
| 失败不误操作 | 脚本严格定位、失败提示人工核对 |
