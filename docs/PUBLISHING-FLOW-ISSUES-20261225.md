# 发布视频流程问题排查记录（2026-12-25）

> 本文档记录对书引 AI 发布视频完整链路（发布准备页、发布任务队列、自动制作衔接、SQLite 持久化与完整备份、抖音 / 快手 WebView 宿主及注入脚本）的静态代码审查结果，供后续分批修复与回归验收使用。

## 审查范围

- 前端：`src/modules/publishing/PublishingPage.vue`、`src/modules/publishing/DouyinVerification.vue`、`src/modules/publishing/PublishQueuePage.vue`、`src/components/AutomationSetup.vue`、`src/components/AutomationTasks.vue`、`src/components/ui/input/Input.vue`、`src/services/publishing.ts`、`src/services/douyin.ts`、`src/types/publishing.ts`
- 后端：`src-tauri/src/publish_commands.rs`、`src-tauri/src/database/publishing.rs`、`src-tauri/src/database/automation.rs`、`src-tauri/src/database/full_backup.rs`、`src-tauri/src/automation.rs`、`src-tauri/src/douyin.rs`、`src-tauri/src/douyin_flow.rs`、`src-tauri/src/kuaishou.rs`、`src-tauri/src/webview_host.rs`
- 注入脚本：`src-tauri/src/douyin_page.js`、`src-tauri/src/douyin_editor.js`、`src-tauri/src/kuaishou_editor.js`

现有安全边界（不读 Cookie、人工最终提交、上传前占位防重传、SQLite 事务）整体保持完好；以下列出已核实的状态死锁、竞态中断、前后端校验不一致与 DOM 脆弱点。

## 问题概览

| 编号 | 模块 | 级别 | 状态 | 问题简述 | 涉及文件与行号 |
| --- | --- | --- | --- | --- | --- |
| P-01 | 自动制作 / 抖音 | 高危 | **已修复（2026-12-25）** | `publish_started = 1` 标记过早，选片前失败即永久锁死 | `src-tauri/src/automation.rs#L652-L655`, `#L719-L728` |
| P-02 | 自动制作 / 抖音 | 高危 | **已修复（2026-12-25）** | 发布阶段暂停后，`resume` 漏处理 `stopped` 会话导致无法恢复 | `src-tauri/src/automation.rs#L219-L231`, `#L656-L675` |
| P-03 | 自动制作 / 抖音 | 高危 | **已修复（2026-12-25）** | 发布页人工处理后进入 `review`，`automation_runs.status` 未同步为 `awaiting_publish` | `src-tauri/src/douyin_flow.rs#L1339`, `src/modules/publishing/DouyinVerification.vue#L70-L76` |
| P-04 | 自动队列 / 定时 | 高危 | **已修复（2026-12-25）** | 前序自动任务被删除时定时顺延直接报错，被取消时仍按已取消任务顺延 | `src-tauri/src/database/automation.rs#L553-L593` |
| P-05 | 快手 | 高危 | **已修复（2026-12-25）** | 上传转码后二次校验快照，定时过期会跳过全部填写 | `src-tauri/src/kuaishou.rs#L176-L194` |
| P-06 | 抖音 | 高危 | **已修复（2026-12-25）** | 最终核对前校验快照，手动任务定时过期直接 `failed` | `src-tauri/src/douyin_flow.rs#L1298` |
| P-07 | 自动制作 / 定时 | 高危 | **已修复（2026-12-25）** | 自动续期硬编码改回 `01:11`，丢失用户时分并生成重复任务包与误播语音 | `src-tauri/src/database/publishing.rs#L760-L774` |
| P-08 | 快手 | 高危 | **已修复（2026-12-25）** | 缺少并发锁保护，且记录发布后不关闭快手窗口无法继续发下一篇 | `src-tauri/src/publish_commands.rs#L35-L70`, `src-tauri/src/kuaishou.rs#L168-L176` |
| P-09 | 快手 | 高危 | **已修复（2026-12-25）** | 合集匹配使用 `find` 未校验唯一性，重名时可能误选 | `src-tauri/src/kuaishou_editor.js#L80-L101` |
| P-10 | 快手 / 发布页 | 高危 | **已修复（2026-12-25）** | 合集候选未及时加载、输入时实时 `trim` 吞空格跳光标、后端漏校验与任务包漏写 | `src/modules/publishing/PublishingPage.vue#L108-L113`, `#L312`, `#L991`; `src-tauri/src/database/publishing.rs#L399-L404`, `#L803-L851` |
| P-11 | 快手 | 高危 | **已修复（2026-12-25）** | 定时日历最多翻 1 个月、未做设备时区转换、时间列未判空 | `src-tauri/src/kuaishou.rs#L198-L201`, `src-tauri/src/kuaishou_editor.js#L133-L143` |
| P-12 | 备份 / 任务包 | 高危 | **已修复（2026-12-25）** | 任务包目录丢失后未清空 `task_directory`，导致完整备份整体失败；漏打包 `publish-settings.txt` | `src-tauri/src/database/publishing.rs#L565`, `src-tauri/src/database/full_backup.rs#L16-L25`, `#L138-L152`, `#L326-L348` |
| P-13 | 抖音 | 中危 | **已修复（2026-12-26）** | 头像指纹正则过窄，易误判换号或 `identityKey="0"` 卡死超时 | `src-tauri/src/douyin_page.js#L14-L20`, `src-tauri/src/douyin.rs#L140-L155` |
| P-14 | 抖音 | 中危 | **已修复（2026-12-26）** | 导航白名单仅允许 `creator.douyin.com`，扫码 / 风控跳转会被拦截 | `src-tauri/src/douyin.rs#L48-L54` |
| P-15 | 抖音 | 中危 | **已修复（2026-12-26）** | 全页文本扫描易将正文或公告中的百分比误判为「上传中」 | `src-tauri/src/douyin_page.js#L10`, `#L25` |
| P-16 | 抖音 | 中危 | **已修复（2026-12-26）** | `drive()` 跳转上传页存在无上限递归 | `src-tauri/src/douyin_flow.rs#L791-L817` |
| P-17 | 抖音 | 中危 | **已修复（2026-12-26）** | 等待视频预览期间遇官方弹窗直接 `failed`，未转人工等待 | `src-tauri/src/douyin_flow.rs#L945`, `src-tauri/src/douyin_editor.js#L25-L27` |
| P-18 | 双平台 / 校验 | 中危 | **已修复（2026-12-25）** | 标签格式未在保存与生成任务包时前置校验，视频传完后才报错 | `src-tauri/src/database/publishing.rs#L827`, `src-tauri/src/douyin_editor.js#L52-L56` |
| P-19 | 双平台 / 文案 | 中危 | **已修复（2026-12-26）** | 正文空行归一化差异，且快手 `execCommand` 易误报与仅粘贴纯文本话题 | `src-tauri/src/douyin_editor.js#L9`, `#L192-L210`; `src-tauri/src/kuaishou_editor.js#L118` |
| P-20 | 抖音 / 封面合集话题 | 中危 | **已修复（2026-12-26）** | 封面强匹配原图尺寸、合集无虚拟列表滚动、`prepareTopic` 未触发 Slate 输入事件 | `src-tauri/src/douyin_editor.js#L56-L75`, `#L155-L185`, `#L226-L233` |
| P-21 | 发布页 | 中危 | **已修复（2026-12-25）** | 编辑正文或标签未清空 `titleConfirmed` | `src/modules/publishing/PublishingPage.vue#L590-L614` |
| P-22 | 发布页 | 低危 | **已修复（2026-12-26）** | 切换「定时发布」将秒数截断为 `:00`，会立即触发红字校验错误 | `src/modules/publishing/PublishingPage.vue#L62-L65` |
| P-23 | 自动制作 | 低危 | **已修复（2026-12-26）** | 发布准备完成提示语写死「禁止保存和定时设置已填写」 | `src-tauri/src/automation.rs#L731` |
| P-24 | 跨平台 UI | 低危 | **已修复（2026-12-26）** | 非 Windows 平台辅助发布按钮仍可点击，点击后才报错 | `src/modules/publishing/PublishingPage.vue`, `src/modules/publishing/DouyinVerification.vue` |

---

## 一、高危问题（会直接导致流程卡死、中断或逻辑错误）

### 1. 自动制作在 `publishing` 阶段存在多处状态死锁与不同步

#### P-01：`publish_started = 1` 标记过早，失败即永久锁死
- **位置**：`src-tauri/src/automation.rs#L719-L728`、`#L652-L655`
- **触发路径**：自动流程进入 `publishing` 阶段后，代码先调用 `database.mark_automation_upload(run)` 将 `publish_started` 置为 `1`，再调用 `douyin::flow::start_douyin_task`。如果在真正选片上传之前就发生失败（例如抖音窗口正绑定另一任务、任务包因封面缺失准备失败、或打开 WebView 窗口失败），内存中并不存在当前任务的 `session`。
- **实际影响**：用户修复前置问题后再次点击「继续流程」，会直接命中 `if run.publish_started` 分支，报错「上次上传已经开始，但网页会话已丢失……不会自动再次上传」，自动流程永久无法继续。
- **修复方向**：仅在真正即将向官方页发送视频文件前（或收到 `sent_video` 前置保留事件时）写入 `publish_started = 1`；前置准备、任务包校验和打开窗口失败不得提前置位。

#### P-02：发布阶段点击「暂停」后，无法用「继续流程」恢复
- **位置**：`src-tauri/src/automation.rs#L219-L231`、`#L656-L675`
- **触发路径**：在 `publishing` 阶段点击暂停，会调用 `stop_douyin_task` 将抖音会话状态置为 `stopped`。之后点击「继续流程」，恢复分支仅判断 `session.status == "failed" || session.waiting_for.as_deref() == Some("account")`，漏掉了 `stopped`。
- **实际影响**：直接落入 `return Err(format!("请在发布详情继续处理原会话：{}", session.message))`，无法从自动任务条恢复。
- **修复方向**：将 `stopped` 纳入允许重连/续核的会话状态（仍须保留 `sent_video` 等防重传证据，不能重发已开始上传的视频）。

#### P-03：人工在发布页处理完等待项进入 `review` 后，全局自动条状态不更新
- **位置**：`src-tauri/src/douyin_flow.rs#L1339`、`src/modules/publishing/DouyinVerification.vue#L70-L76`
- **触发路径**：自动流程因文案、合集或封面等待而进入 `waiting_user`；用户跳转发布准备页完成确认后，抖音会话进入 `review` 并调用 `hand_off_automatic_publish`，只更新了 `publish_handed_off = 1`。
- **实际影响**：`automation_runs.status` 未同步为 `awaiting_publish`，全局自动制作任务条仍持续显示「需要处理」。
- **修复方向**：在 `hand_off_automatic_publish` 事务内同步将对应非取消/非完成的 `automation_runs` 记录状态推进为 `awaiting_publish` 并清空 `error`。

#### P-04：自动队列前序任务被删除或取消时，定时顺延会崩或跳日
- **位置**：`src-tauri/src/database/automation.rs#L553-L593`
- **触发路径**：`automation_schedule` 通过 `schedule_from_run_id` 调用 `load(connection, id)` 读取前序 run。
- **实际影响**：
  1. 若前序所属书籍被删除（级联删除前序 run），`load` 直接返回「自动制作任务不存在」，导致后续排队任务在 `publishing` 阶段失败。
  2. 若前序任务已取消，仍会按已取消任务的定时时间顺延一天，而不是跳过已取消节点或回退到合理基准。
- **修复方向**：前序不存在或已取消时，明确定义回退规则（例如回退到本条快照的 `publish_mode` / `scheduled_at` 或上一个有效未取消任务），不要让 `load` 硬失败中断后续任务。

---

### 2. 上传耗时跨过「定时门槛」会直接打断流程，且自动续期丢失用户时分

#### P-05：快手上传转码完成后二次校验快照，定时过期会跳过全部填写
- **位置**：`src-tauri/src/kuaishou.rs#L147`、`#L176-L194`
- **触发路径**：上传成片后最多等待 1800 秒（30 分钟）转码预览；预览就绪后再次调用 `database.publish_snapshot(&id)?`（内部执行 `validate_schedule(..., require_future=true)`）。
- **实际影响**：若用户设置的定时时间较近，上传与转码期间跨过该时间点，会直接报错中断——**成片已上传到快手，但描述、话题、可见范围、合集和封面完全未填写**。
- **修复方向**：上传完成后的快照复核只比较材料与未改动的输入摘要（或对定时过期仅记录警告并继续填写其余字段，留待用户在快手页面调整时间）。

#### P-06：抖音最终核对前校验快照，手动任务定时过期直接 `failed`
- **位置**：`src-tauri/src/douyin_flow.rs#L1298`
- **触发路径**：最终核对阶段调用 `verify_snapshot(&database.publish_snapshot(&session.task_id)?, snapshot)?`。
- **实际影响**：如果上传、处理或人工确认耗时导致手动任务的定时时间跌破「距当前至少 2 小时」，此处抛 `Err` 会使整个会话变为 `failed`，而非进入 `waiting("settings")` 引导用户微调时间。
- **修复方向**：将定时过期与素材变更区分处理；仅定时不满足提前量时转为 `waiting("settings")` 提示人工核对，保留已上传和已填写的全部成果。

#### P-07：自动任务续期硬编码改回 `01:11`，丢弃用户原设定的时分
- **位置**：`src-tauri/src/database/publishing.rs#L760-L774`
- **触发路径**：`renew_automatic_schedule` 调用了固定 `01:11` 的 `super::automation::next_schedule(connection, "now")`，未复用保留时分的 `ensure_schedule_lead_time`。同时调用方会重新执行 `prepare_publish_task`。
- **实际影响**：用户原本设定的发布时分被覆盖为 `01:11`；重新准备任务包会在磁盘多生成一份重复任务包目录，并触发一次非预期的「任务包完成」语音提醒。
- **修复方向**：续期复用 `ensure_schedule_lead_time` 保留原有时分，仅按日顺延直至满足提前 2 小时；若仅定时字段变化且无外部调用方依赖，避免无必要地反复创建重复目录和重复提醒。

---

### 3. 快手辅助发布缺少后端状态锁、窗口复位与多处脚本逻辑缺陷

#### P-08：缺少并发保护，且记录发布后不关窗口就无法发下一篇
- **位置**：`src-tauri/src/publish_commands.rs#L35-L70`、`src-tauri/src/kuaishou.rs#L168-L176`
- **触发路径**：
  1. `save_publish_task`、`prepare_publish_task`、`record_publish_success` 只检查和释放了 `DouyinPublisher`，完全没有检查 `kuaishou::Publisher`。
  2. 记录快手发布成功后未复位 `kuaishou::Publisher` 的 `sent` 标记。
- **实际影响**：快手上传期间仍可并发修改或重准备同一本地任务；记录完一篇快手后，如果不手动关闭快手窗口，发下一篇会被 `sent == true` 拦截。
- **修复方向**：抽离或同步校验快手 `operation` 锁与空闲状态；在 `record_publish_success`（或确认窗口已回到空白上传页）后按任务 ID 安全释放状态。

#### P-09：快手合集未校验「唯一匹配」
- **位置**：`src-tauri/src/kuaishou_editor.js#L80-L101`
- **触发路径**：`findCollectionOption` 使用 `options.find(el => collectionTitle(el) === name)` 命中第一个同名选项即返回，即使存在重名合集也不会中断。
- **实际影响**：与文档和页面提示「无法唯一匹配时提示人工核对」不符，存在同名合集时可能选错。
- **修复方向**：遍历虚拟列表收集所有匹配项（或至少累计命中次数），命中数 `> 1` 时明确报错并交由人工核对。

#### P-10：快手合集候选列表在填表时永远为空、编辑时吞空格、后端漏校验
- **位置**：`src/modules/publishing/PublishingPage.vue#L108-L113`、`#L312`、`#L991`；`src-tauri/src/database/publishing.rs#L399-L404`、`#L803-L851`
- **问题明细**：
  1. `loadCollectionOptions()` 仅在点击「确认材料并打开快手发布」（`startKuaishou`）时调用，用户在表单填写合集时 `<datalist>` 为空。
  2. `kuaishouCollection` 的 `computed.set` 每次输入立即 `.trim()`，配合 `Input.vue` 的 `useVModel`，输入或退格带空格的合集名时容易吞空格、跳光标。
  3. 后端 `save_bound_publish_task` 未对 `kuaishou_collection` 执行 `trim`、200 字长度限制及抖音平台禁填校验。
  4. 快手任务包的 `publish-settings.txt` 未输出合集名称。
- **修复方向**：进入发布页或切换至快手平台时加载候选；输入过程保留原始文本，仅在失焦 / 保存时规范化；补齐后端校验与 `publish-settings.txt` 输出。

#### P-11：快手定时日历最多只能翻 1 个月，且未做设备时区转换
- **位置**：`src-tauri/src/kuaishou.rs#L198-L201`、`src-tauri/src/kuaishou_editor.js#L133-L143`
- **问题明细**：
  1. 日历只执行一次 `if (!dateCell()) one(popup, '.ant-picker-header-next-btn')?.click()`，跨两个月以上即失败。
  2. 后端直接截取北京时间字符串 `s[..16].replace('T', " ")` 传入脚本，未像抖音端一样用设备本地时区转换，非 UTC+8 系统会填错小时。
  3. `.ant-picker-time-panel-column[index]` 未判空，控件结构变化会抛出未包装的 `TypeError`。
- **修复方向**：循环翻月（设置合理上限，如 12 次）直至定位目标月份；按设备时区转换或明确校验/提示；对 `column` 做空值检查并返回清晰中文错误。

---

### 4. 任务包目录丢失后会导致「完整备份」整体失败

#### P-12：未清空丢失的 `task_directory`，且 `PACKAGE_FILES` 遗漏 `publish-settings.txt`
- **位置**：`src-tauri/src/database/publishing.rs#L565`、`src-tauri/src/database/full_backup.rs#L16-L25`、`#L138-L152`、`#L326-L348`
- **触发路径**：外部删除或修改任务包文件后，`checked()` 会把任务状态退回 `draft`，但保留 `task_directory` 不变。随后 `create_full_backup` 遍历所有 `task_directory IS NOT NULL` 的记录，强制读取 `PACKAGE_FILES`。
- **实际影响**：只要有一个历史或草稿任务包目录缺失，整个完整备份都会失败；另外 `PACKAGE_FILES` 未包含 `publish-settings.txt`（目前仅靠恢复时 `rebase_package` 重建）。
- **修复方向**：区分「已发布归档」与「可重建草稿」任务包，备份时跳过已失效目录或提供明确降级提示，并决定是否把 `publish-settings.txt` 纳入 `PACKAGE_FILES`（注意按平台与设置按需检查，兼容旧包）。

---

## 二、中危问题（边界输入、平台 DOM 变化或校验缺口容易触发失败）

### 5. 抖音账号识别与页面状态检测存在误判和死循环风险

#### P-13：头像指纹脆弱，易误判换号或超时卡死
- **位置**：`src-tauri/src/douyin_page.js#L14-L20`、`src-tauri/src/douyin.rs#L140-L155`
- **问题**：仅从 `#header-avatar [class^="avatar-"]` 的 CSS `backgroundImage` 提取，正则只剥离 `p\d+.douyinpic.com/aweme/...`。若遇到 `p3-pc.douyinpic.com` / `p6-sign.douyinpic.com` 等常见域名，CDN 节点变动会被误判为换号；若改用 `<img>` 或背景图为空，`identityKey` 为 `"0"`，`account_loading()` 恒为 `true` 直至 30 秒超时。
- **修复方向**：兼容 `<img>` 与多形态 CDN 域名，必要时提示用户人工核对账号而非静默超时。

#### P-14：导航白名单过窄
- **位置**：`src-tauri/src/douyin.rs#L48-L54`
- **问题**：仅允许 `creator.douyin.com`。若扫码登录或安全风控跳转至 `sso.douyin.com` / `login.douyin.com` 等官方域名会被 `on_navigation` 拦截（快手端已放行 `id.kuaishou.com` 和 `passport.kuaishou.com`）。
- **修复方向**：核实官方登录实际经过的域名后按最小范围补充白名单，并保持脚本注入仅限于 `creator.douyin.com` 发布路径。

#### P-15：全页文本扫描易误判「上传中」
- **位置**：`src-tauri/src/douyin_page.js#L10`、`#L25`
- **问题**：`uploading` 遍历 `body *` 所有可见节点文本，只要页面任意位置（包括标题、描述或公告）出现独立百分比（如 `100%`），就会一直判定仍在上传直至 30 分钟超时。
- **修复方向**：将上传进度识别限定在视频上传 / 预览容器内，排除编辑输入区域与正文预览区。

#### P-16：`drive()` 跳转上传页存在无上限递归
- **位置**：`src-tauri/src/douyin_flow.rs#L791-L817`
- **问题**：若账号异常导致访问 `/creator-micro/content/upload` 被重定向回 `/home`，`Box::pin(drive(...))` 会无限递归。
- **修复方向**：改为带最大跳转次数（如 1–2 次）的循环，超限后转入 `waiting("page")` 交由人工处理。

#### P-17：等待视频预览时遇官方弹窗直接 `failed`
- **位置**：`src-tauri/src/douyin_flow.rs#L945`、`src-tauri/src/douyin_editor.js#L25-L27`
- **问题**：轮询期间调用 `previewVideo` 若恰好弹出公告 / 须知弹窗，脚本直接抛出错误并终止会话，而不是转为 `waiting("page")` 提示用户关闭弹窗。
- **修复方向**：在 `previewVideo` 或调用方将 `[role="dialog"]` 弹窗识别为可恢复等待状态，保留上传进度。

---

### 6. 文案、话题、封面、合集的前后端校验与写入不一致

#### P-18：标签格式未前置校验，视频传完才报错
- **位置**：`src-tauri/src/database/publishing.rs#L827`、`src-tauri/src/douyin_editor.js#L52-L56`
- **问题**：保存任务与生成任务包仅校验 `tags` 长度 `<= 500` 字；但抖音 `prepareTopic` 严格要求每个标签匹配 `/^#[\p{L}\p{N}_]+$/u`。若包含书名号（`#《三体》`）、连字符（`#AI-读书`）、全角 `＃` 或漏写 `#`，都会在视频上传完毕后才失败。
- **修复方向**：在前后端保存 / 准备发布时增加清晰的标签格式校验或提醒（区分抖音严格规则与快手规则）。

#### P-19：正文换行处理在双平台均存在隐患
- **位置**：`src-tauri/src/douyin_editor.js#L9`、`#L192-L210`；`src-tauri/src/kuaishou_editor.js#L118`
- **问题**：
  1. 抖音 `clean()` 使用 `replace(/\n+/g, '\n')`，写入前会把所有段落空行 `\n\n` 压没。
  2. 快手使用已废弃的 `document.execCommand('insertText')` 且 `clean()` 不合并空行，富文本编辑器对连续换行的归一化差异容易误触发「快手作品描述未完整写入」。
  3. 快手话题仅以纯文本追加，不会自动触发官方话题关联下拉。
- **修复方向**：统一两端对空行的预期与回读比较规则；快手明确提示话题需在官方页核对关联。

#### P-20：抖音封面强匹配尺寸、合集无滚动、话题选区触发不可靠
- **位置**：`src-tauri/src/douyin_editor.js#L56-L75`、`#L155-L185`、`#L226-L233`
- **问题**：
  1. `coverReady` 强校验 `img.naturalWidth === 1440 && img.naturalHeight === 1080`（或竖版 `1080×1440`），若官方改用压缩缩略图预览会必超时。
  2. 抖音合集下拉未像快手一样做虚拟列表滚动，合集较多时首屏外项无法识别。
  3. `prepareTopic` 仅设置 DOM Selection 光标而未派发输入/按键事件，Slate 编辑器可能不弹出话题建议下拉。
- **修复方向**：封面就绪改为校验宽高比与有效加载状态（保留明确失败提示）；为抖音合集补齐虚拟列表滚动扫描；核实真实抖音 Slate 编辑器触发话题弹窗所需的最小事件序列。

#### P-21：修改正文或标签未失效人工确认标记
- **位置**：`src/modules/publishing/PublishingPage.vue#L590-L614`
- **问题**：编辑标题时通过 `@input="draft.titleConfirmed = false"` 清空确认标记，但编辑「发布内容 / 作品描述」（`#publish-description`）与「发布标签」（`#publish-tags`）不会清空 `titleConfirmed`；尤其快手模式下该自检项含义即为「已核对作品描述」。
- **修复方向**：修改标题、描述、标签时统一重置 `titleConfirmed = false`。

---

## 三、低危 / 体验细节

#### P-22：切到「定时发布」立即报红
- **位置**：`src/modules/publishing/PublishingPage.vue#L62-L65`
- **现象**：`nowScheduled()` 将当前时间秒数截断为 `:00`，切换后无论抖音（需 ≥ 2 小时）还是快手（需严格晚于当前时间）都会瞬间显示红色校验错误。
- **修复方向**：切换定时发布时，抖音默认当前时间 + 2 小时以上（或沿用自动流程默认规则），快手默认当前时间 + 1 分钟（或至少晚于当前时间）。

#### P-23：自动制作完成提示写死
- **位置**：`src-tauri/src/automation.rs#L731`
- **现象**：即使用户选择了「允许保存视频」和「立即发布」，进入 `awaiting_publish` 时提示语仍写死「视频、文案、双封面、禁止保存和定时设置已填写」。
- **修复方向**：按 `run.input.selection.allow_download` 与实际 `scheduled_at` 动态拼接提示文案。

#### P-24：非 Windows 平台辅助发布 UI 提前引导不足
- **位置**：`src/modules/publishing/PublishingPage.vue`、`src/modules/publishing/DouyinVerification.vue`
- **现象**：抖音和快手辅助发布后端均限制 `cfg!(windows)`，前端仅用 `isDesktop()` 判断，macOS / Linux 上主按钮仍可点击，点击后才报错。
- **修复方向**：前端区分桌面端与 Windows 辅助上传能力，非 Windows 平台提前提示并使用任务包 / 官方入口路径。

---

## 四、建议修复优先级与进展

1. **P0（已修复，2026-12-25）**：P-01、P-02、P-03、P-04、P-07、P-08、P-12。
   - **修复摘要**：下沉 `publish_started=1` 至实际发片/采纳已有视频前；允许恢复仍绑定窗口的 `stopped` 抖音会话（窗口关闭后仍禁止自动重传）；`hand_off_automatic_publish` 在 `stage='publishing'` 且 `waiting_user`/`paused` 时同步为 `awaiting_publish`；`automation_schedule` 跳过已取消未发布前序并在前序被删时回退本条配置；`renew_automatic_schedule` 复用 `ensure_schedule_lead_time` 保留用户时分（SQL 改为直接定位当日基准，避免长递归）；快手增加 `ensure_idle`、窗口关闭清理与按任务 ID 释放 `sent_task`；完整备份在备份副本内清理缺失任务包目录引用并兼容打包/恢复 `publish-settings.txt`。
   - **验证**：`cargo fmt --manifest-path src-tauri/Cargo.toml --check` 通过；`cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings` 零警告通过；`cargo test --manifest-path src-tauri/Cargo.toml --locked --lib -- --quiet` 为 `400 passed; 0 failed; 3 ignored`。未进行打包安装或真实账号端到端复验。
2. **P1（已修复，2026-12-25）**：P-05、P-06、P-09、P-10、P-11、P-18、P-21。
   - **修复摘要**：新增 `publish_snapshot_unchecked_schedule` 与 `validate_task_schedule` 区分材料变更与定时过期；快手上传后遇定时过期保留「定时发布」选项并继续完成描述、可见范围、合集与封面填写后再提示重设时间；抖音最终核对遇手动任务定时过期转为 `waiting("settings")`；快手合集改为全表扫描并按去重键检查唯一性，重名报错交人工核对，并在 `PublishingPage` 进入快手模式即加载候选、失焦/保存时才 `trim`、补齐后端校验与 `publish-settings.txt`「加入合集」输出；快手定时改为传 ISO-8601 字符串由脚本按设备本地时区格式化、日历最多翻 12 个月并对时间列判空；前后端补齐 `#标签` 格式前置校验与自检降级；编辑正文与标签时统一重置 `titleConfirmed = false`。
   - **验证**：`node --check src-tauri/src/kuaishou_editor.js`、`npm run lint`（`--max-warnings 0`）、`npm run build`（含 `vue-tsc --noEmit`）通过；`npx vitest run tests/publishing.test.ts tests/kuaishou-editor.test.ts tests/douyin-editor.test.ts tests/publish-queue.test.ts --maxWorkers=2` 为 `4 passed (4), 96 passed (96)`；`cargo fmt --manifest-path src-tauri/Cargo.toml --check`、`cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings` 零警告通过；`cargo test --manifest-path src-tauri/Cargo.toml --locked --lib -- --quiet` 为 `402 passed; 0 failed; 3 ignored`。未进行打包安装或真实账号端到端复验。
3. **P2（已修复，2026-12-26）**：P-13～P-17、P-19、P-20、P-22～P-24。
   - **修复摘要**：
     - `P-13` & `P-15`：`douyin_page.js` 兼容 `<img>` 头像与带连字符的 `douyinpic.com` 子域并剔除 `/aweme/\d+x\d+/` 与 `/img/` 前缀；将上传/处理/完成检测收敛至排除编辑区、对话框、下拉列表与导航栏的节点，且独立百分比仅在上传/进度/视频容器或含上传/处理/转码提示的父节点内有效；`douyin.rs` 在已登录但头像指纹长期为 `0` 超时时返回明确诊断提示。
     - `P-14`：`douyin.rs` 拆分 `allowed_url`（放行 `creator.douyin.com`、`sso.douyin.com`、`login.douyin.com`、`open.douyin.com`、`verify.snssdk.com`）、`is_creator_url` 与 `is_auth_url`；仅在 `creator.douyin.com` 注入脚本，停留在认证/风控域名时返回 `login` 状态页。
     - `P-16` & `P-17`：`douyin_flow.rs` 移除 `drive()` 的无上限递归，改为最多 2 次上传页跳转的有界循环（`upload_navigation_action`），超限转 `waiting("page")`；等待视频预览和最终核对遇到官方弹窗（`page.blocked` 或 `is_dialog_blocked_error`）改为转入 `waiting("page")` 保留已上传进度。
     - `P-19`：抖音 `clean()` 与 `normalize_editor_text()` 同步将 `\u00a0` 归一化为空格；快手 `kuaishou_editor.js` 增加 `normalizeDescription` 兼容空行折叠、`\u200b` 与行尾空白，`execCommand('insertText')` 返回失败或未写入时回退 `textContent + input` 事件（截断/不一致仍严格报错）；前端快手说明与完成提示补充「纯文本 `#话题`，需官方话题关联请在快手编辑器中选择」。
     - `P-20`：抖音 `coverReady` 改为校验宽高比误差 `<= 0.05` 且边长 `>= 100`；抖音合集接入 `optionKeys`、`scrollTop`、`maxScroll` 与同步 `scrollCollections` 动作，Rust 侧 `load_collection_options` 分页扫描去重并在选中前滚回目标页；`prepareTopic` 在设置选区后派发 `selectionchange`、`mouseup` 与不改文本的 `keyup(Shift)` 事件。
     - `P-22`、`P-23`、`P-24`：切换「定时发布」时抖音默认当前时间 +2 小时 5 分钟、快手默认 +5 分钟；自动制作进入 `awaiting_publish` 的完成提示按实际 `allow_download` 与 `scheduled` 动态生成；新增 `src/lib/platform.ts`（`isAssistedPublishSupported`），非 Windows 桌面端提前禁用辅助发布按钮并引导导出任务包与打开官方入口，同时阻断 `assist=1` 自动启动。
   - **验证**：`node --check src-tauri/src/{douyin_page,douyin_editor,kuaishou_editor}.js`、`npm run lint`（`--max-warnings 0`）、`npm run build`（含 `vue-tsc --noEmit`）通过；`npx vitest run tests/publishing.test.ts tests/douyin.test.ts tests/douyin-editor.test.ts tests/kuaishou-editor.test.ts tests/publish-queue.test.ts --maxWorkers=2` 为 `5 passed (5), 122 passed (122)`；`cargo fmt --manifest-path src-tauri/Cargo.toml --check`、`cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings` 零警告通过；`cargo test --manifest-path src-tauri/Cargo.toml --locked` 为 lib `405 passed; 0 failed; 3 ignored`、`music_permissions` `2 passed; 0 failed`；`git diff --check` 通过。尚未构建桌面安装包或在真实抖音/快手账号下进行端到端验收。

### Windows 隔离实例原生复验（2026-12-25）

- **隔离配置与产物**：使用独立标识 `com.shuyin.p0p1-verify-20261225` 与忽略目录 `output/publishing-p0p1-verify-20261225/`（未接触正式 `com.shuyin.desktop` 数据库、`D:\书引 AI` 或真实账号），通过本地阻塞代理拦截官方域名返回模拟 DOM。
- **构建命令**：`. ./.tools/env.ps1; npx tauri build --debug --no-bundle --config output/publishing-p0p1-verify-20261225/tauri-isolated.json` → 退出码 0，生成 `src-tauri/target/debug/shuyin-ai.exe`。
- **执行命令**：`D:\MyWork\software\shuyin-video-node\v24.22.2\node.exe output/publishing-p0p1-verify-20261225/verify-native.cjs` → 退出码 0，结果保存于 `output/publishing-p0p1-verify-20261225/native-result.json` 与截图 `publishing-ui.png`。
- **已通过原生复验项**：
  1. `P-18`：主窗口 UI 与真实 IPC 拒绝 `#《三体》`、`#AI-读书`，接受 `#读书 #AI_阅读`。
  2. `P-21`：主窗口编辑正文后自检立即回到「待核对」，保存后 SQLite `titleConfirmed` 变为 `false`。
  3. `P-10`：进入快手任务未打开快手窗口即预加载 `#publish-collection-options`；输入 `'甲子读书 | 10分钟 '` 不吞尾部空格，失焦/保存后 `trim`；任务包 `publish-settings.txt` 含 `加入合集：甲子读书 | 10分钟`；IPC 拒绝抖音填快手合集及超 200 字合集。
  4. `P-09`：真实快手 WebView2 在跨页 `rc-virtual-list` 下识别同名合集并报错「快手存在多个同名合集，请手动选择。」。
  5. `P-08`：同窗口未关闭/未记录前拒绝二次发片；`plugin:window|destroy` 触发窗口销毁后复位；上传延迟期间并发调用 `save_publish_task` 被 `ensure_idle` 拦截；`record_publish_success` 后可在同一快手窗口续发下一篇。
  6. `P-11`：真实快手 WebView2 日历连翻 3 个月并按设备本地时区选中 `2027-04-15T18:30:00+08:00`，滚选首屏外唯一合集，最终发布按钮点击次数为 0。
  7. `P-05`：真实时钟越过整分钟定时点后，快手上传仍完成描述、可见范围与合集填写，保持「定时发布」未切回「立即发布」，并返回明确过期提示。
  8. `P-02`：真实抖音 WebView2 跑通至 `review`，`stop_douyin_task` 暂停为 `stopped` 后再次 `start_douyin_task` 无缝恢复至 `review`，`uploads === 1` 且最终发布点击为 0。
  9. `P-12`：删除某 `ready` 任务包目录后 `create_full_backup` 仍成功且 `manifest.json` 含 `publish-settings.txt`；`inspect_full_backup` / `restore_full_backup` 恢复后完整任务保持 `ready` 且 `publish-settings.txt` 保留合集信息，丢包任务降级 `draft` 且 `taskDirectory === null`。
- **仍待后续验收范围**：`P-01`、`P-03`、`P-04`、`P-06`、`P-07` 当前由 Rust 单元测试覆盖（其中 `P-06` 抖音 2 小时提前量无法在短期实时时钟下等待复现）；尚未构建正式安装包或在真实抖音/快手账号下进行端到端验收。

### P2 Windows 隔离实例原生复验（2026-12-26）

- **隔离配置与产物**：使用独立标识 `com.shuyin.p2-verify-20261226` 与忽略目录 `output/publishing-p2-verify-20261226/`（本地阻塞代理拦截外网，未接触正式 `com.shuyin.desktop` 数据库、`D:\书引 AI` 或真实账号）。
- **构建命令**：`. ./.tools/env.ps1; npx tauri build --debug --no-bundle --config output/publishing-p2-verify-20261226/tauri-isolated.json` → 退出码 0，生成 `src-tauri/target/debug/shuyin-ai.exe`。
- **执行命令**：`D:\MyWork\software\shuyin-video-node\v24.22.2\node.exe output/publishing-p2-verify-20261226/verify-p2-native.cjs` → 退出码 0，结果保存于 `output/publishing-p2-verify-20261226/native-result.json` 与截图 `p2-ui.png`。
- **复验过程中捕获并即时修复的 3 处真实缺陷**：
  1. `douyin_page.js`（`P-15`）：百分比兜底检查 `e.parentElement?.textContent` 时，直接挂在 `<body>` 下的公告 `100%` 会命中 `<body>` 内其他区域的「上传成功」而误判「视频上传中…」；已排除 `body`/`documentElement`、长度 `> 40` 或含「上传成功/上传完成」的容器，并收紧状态关键词。
  2. `douyin_editor.js`（`P-20b`）：`[role="listbox"], .semi-select-option-list` 在嵌套 DOM 下同时命中外层与内层导致 `popups.length === 2` 而将 `popup` 置空；已过滤被其他匹配节点包含的子节点，保留最外层弹层。
  3. `douyin_flow.rs`（`P-20b`）：虚拟列表停在末尾空窗口（`loaded == false`、`scroll_top > 0`）再次调用 `load_collection_options` 时跳过了回顶逻辑；已调整为只要 `scroll_top > 0 && max_scroll > 0` 即先回顶再检查 `loaded`。
- **已通过原生复验项（8 项全部通过）**：
  1. `P-22` + `P-19`（UI）：主窗口切换「定时发布」时抖音默认 `+125` 分钟、快手默认 `+5` 分钟，均无红字报错；快手说明提示「纯文本话题」。
  2. `P-19`（快手 WebView2）：`execCommand` 写入折叠空行与 `\u200b` 仍通过回读；`execCommand` 返回 `false` 时自动回退 `textContent + input` 事件，零最终发布点击。
  3. `P-14`：真实抖音 WebView2 放行 `sso.douyin.com/login` 且不报错、不注入创作者脚本。
  4. `P-13`：账号头像指纹在 `<img>`（`p3-pc.douyinpic.com/aweme/100x100`）与 CSS `background-image`（`p6-sign.douyinpic.com/img`）之间保持一致（`key: "1410736321"`）。
  5. `P-15` + `P-17`：公告节点 `100%` 不再卡住上传判定；官方弹窗进入 `waiting("page")` 且移除弹窗后无缝恢复、不重复上传（`uploads === 1`）。
  6. `P-20c`：`prepareTopic` 派发 `selectionchange`、`mouseup` 与 `keyup`，成功确认 `#读书` 与 `#AI_阅读`。
  7. `P-20a`：压缩预览图 `720×540`（4:3）与 `540×720`（3:4）均通过宽高比校验并完成双封面保存。
  8. `P-20b`：抖音虚拟列表合集分页扫描全部 7 项，滚回目标页选中 `P2远端合集`，流转至 `review`，零最终发布点击。
- **仍待后续验收范围**：`P-16`、`P-23`、`P-24` 当前由 Rust / Vitest 单元测试覆盖；尚未构建正式发布安装包或在真实抖音/快手账号下进行登录风控、真实 DOM 与人工半自动发布冒烟。

修复后建议按模块补齐对应的 Rust 单元测试、Vitest / Node 页面脚本回归，并在 Windows 隔离实例中分别验证抖音与快手的真实登录、上传、合集匹配、定时设置与人工交接链路。
