# 书引 AI 数据库设计文档

## SQLite 运行时性能调优与章节安全删除（2027-01-02，仍为 v35）

无表结构变化、无新增 SQL 迁移，数据库版本保持 v35。连接初始化启用 `PRAGMA journal_mode = WAL`、`PRAGMA synchronous = NORMAL`、`PRAGMA temp_store = MEMORY` 与 `PRAGMA cache_size = -16000`，降低自动暂存与任务状态写入时的磁盘刷新与锁竞争；单库与全量备份继续使用 `VACUUM INTO` 生成包含已提交 WAL 内容的一致快照。素材列表查询将 `std::fs::metadata` 移出数据库连接锁外执行；封面导出存在性校验改为 36 字节头尾校验，不修改表结构或历史文件。新增 `delete_chapter` 在单事务内核查 `writing_versions`、`ai_tasks`、`audio_jobs`、`video_jobs`、`automation_runs`、`cover_versions`、`publish_tasks`、`assets` 共 8 张引用表，存在任意关联记录时拒绝删除以保护已有成果，仅允许删除未关联章节并连同清理对应 `editor_drafts` 与刷新书籍 `updated_at`。详见[优化清单与验收](PERFORMANCE-UI-UX-REVIEW-20270102.md)。

## 抖音自动提交（2026-12-30，v35）

`0035_douyin_submission.sql` 新增 `automation_runs.douyin_submission`。旧行保留 NULL。运行实例、绑定任务、授权和材料校验通过后，条件更新一次写入 `unknown`、`publish_handed_off=1` 与 `awaiting_publish`。收到明确回执后改为 `accepted` 和 `completed`。结果不明时重启保留原标记，禁止重复提交。两类任务在发布列表中独立显示，均不自动写入 `publish_records`。人工登记后的 `published` 优先显示。

## 快手互动设置（2026-12-27，v34）

`0034_kuaishou_interaction_settings.sql` 为 `publish_tasks` 增加两列：`kuaishou_allow_duet INTEGER NOT NULL DEFAULT 1`、`kuaishou_show_nearby INTEGER NOT NULL DEFAULT 1`；「允许下载此作品」复用已有 `allow_download` 列（默认 1）。三项开关随快手任务保存、`publish_snapshot` 读取与完整备份保留；默认全开时 `publish-settings.txt` 不追加互动行以兼容既有默认任务包，任意关闭一项时写入「互动设置」摘要。抖音任务禁止将 `kuaishou_allow_duet` 或 `kuaishou_show_nearby` 设为 `false`。快手默认发布配置复用 `app_settings` 表键 `kuaishou_publish_preset` 存储（无需新迁移），随备份保留。数据库版本为 v34。

## 生产队列与最终发布解耦（2026-12-26，v33）

`0033_decouple_automation_publish.sql` 重建唯一索引 `automation_single_active`，仅约束 `status IN ('running','paused','waiting_user')`；`awaiting_publish` 不再占用单活动生产槽，可与后续 `running` / `paused` / `waiting_user` 制作任务共存。无表结构或列增删。

- `automation_runs.input_json.selection.publishDelivery`（`pool` / `upload`，缺省 `upload`）与 `automation_runs.input_json.account`（改为可空）沿用原冻结 JSON。
- `app_settings.automation_presets` 的 `PresetSettings` 增加可选 `publishDelivery`（缺省 `pool`）。
- `publish_tasks.douyin_collection` 在无账号但指定合集时写入 `accountName: ""`，避免反序列化失败；`list_publish_queue` 与 `load` 分别派生 `chapterTitle` 与 `contentCheckWarnings`，不另存冗余列。详见[自动制作队列](AUTOMATION-QUEUE.md)。

## 典藏蓝金封面（2026-12-19）

封面配置 JSON 增加可选 bookLabel、footer、layoutVersion，个人样式排除书名。自动设置增加 coverFooter，任务冻结 coverLayoutVersion，蓝金图片任务保存 layout。文案结果由已有 prompt_version 识别蓝金版本。复用现有表，数据库仍为 v32。详见[版式设计与实施验证](COVER-BLUE-GOLD-DESIGN.md)。

## 快手发布合集（2026-12-19）

`0032_kuaishou_collection.sql` 为 `publish_tasks` 增加可空 `kuaishou_collection TEXT`，保存当前快手任务选择加入的合集完整名称；NULL 或空串表示不加入合集。名称随任务保存、`publish_snapshot` 读取与完整备份保留，辅助上传时按名称在快手官方「加入合集」下拉中匹配选择。仅新增列，不重建或改写抖音合集字段 `douyin_collection`，历史任务为 NULL。数据库版本为 v32。发布页定时发布时间与实际发布时间改用浏览器原生 `datetime-local` 控件并默认填当前时间，不涉及数据结构变更。详见[快手合集与时间控件](KUAISHOU-COLLECTION-20261219.md)。

## 快手发布准备（2026-12-16）

0031_publish_platforms.sql 为 publish_tasks 增加 platform（douyin/kuaishou，默认 douyin）与 visibility（public/friends/private，默认 public）。历史快照缺省值沿用抖音和公开。快手任务可省略制作原声和封面，完整备份仅收录相应的封面文件。数据库版本为 v31。详见[快手接入与验证](KUAISHOU-PUBLISHING.md)。

## 自动制作音频与封面并行（2026-12-16）

无 SQL 迁移。图片任务继续使用 automation_runs 三个封面任务 ID 及绑定的 `ai_tasks`／`assets`；自动任务 JSON 新增带默认值的 `imageModelRetry`，独立记录图片模型的有限重试与模型切换上下文。快照返回的音频／图片进度由现有任务状态读取计算，不另存重复状态。候选素材与正式 `*_cover_id` 分开；内容校核后按序列化生图输入核对，旧任务取消并用当前绑定代次防迟到写入。详见[方案与验证](AUTOMATION-AUDIO-COVER-PARALLEL-PLAN.md)。

## 自动制作发布设置

保存权限、发布时间模式和首条定时时间随 `automation_runs.input_json.selection` 冻结；前序尚无发布任务时，后续队列以该快照中的定时时间顺延一天；发布任务创建后，以 `publish_tasks.scheduled_at` 当前值顺延一天，编辑后立即影响后续队列。顺延保留时分。`NULL` 仍代表立即发布。无表结构变更或迁移。

## 自动制作顺序队列（2026-12-09，v29）

`0029_automation_queue.sql` 重建 automation_runs 状态约束以加入 queued，按列保留原始字段、子任务、成果和发布标记。原单活动唯一索引不包含 queued，其余约束不变；用 rowid 插入顺序领取并在同一事务更新状态。重开仍暂停执行项，queued 保留。备份恢复与历史版本迁移全量回归通过，详见[自动制作队列](AUTOMATION-QUEUE.md)。

## 模型调用诊断服务名称（2026-12-08，v28）

迁移 `0028_model_call_provider_name.sql` 为 `model_calls` 添加可空 `provider_name TEXT`。新调用保存所选服务名称快照，不关联可修改或删除的配置；旧记录为 NULL。分页、清理和备份继续使用原表及现有机制，不保存服务密钥或请求正文。

## 创作提示词优化（2026-12-07）

无表结构变更或迁移。沿用创作版本、任务prompt_version、完整audioPrompt及封面配置JSON；新生成入口使用新版提示词。已有已保存版本、音轨与封面配置不批量重写；重新生成或主动应用样式后才采用新内容／样式。待执行任务沿用既有运行时提示词选择行为，已启动音频仍使用原冻结输入。

## 自动制作多套常用配置（2026-12-07）

复用 `app_settings.automation_presets` 保存 `{items, defaultId}` JSON，配置 ID 和名称唯一，默认引用必须存在。单 SQL 原子更新，验证失败不改写原值；不存密钥、账号授权、书籍或素材 ID，不变更历史任务快照。无 schema 变更或 SQL 迁移，详见[常用配置](AUTOMATION-PRESETS.md)。

## 模型可配置重试（2026-12-07，当前规则）

新增迁移 `0027_model_retry.sql`，`model_providers.retry_count` 为 0～10 的非空整数，默认 3，旧模型与历史冻结 JSON 缺字段均按 3 读取。凭据引用、历史内容与其他模型配置不变，沿用数据库备份恢复。见[模型重试](MODEL-RETRY.md)。

## 自动制作封面排版样式（2026-12-07）

无 SQL 迁移、新表或新增列。样式 ID 保存于 `automation_runs.input_json.selection.coverTemplateId`；缺省或 null 沿用 AI 推荐。任务恢复保留选择，已导出封面沿用原 config_json。 详见[实现与验证](AUTOMATION-COVER-STYLE.md)。

## 视频背景音乐（2026-12-07）

配乐本身保存于 `video_jobs.plan_json.backgroundMusic`、原编辑草稿 JSON 和 `automation_runs.input_json.selection.backgroundMusic`，包含素材 ID、SHA-256、音量；另由 v30 的 `background_music_assets` 记录显式从背景音乐入口选过的音频。迁移从视频计划、自动任务和视频草稿回填已有配乐引用，避免旁白音频进入曲目列表。新选曲和用途标记在同一事务提交；删除素材时标记级联删除。引用素材仍受取消关联和运行中重定位保护，备份沿用 SQLite 结构与已有素材体系。详细范围和实际命令见[背景音乐实现与验证](VIDEO-BACKGROUND-MUSIC.md)。

## 自动制作背景图文视频（2026-12-06，当前规则）

无 SQL 迁移、新表或新增列。新增 `automation_runs.input_json.selection.videoMode`（animation/static，旧数据缺省 animation）。宽屏图片完成后，使用事务更新原 `video_jobs.plan_json.mode/staticConfig` 和自动任务的渲染摘要及阶段，不新增第二条视频任务。字幕设置另存于 `selection.videoSubtitle`，缺省为72px、bottom、白字黑描边、不加粗；启动校验后冻结，生成视频时复制到 `plan_json.staticConfig.subtitle`，恢复与重试保持原配置。可选的 `staticConfig.coverText` 复用封面文字结构，与背景摘要和字幕一起保存在计划、草稿及渲染摘要中。缺省时省略该键，旧计划、关闭蓝金的手动任务及带字整图使用原图配字幕。详见 [自动背景图文视频](AUTOMATION-STATIC-VIDEO.md)。

## 静态图文视频（2026-12-06，仍为 v26）

字幕颜色、效果颜色、样式及加粗同样保存在 `plan_json.staticConfig.subtitle` 与现有草稿 JSON，无表结构变更。缺少新字段的旧任务使用原白字黑描边外观，备份恢复保留新增设置。

无 SQL 迁移、新表或新增列。模式、背景资产 ID／摘要／适配和字幕字号／位置保存于 `video_jobs.plan_json`，暂存复用 `editor_draft_json`。静态任务的 `provider_id` 可以为空；背景引用受删除保护，运行中不可重新定位，备份恢复保留引用。旧计划缺少 mode 按动画读取；默认动画字段不额外写入。旧程序的严格 JSON 解析不保证认识静态计划，降级使用升级前备份。见[静态视频验证](STATIC-SUBTITLE-VIDEO-VERIFICATION.md)。

## 一键生成正式讲稿与长稿配音（2026-11-30）

无表、列或迁移变更。正式讲稿以 narrationScript 保存在 writing_versions.content_json、既有创作草稿与任务预览中；旧JSON缺失时读取为空，不批量改写。配音稿沿用 editor_drafts 的 narration 类型，配音启动仍冻结完整文本到 ai_tasks。新版本向后读取旧数据；旧程序严格反序列化不认识新增字段，回退请使用升级前备份。

## 依赖环境配置（2026-11-29）

独立安装器仅在主程序关闭后备份并事务更新 `app_settings.video_runtime` 与已有 `local_narration` 的工具路径。保留音色路径；未初始化数据库不创建替代库。不增加迁移或修改业务表，详见 [依赖安装器](PORTABLE-DISTRIBUTION.md)。

## 我的声音 · 单人配音（2026-11-29）

新增兼容迁移 v26，重建 editor_drafts 并增加 narration 类型，保留旧草稿。配音任务复用 ai_tasks，kind=local_narration，input_json 冻结标题/讲稿/配置，preview_json 保存 assetId/durationSeconds；成功与音频素材同事务，取消或过期结果拒绝登记。配置存入 app_settings.local_narration。schema 变更后的历史夹具同步回退旧约束，备份校验保持严格。详见 [我的声音](MY-VOICE.md)。

## AI 整图封面（2026-11-26，仍为 v25）

无表结构变化、无 SQL 迁移。`ai_tasks.input_json.coverText` 可选，保存请求时的 `title/subtitle/brand`；整图任务当前 `prompt_version=cover-complete-v2`，发送旧待处理任务时同步记录实际使用版本，已完成任务及原输入保持不变。`cover_versions.config_json` 及封面草稿中的 `textMode` 为 `overlay/embedded`，读取缺省为 `overlay`，沿用原版本、素材及草稿表。整图素材名称标为「AI整图封面」，未采用时不改历史封面。新程序兼容旧 JSON；旧程序不识别新字段，回退须使用更新前备份。

自动制作模式保存到 `automation_runs.input_json.selection.coverTextMode`，取值同为 `overlay/embedded`，旧任务缺省 `overlay`。按任务冻结、重启恢复，复用现有 JSON，不新增全局偏好或迁移。

## 视频专属场景组件（2026-11-26，仍为v25）

26个原生主体继续保存到 `plan_json.scenes[].beats[].object`；主题沿用原字段，无表、列、设置、迁移或批量改写。Rust用共享目录校验主题与主体；编辑/单镜/自动交接均保留原代次与过期结果检查。历史图片和水墨资产不改写，详见[专属场景](VIDEO-NATIVE-SCENES.md)。

## 水墨主题下线（2026-11-26，仍为v25）

后续同日接入 42 种引擎画面风格：新任务主题白名单扩展为 `themes.json` 的 42 项，仍复用 `video_jobs.plan_json.theme` 和 `automation_runs.input_json.selection.theme`，schema 保持 v25，无表、列、设置或迁移变更。缺省仍为 `classic`，历史 `ink` 保留；不改写既有任务。下段为下线逐镜水墨新建时的历史记录，当前主题范围见[视频主题](VIDEO-THEMES.md)。

无表、列、设置或迁移变更。只限制新任务的主题输入并调整默认值；既有 `video_jobs.plan_json`、`automation_runs.input_json`、`ai_tasks` 和图片素材保留，历史 `ink` 的读取、续作、备份和渲染沿用原流程。不批量转换或清理用户数据。详见[视频主题](VIDEO-THEMES.md)。

## 音频临时创建地址（2026-11-16，仍为v25）

无表、列、索引、设置或迁移变更。`audio_jobs.notebook_url` 不再接受 `/notebook/creating`。已误存该路由的未提交准备任务，只有点击「重新打开」才以同一 UPDATE 清空地址、转为 `paused/verify_remote` 并递增原 `run_id`；输入快照、版本和创建时间保留。有生成、下载或素材记录时不清除。真实地址继续由已有空白笔记本确认流程登记；没有启动时批量清洗或正式书库修改。见[验证记录](IN-APP-AUDIO-VERIFICATION.md#临时创建页误识别修复2026-11-16)。

## 细致水墨视频与双主题（2026-11-16，仍为v25）

仍为 schema25，无表、列或迁移。每镜描述、运镜、AI 图片 taskId、冻结资产和 SHA-256 一起保存于 `video_jobs.plan_json.scenes[]`；图片模型标识 `imageProviderId` 区分新逐镜水墨与旧水墨渲染。图片生成继续复用 `ai_tasks` 和 `assets`，`kind=video_ink` 保存镜头任务；资产和 plan 引用事务提交/备份恢复。自动流程 `selection.detailedInk` 可选且默认 false，旧流程不追加收费图片请求。用户改字幕会清空依赖旧字幕的水墨镜头，单镜修改描述只解除本镜引用。详见[水墨视频实现与验证](INK-VIDEO.md)。

## 本期介绍与遗漏提醒（2026-11-15，仍为v25）

无表、列、设置、索引或迁移变更。完整报题在原 `writing_versions.content_json.audioPrompt` 组装保存，音频继续使用 `audio_jobs.input_json.prompt`；章节名称与正文沿用所选版本原 `source_snapshot_json`。开场疑似遗漏复用成功校核的 `ai_tasks.preview_json.warnings`，不单独保存重复状态、不改旧记录或原音轨。见[本期介绍修复](AUDIO-INTRODUCTION.md)。

## 自动流程账号复用偏好（2026-11-15，仍为v25）

复用 `app_settings`，新增普通设置键 `automation_account_reuse`，值为 JSON 布尔文本 `true` / `false`，不存在时默认开启。设置随重启、数据库及完整备份恢复保留；不保存 Cookie、密码或新增账号状态。各任务身份仍取原 `automation_runs.input_json.account`，读取官方身份匹配后才能沿用启动授权。无表、列或 SQL 迁移，人工材料确认字段仍保持原值。详见[一次确认与账号复用](AUTOMATION-CONFIRMATION.md)。

## 音频内容提醒（2026-11-15，仍为v25）

无表、列、索引、设置或迁移变更。成功内容校核的原始结果继续存入 `ai_tasks.preview_json`，新增 JSON `warnings` 数组；无提醒的历史记录派生为空数组。自动任务快照只从成功校核任务读取提醒，不将提示复制到流程状态或 `error`；备份、重开和阶段切换沿用原记录。恢复旧失败任务保留音频、字幕与输入快照，只在实际发出新校核时记录当前 Prompt 版本。未修改正式书库。见[内容提醒修复](CONTENT-CHECK-WARNINGS.md)。

## 合集名称候选（2026-11-15，仍为v25）

无新表、列或 SQL 迁移。`app_settings` 新增普通设置键 `douyin_collection_options`，值为本地合集名称的 JSON 字符串数组；缺键或空数组表示无候选。保存前对整组名称去首尾空白、校验1—200字符并按原顺序去重，然后单条 UPSERT。无效值拒绝整次写入，删除最后一项保存空数组。

候选跨书籍共用，随原数据库及完整备份恢复，不从历史任务重新补回已删选项。读写不修改 `publish_tasks.douyin_collection`、`automation_runs.input_json` 或账号默认值；任务仍在启动时单独冻结本次名称及已核对账号。备份、重启和历史任务隔离的验证见[合集候选验收](COLLECTION-OPTIONS.md)。

## 创作流程查询优化（2026-11-14）

仍为 schema v25，无表、列、索引、设置、迁移或历史数据修改。续作快照改用 `ROW_NUMBER() OVER (PARTITION BY project_id,chapter_id ORDER BY running DESC,updated DESC,id DESC)` 筛选每个范围的第一条及全部运行任务，保持原候选来源与归档过滤。自动任务快照仅查询 `status NOT IN ('completed','cancelled')`；已结束记录继续保留并可按 ID 读取。校核复用同一连接内已读取的数据，无持久缓存。见[流程优化记录](WORKFLOW-OPTIMIZATION.md)。

## 视频响度修复（2026-11-14）

仍为 schema v25，无表、列、设置或迁移变更。仅对本次导出的派生音轨做标准化，原素材引用、SHA-256、字幕和 plan_json 不改写；成片继续通过原事务归档，失败不登记成功。临时音轨不入库。见[视频响度修复](VIDEO-LOUDNESS.md)。

## 取消推荐时长（2026-11-14，当前规则）

仍为 schema v25，无新迁移。书籍/章节旧时长列保留为历史元数据，资料接口不再编辑，新书的旧非空列使用原默认占位值600，新章节为NULL；该值不参与生成。新生成/音频任务不写目标参数，既有版本、来源快照及媒体记录保留。旧推荐任务不再执行，旧自动 duration 阶段恢复后直接进入 writing。 实现、验收及边界见[取消推荐时长记录](DURATION-REMOVAL.md)。

## 章节精讲数据与兼容迁移（2026-11-13，v25）

[0025_chapter_creation.sql](../src-tauri/migrations/0025_chapter_creation.sql)新增book_chapters，保存章节名称、完整正文和独立可空目标时长；writing_versions、ai_tasks、audio_jobs、video_jobs、automation_runs、cover_versions、publish_tasks与assets增加可空chapter_id。旧记录均为NULL整书范围，原路径及书籍内版本号不重编。writing_versions增加只读source_snapshot_json。

editor_drafts沿用原表：章节资料/文案/封面owner为书籍ID:chapter:章节ID，新章节用new，新发布草稿追加:new；已保存发布草稿仍绑定任务ID。自动输入统一把旧selection.sourceAssetId迁移为selection.source={kind:asset,assetId:原ID}，其他输入、状态、提交标记和成果引用保留。所有章节继续完整发布准备流程。

已有v2—v24数据库启动升级前，先通过原SQLite备份接口保存到数据库同级chapter-upgrade-backups目录；备份失败不进入迁移，迁移事务失败回滚。备份源不修改，完整恢复保留章节、快照、草稿与所有成果并重映射本地路径，继续严格结构、完整性及外键校验。有引用的章节不能删除成整书成果，单章发布不改变整书发布状态。本轮只在隔离测试库执行迁移，未操作正式书库。见[设计](CHAPTER-VIDEO-DESIGN.md)与[验收](CHAPTER-WORKFLOW-VERIFICATION.md)。

## 模型地址与 Model ID 复用选项（2026-11-12，仍为v24）

无表、列或迁移变更。复用`app_settings`保存两组普通设置：`model_options_base_url`与`model_options_model_name`，值为JSON字符串数组，分别对应服务地址和模型名称候选。候选增删改只更新上述设置，不修改`model_providers`、已有模型凭据或历史创作。

设置键首次不存在时，读取已保存`model_providers`中对应字段的非重复值并写回；之后即使候选项被删空，也保存空数组，不会从模型表重新生成。地址写入复用模型配置的规范化及安全校验，模型名称按现有200字节限制校验。两组设置随数据库备份、恢复和应用重启保留，旧schema24数据库无需迁移。

## 模型调用分页与保留设置（2026-11-11，v24）

`0024_model_call_pagination.sql`仅将`model_calls_recent`替换为`(started_at DESC,id DESC)`联合索引，匹配分页排序；不新增调用表、不修改旧调用或业务数据。保留设置复用`app_settings`，键为`model_call_retention_days`，值为0/7/30/90的数字字符串；缺省或0表示全部保留。调用和设置均沿用数据库及完整备份恢复。

查询通过SQL LIMIT/OFFSET返回当前页与总数，每页最多100条。清理只删除`status <> 'running'`的model_calls行，过期按UTC的started_at与保留天数判断。保存策略和立即清理同事务，任一失败均回滚。自动清理在启动后及运行期间每小时复用同一删除函数，关闭策略不删除任何记录。索引页空闲空间由SQLite继续复用，不自动执行全库VACUUM。

v16/v23升级、超过200条的完整分页、同时间记录稳定顺序、运行中结束回写、删除隔离、策略重启/备份恢复与失败回滚均有回归。旧schema19—22模拟备份同步恢复其真实的单列索引，继续严格比较备份结构。旧程序不能打开v24数据库，回退需使用升级前备份。证据见[分页验收](MODEL-DIAGNOSTICS-VERIFICATION.md)。

## 自动制作预选合集（2026-11-11，仍为v23）

无表、列或SQL迁移。automation_runs.input_json.selection新增可省略的collectionName：null或旧JSON缺字段表示不加入合集，非空字符串保存去首尾空白后的完整名称（1—200字）。与原账号快照一起保留，不回填旧任务、不创建账号默认值。

save_bound_publish_task在创建发布任务、绑定流程及保存发布策略的同一事务，将冻结账号和collectionName写入既有publish_tasks.douyin_collection；accountId/id保持真实可空值。合集仍独立于媒体任务包，不将自动授权写成title_confirmed/covers_confirmed。数据库重开、SQLite备份恢复沿用原结构；昵称提示仍存app_settings.douyin_account_name，窗口确认权限不持久化。新程序可读取旧输入；旧程序不识别新增的流程输入字段，回退需使用更新前备份。

## 自动视频局部恢复（2026-11-10，仍为v23）

无表结构或迁移变更。视频页恢复当前失败字幕/分镜时，在同一事务领取原video_jobs并将关联automation_runs保留为paused、递增run_id、更新恢复提示；按本次选择同步input_json.selection.textProviderId和textProvider，重置本轮modelRetry。已有阶段、子任务关联、字幕、分镜及素材不清空。运行中、错阶段、无效模型或视频领取失败时不修改流程。见[恢复说明](AUTOMATION-VIDEO-RECOVERY.md)。

## 自动模型重试状态（2026-11-10，仍为v23）

无SQL迁移。原automation_runs.input_json追加兼容默认的modelRetry（enabled/retries/exhaustedProviderIds），记录同模型额外重试次数及本轮已耗尽模型；重开/备份保留。自动切换在同一事务更新selection、对应Provider快照和失败AI/视频任务模型引用，成功成果不改写。模型计数随阶段完成清零，耗尽名单保留；明确重试才重新开始一轮。旧JSON可读取，用户继续后启用新规则。见[模型重试说明](AUTOMATION-MODEL-RETRY.md)。

## 语音提醒本机偏好（2026-11-10，仍为v23）

无表、列、迁移或业务数据变化。总开关与界面主题一样属于本机偏好，保存在localStorage的`shuyin.voice-reminders`，未设置默认关闭；不随SQLite备份迁移到另一台设备。完成通知与去重只在应用会话中存在，重开或恢复数据库不会补播历史任务，也不把语音播放结果写成业务成功。原任务表与结果事务继续作为成功的唯一依据。

## 音频实际时长不作业务上限（2026-11-09，仍为v23）

取消自动制作15分钟和视频制作2小时的实际音频检查无需变更表结构或迁移。自动目标复用原目标输入规则，已保存target_duration_seconds、音频输入快照、video_jobs.plan_json中的实际时长/时间码及旧成果全部保留，不修改已有时长或重新生成。记录新的推荐Prompt版本audio-duration-v3；历史任务版本字符串继续可追溯。见[本轮验收](ACCEPTANCE-20261109.md)。

## 字幕校核与三尺寸制作（2026-11-08，v23）

新增0023_automation_media.sql，在automation_runs追加可空widescreen_task_id（ai_tasks外键）、widescreen_cover_id（cover_versions外键）与render_plan_sha256。迁移暂停旧活动流程、增加运行代次，保留旧workflowVersion、所有子任务/成果及上传/交接标记；不按新三图片授权继续旧双封面任务。历史详情仍可使用，旧流程需停止后再新建。

新流程input_json.workflowVersion=2。content_check_task_id指向kind=content_check任务，其input_json记录前置版本、音频任务/素材、视频任务以及音频SHA/实际时长/完整字幕摘要；preview_json记录verified/reason/changes。通过时version_id复用原版本或引用追加的based_on修订，不再保存一份可编辑副本。视频沿用原表，draft/transcript_ready表示字幕检查点；render_plan_sha256仅在分镜及三尺寸文件就绪后冻结。

迁移、精确备份结构检查、v22旧备份副本升级及回滚测试已覆盖，源备份不改写。v23不能由旧程序读取；回退需使用升级前备份。验证范围见[P2/P3验收](AUTOMATION-P23-VERIFICATION.md)。

## 前置创作流程（2026-11-08，v22）

新增`0022_automation_creation.sql`：automation_runs增加可空外键duration_task_id和content_check_task_id，writing_task_id用于音频前完整创作。旧writing_task_id移至content_check_task_id，旧流程输入标为workflowVersion=0，活动记录暂停并提示通过原业务详情继续或停止后新建，保留原子任务与发布标记。新流程workflowVersion=1。

input_json新增冻结description/sourceNotes、可空targetDurationSeconds和durationReason。未推荐时目标为null；推荐成功事务内同步流程快照、book_projects及ai_tasks。文案复用writing_versions；音频writing_version_id引用前置版本，input_json保存实际完整指导和冻结目标。前端writingVersionId从成功任务派生，无额外版本列或可编辑文案副本。

原数据库迁移和备份精确结构验证包含v22；旧备份先在副本升级，原文件不变。已有音频提示词与素材不重写，v22不能由旧版本读取，回退需升级前备份。验证见[P1验收](AUTOMATION-P1-VERIFICATION.md)。

## 自动流程旧 v20 升级修复（2026-11-07，v21）

真实安装版测试发现早期 v20 的 `automation_runs` 缺少 `publish_started`、`publish_handed_off`，但版本已为20，启动时不会重跑后来补充过的v20脚本。新增 `0021_automation_publish_markers.sql` 在事务中统一表结构，保留原流程ID、输入、子任务关联和时间；有标记的v20先保存并回填原值，缺失时默认0。迁移失败回滚表、索引与版本，不删除原任务。

启动与备份恢复共用迁移入口。备份校验只额外接受实测的两列均缺失的v20结构，其余表、索引和字段仍精确核对；恢复在内存副本升级，源备份保持不变。重开沿用暂停与核对原任务规则。v21不能由旧版本读取，回退使用升级前备份。实际全流程测试见 [现场验收](AUTOMATION-LIVE-TEST-20261107.md)。

## 自动流程（2026-11-07，v20）

`0020_automation_runs.sql`新增`automation_runs`：唯一启动键、书籍、冻结输入JSON、状态/阶段/代次/错误、音频/视频/文案AI/两背景AI/两封面/发布任务外键、发布策略JSON、上传开始/人工交接标记及时间戳。单活动索引覆盖运行、暂停、等待处理和等待最终发布；完成/取消后释放。输入含原书SHA-256、书名作者、目标时长、模型配置和可见账号指纹，不包含Cookie、密码或密钥。

子任务与流程关联共用原事务，过期绑定失败回滚。发布沿用`allow_download`和`scheduled_at`，旧默认值不变；自动任务显式写禁止保存、未来01:11，人工确认字段保持false，人工修改后自动策略失效。实际发布记录在原事务中同步流程completed。

数据库及完整备份包含新表，启动/恢复将活动流程暂停，保留上传意图；执行中禁止覆盖恢复。自动音频的`writing_version_id`为NULL；音频摘要沿用原表，计划摘要保存在文案AI任务输入。兼容v19升级，详见 [验收](AUTOMATION-VERIFICATION.md)。

## 完整表单暂存（2026-11-06，v19）

`0019_editor_owners.sql`重建editor_drafts，主键改为(owner_id,kind)，kind为writing/cover/project/publishing；project_id保留到book_projects的ON DELETE CASCADE，允许NULL的唯一情况是kind=project且owner_id=new。原writing/cover行完整复制，owner_id取原project_id，based_on、content_json、updated_at不变；增加project_id索引。

资料草稿owner为书籍ID或new，content保存{form,sourcePaths}；发布草稿owner为书籍ID:任务ID或书籍ID:new，content保存原PublishInput，包括未完成的scheduledAt空字符串。后台核对owner的书籍/任务归属和非published状态；不进行正式内容、文件或定时时间校验，继续限制对象形状及512KB上限。writing/cover来源版本校验保持不变。视频仍使用video_jobs.editor_draft_json。

save_project_with_documents/save_publish_task的同一事务在正式保存成功时清理本表单草稿；失败回滚保留。暂存不创建书籍、发布任务/任务包或素材关联。SQLite快照及完整备份包含新草稿；待绑定文件只是路径，未正式登记的原文件不包含在素材备份中。低版本不能打开v19，回退使用升级前备份。迁移、重开、归属、失败保稿、备份恢复及真实桌面证据见[验收记录](CREATOR-CONTINUITY-VERIFICATION.md)。

## 发布设置（2026-11-06，v18）

`0018_publish_settings.sql` 为 `publish_tasks` 增加 `allow_download INTEGER NOT NULL DEFAULT 1 CHECK (allow_download IN (0,1))` 和可空的 `scheduled_at TEXT`。旧任务默认允许保存、立即发布，原文案、素材、合集、状态、时间戳和发布记录不回填或重写。保存两个字段与原任务更新使用同一事务。

`scheduled_at=NULL` 表示立即发布；非空值只能为北京时间 `YYYY-MM-DDTHH:mm:00+08:00`，由 Rust 在保存前校验真实日期与未来时间。导出与上传快照再次校验未来时间，过期不再允许上传或导出；就绪任务仍可在作品实际发布后记录成功，已发布任务可展示历史时间。数据库与完整资料备份沿用现有机制，旧备份先升级到 v18。已验证 v17 升级、旧备份恢复、重开、快照和任务包兼容，见[发布设置验收](DOUYIN-SETTINGS-VERIFICATION.md)。

## 本机主题偏好（2026-11-05，仍为v17）

主题属于设备显示偏好，保存为当前应用 WebView 的 `localStorage.shuyin.theme`，值仅为 `light` / `dark`；不是业务数据，不写入 SQLite、编辑草稿或素材配置，不随数据库/完整资料备份恢复。首次打开、未设置或遇到无效值时默认为浅色；清除 WebView 数据后重新使用浅色，也可再次选择深色。无表、列、索引和SQL迁移；导航改组和任务折叠状态不增加持久化数据。SQLite继续作为结构化业务数据权威来源。见[浅色风格验收](LIGHT-THEME-VERIFICATION.md)及[工作台重构](UI-WORKBENCH-REDESIGN.md)。

## 第二版页面与选择导出（2026-11-05，仍为v17）

无数据库结构、迁移或数据契约变更。封面批量勾选仅存在于页面，不写配置或草稿；选中尺寸调用原封面版本接口，未选尺寸不新增版本。所有尺寸的编辑仍由已有草稿保留，保存全部配置仍为各尺寸追加原格式版本。模型、发布任务、备份及调用诊断继续读取原表；本次浏览器使用隔离 IPC 示例数据，未操作正式数据库，见[第二版验收](TECH-STYLE-V2-VERIFICATION.md)。

## 科技主题页面升级（2026-11-05，仍为v17）

无表、列、索引或SQL迁移，不新增主题、配色、书架完成度或播放器持久化状态。目录/创作提示/版本入口复用原设置和查询；历史入口复用原historyOpen，文案与换行继续保存到已有版本和草稿。配色不改封面配置、素材、字幕、视频计划或发布快照。Windows验证仅使用独立identifier的SQLite与D盘测试工作区，不以隔离数据代替正式库验收。见[本轮验收](TECH-STYLE-UPGRADE-VERIFICATION.md)。

## 原声试听界面（2026-11-04，仍为v17）

本轮无表、列、索引或SQL迁移。音频来源继续读取audio_jobs.asset_id和本书assets；成功任务与列表通过同一素材ID避免重复播放器。进度、音量、倍速、配色和波形包络只在界面或受限内存缓存保留，不写app_settings、编辑草稿或素材表。试听、寻迹与波形解码不更改源文件、字幕、计划、音频归档状态或历史。原SQLite备份和完整恢复规则不变，验证见[原声播放器验收](AUDIO-PLAYER-VERIFICATION.md)。

## 文案发布标签（2026-11-04，仍为v17）

`writing_versions.content_json`的publishing对象新增 `tags` 字符串（最多500字），例如 `"#读书 #我的前半生 #身份认同"`。新生成必填合法标签；旧对象缺字段时默认读为空，不UPDATE、回填或重写历史JSON。人工编辑允许空标签，新保存仍追加版本。`editor_drafts.content_json`沿用完整编辑对象保存，标签不单建表或重复状态。

发布来源选择同时带入标签，之后以既有 `publish_tasks.tags`保存实际可编辑文字快照；来源版本不被修改。任务包 `tags.txt`与manifest仍读取任务快照。数据库及完整备份自动保留上述JSON和现有列，无SQL迁移、表/索引/权限变化，`user_version=17`不变。旧程序不具备新增字段契约，回退应使用升级前备份。

## P3预览不持久化（2026-11-04，仍为v17）

生成中的文字快照只在任务Channel和当前页面保留，不写`editor_drafts`、`writing_versions`或`ai_tasks.preview_json`。当前稿的正常编辑继续由原自动草稿保存；全量结果完整校验后追加原历史，按项完整候选仍保存在原任务输出，明确采用才新增版本。无表、列、索引或迁移变化。取消/断流/结构错误及实际IPC/SQLite证据见[P3验收](P3-STREAMING-PREVIEW-VERIFICATION.md)。


## 视觉与创作交互优化（2026-11-04，仍为v17）

本轮无表、列、索引或SQL迁移。侧栏提示显隐使用`app_settings.sidebar_prompt_visible`，值为JSON布尔字符串，未设置默认为true；读取失败提示，写入失败保留原显示状态。原SQLite快照与完整备份自然包含此设置。

导航成果状态是对原书籍、editor_drafts、writing_versions、cover_versions、video_jobs、audio_jobs、assets及publish_tasks的查询结果，不新增完成度表或手动状态。文案历史只追加；预览不写库，字段取用进入原草稿。封面行内文字写原三尺寸配置，视频播放位置和正在播放的字幕/分镜只在界面保留。

发布前一次明确核对继续保存原title_confirmed/covers_confirmed字段。素材和标题变化撤销对应核对，任务包与最终人工发布记录沿用现有校验与事务。拖入文件复用书籍与来源原子保存；另存成片只写用户选择的新文件，不重写素材路径或历史。验证见[本轮验收](UI-UX-REFINEMENT-VERIFICATION.md)。

## 抖音账号昵称预填（2026-11-03，仍为v17）

复用 `app_settings` 的字符串键 `douyin_account_name`，仅保存最近一次人工确认的昵称，去除首尾空白，长度限定1–200字符。未设置返回空字符串；无效输入或写入失败不覆盖已保存值。该昵称随原有 SQLite 快照和完整备份保留，不保存账号 ID、头像指纹、浏览器会话或确认权限。

官方页昵称优先于保存的提示值，提示可修改；读取昵称不会自动确认账号或启用跨重启默认合集。本次不增加表、列、索引或迁移，数据库仍为v17。重开数据库和无效编辑回归见 `DOUYIN-FLOW-VERIFICATION.md`。

## 模型调用诊断与备份时间（2026-11-03，v17）

`0017_model_calls.sql`新增请求记录表model_calls：id主键；project_id可空外键，删除书籍时SET NULL；task_id为可空任务标识；model、stage、status、started_at必填；elapsed_ms、first_response_ms、input_tokens、output_tokens、total_tokens、error_code可空。status限定running/succeeded/failed/cancelled/interrupted。初次接入按started_at倒序建立索引并只展示最近200条；当前索引、分页及可选清理策略见顶部v24规则。表不保存提示词、响应正文、密钥或原始供应商错误，书籍删除后保留请求元数据。

每次真实Provider请求各写一条记录，长字幕/分镜的不同批次分别记录。首响应为HTTP响应头到达耗时，总耗时为Provider请求处理完成耗时；字段未知即NULL。响应完成状态只说明Provider返回有效文本/图片，不表示业务输出校验、正式保存或人工采用成功。启动和备份恢复把未完成running置interrupted，取消沿用请求Future生命周期，不把未知用量补成零。

最近一次用户备份成功后向既有app_settings写`last_successful_backup`，JSON为`{kind: "database" | "full", path, completedAt}`。只有备份完成才更新，失败保留旧值；完整备份path为manifest路径。记录随现有SQLite备份/恢复保存，但本次备份快照生成在本次成功时间写入之前，恢复它将回到快照中更早的备份记录。恢复前安全快照不计作新的用户备份。

续作目标只查询已有任务、草稿和版本，不新增表；缓存预览令牌和占用不入库。v16→v17新增表，不重写原任务、版本、素材或草稿。旧备份在隔离快照中按现有迁移列表升级，原备份不改写；低于v17的程序不能打开已升级数据库，回退需使用升级前备份。迁移、恢复、中断及实际重启证据见[剩余三项验收](CREATOR-COMPLETION-VERIFICATION.md)。

## 单镜重新生成（2026-11-03，仍为v16）

无表、列或SQL迁移。复用ai_tasks自由TEXT用途`video_scene_revision`，prompt_version为video-scene-revision-v1，input_json记录`{input:{jobId,runId,providerId,sceneIndex,subtitles,scenes,instruction},source}`；source是正式plan序列化后的SHA256字节数组。状态沿用pending/running/succeeded/failed/cancelled，模型选择与错误记录沿用现有字段。

start/prepare/finish均不写video_jobs.plan_json或editor_draft_json。准备与返回结果时检查源任务可编辑、run_id及正式计划摘要；取消状态在相同SQLite连接锁内检查，迟到候选不能成功返回。成功仅标记模型调用结束，不写writing_versions、素材或候选历史。候选由页面先对照再采用，采用只变更当前编辑的scenes[index]并进入原视频自动草稿；正式保存仍由save_video_plan校验写入。未采用候选不恢复；已采用草稿随原备份/恢复流程保留。重启时pending/running继续按既有规则标为中断。

## 视频运行环境检查（2026-11-03，仍为v16）

无表、列或迁移变化。检查读取原工作目录，接收页面当前VideoSettings并返回临时结果，不写app_settings或video_jobs。只有用户点击原“保存运行环境”才更新原video_runtime设置。识别路径、逐项结果与探测版本不持久化，避免把旧检查结果当成当前可用性。

## 视频编辑草稿与原文快照（2026-11-03，v16）

`0016_video_editor.sql`为video_jobs增加两个可空TEXT列：editor_draft_json保存`{basedOn,content:{subtitles,scenes,position},updatedAt}`，original_cues_json保存首次转写/导入的原始Cue数组。原有任务、plan_json、素材、时间戳及v9文案/封面草稿不改写；无需新表或新外键。草稿与任务同行，删除任务/书籍自然删除其草稿。

草稿basedOn须等于当前run_id且任务可编辑；内容允许不完整，大小上限4MiB，updatedAt由SQLite生成。暂存不改任务状态、正式plan_json或正式更新时间。正式编辑成功与清除旧草稿同一UPDATE，校验失败保留两者；新一轮认领清除上一代草稿并递增run_id。原文快照以COALESCE只写一次，且要求当前运行代次；原声时间码保持不变。

重启与SQLite快照备份/恢复保留两列，旧备份在隔离快照中自动迁移；v15升级与重复打开不覆盖旧任务。旧任务原文仍通过已登记SRT读取，缺失时提示；新任务的原文快照不依赖缓存文件。低于v16的程序不能打开升级后的数据库，回退应使用升级前备份。实际命令与覆盖范围见[本次验收](VIDEO-DRAFTS-VERIFICATION.md)。

## 字幕校对进度与参考（2026-11-02，仍为v15）

无表、列或SQL迁移。`video_jobs.plan_json`增加可省略的`subtitleReview: {promptVersion, completed, reference: {book, author, opening, ending}}`，记录已校对的连续字幕条数与开始校对时的参考快照。每个合法批次的cue文字、completed与stage=proofreading通过现有带run_id/status条件的UPDATE一起写入。字幕登记按是否还有未校对条目进入proofreading或storyboard；原始与校对SRT分别登记为本书素材，不覆盖源文件。

校对参考只读取本书对应音频任务的冻结prompt，没有关联记录时读取本书最新publishing.audioPrompt；不增加音频任务关联字段。取消/失败/正常重启/恢复保留已校对内容与游标，旧运行无法写回。继续未完成任务不重新取参考，已完成校对不重复请求。人工修改字幕或清空分镜重建时移除subtitleReview；只保存画面修改则保留。

旧plan缺字段按None读取，不自动重写或宣称已校对；旧任务已有分镜时继续保留，主动重建才校对。完整备份沿用原始/校对SRT素材及SQLite快照，不依赖运行缓存。新程序可读旧记录，旧程序严格JSON读取不保证读懂新字段，回退须使用升级前备份。

## 分镜重试的模型绑定（2026-11-02，仍为v15）

无表、列或迁移变化。继续准备或重新生成分镜时，校验当前选择是已启用的文本模型，再在同一条UPDATE中写入既有provider_id、running状态及递增run_id；模型校验或任务认领失败时保留原绑定和任务数据。继续准备不改plan_json，已保存字幕和分镜可复用；试片与完整渲染不改绑模型。

## 视频图片引用与插画用途（2026-11-02，仍为v15）

无表、列或SQL迁移。`video_jobs.plan_json.scenes[].image`保存本书图片assetId、本次source/rights、可省略的creator、contain/cover、0—1的x/y和宿主计算的sha256；有image时beats为空。没有image的旧记录不重写，未知字段和非法引用仍被拒绝；历史成片不改写，制作新版继续新建任务。

保存校对先完整校验本书图片，全部成功后才更新原plan_json；失败保留旧稿。试片签名/最终归档核对图片摘要，保存仍撤销旧试片资格。运行中移除或重新定位图片被拒绝；非运行任务的缺失素材记录保留，须重新定位/选用并保存。完整备份沿用assets文件收集和路径重映射，plan只引用稳定ID，来源/授权/裁切/摘要随数据库保留；预览缓存不备份。

`ai_tasks.kind`自v4起为无枚举约束TEXT，本轮新增用途`video_illustration`和Prompt版本`video-illustration-v1`，无需重建任务表。成功图片沿用asset_id引用，生成文件位于本书video/illustrations，不写cover_versions，也不自动更新video_jobs。失败、取消、重启与备份恢复沿用现有任务状态规则；原封面和历史任务保留。旧程序严格JSON读取不能保证读懂新图片字段，回退应保留升级前备份。测试与完整备份证据见 [P2验收](VIDEO-IMAGES-VERIFICATION.md)。

## 文本模型推理强度（2026-11-02，v15）

新增迁移 `0015_reasoning_effort.sql`，`model_providers.reasoning_effort` 为可空TEXT：NULL表示服务默认，仅文本模型可存none/minimal/low/medium/high/xhigh/max。SQL约束拒绝非法值及图片模型的非空值；保存层将图片用途的推理强度清空。

原v14配置新增列后均为NULL，模型、凭据引用、默认/启用标记及原时间戳保留。迁移及版本更新复用现有事务，失败保留v14；旧备份恢复在快照内升级，源备份不改写。v15备份与重启保留显式值，API Key仍仅存系统凭据库。低于v15的应用不能打开升级后的库，回退需使用升级前备份。

## 场景与景别 JSON 扩展（2026-11-02，仍为v14）

`video_jobs.plan_json.scenes[]`新增`environment`与`framing`，值来自唯一绘图目录；不增加表、列、迁移、素材用途或第二份状态。缺字段的旧物体计划读取为plain/reference，不执行UPDATE；显式空值/非法枚举和任意镜头字段不能保存或渲染。旧文字图解仍需原来的明确升级入口，已完成记录不能编辑。

只有用户保存校对或新生成分镜时才写入完整新计划，保存后撤销旧试片资格。数据库备份/恢复原样保留新字段、物体键、音频摘要及原字幕，不依赖预览缓存。回归覆盖旧JSON读取不变、新选择保存回读、备份恢复和失败保稿。新程序可读旧记录；旧程序的严格反序列化不保证读取新字段，回退须使用升级前备份，不能静默丢字段。证据见 [P1验收](VIDEO-SCENES-VERIFICATION.md)。

## 派生试片生命周期（2026-11-02，仍为v14）

无表/列或SQL迁移变更，`plan_json`形状也不变。同一video_jobs通过stage=previewing执行试片，run_id递增，状态仍使用running/awaiting_confirmation/failed/cancelled。预览成功返回确认；`finish_video_job`仅接受validating阶段，合法MP4也不能在预览阶段登记为正式成片。

保存字幕/分镜回到storyboard阶段，撤销旧试片展示资格；失败、取消和重启仍按原代次隔离，不覆盖旧音视频。预览清单/MP4/PNG保存在项目的当前运行缓存目录，不登记assets、不写业务表，运行结果的计划+源码签名和文件完整性决定是否可用。SQLite备份保留计划和任务；预览缓存不备份，恢复后缺失即重新试片。完整确认后仍在一个事务追加正式MP4/SRT。迁移、备份、停止和正式归档回归见 [P0验收](VIDEO-DIRECTOR-VERIFICATION.md)。

## 物体分镜 JSON 迭代（2026-11-01，仍为v14）

无表/列或迁移变更。`video_jobs.plan_json.scenes[].beats`保存`cue`（全局零基字幕索引）、`object`、`action`、`label`；目录由受控源码定义，不存模型代码或文件路径。旧场景的labels仍可解码，缺beats默认为空，仅用于历史读取；不能把旧文字图解当作新版绘图输入。升级由用户明确保存字幕并清空分镜，保留duration/audioSha256/cues，随后复用原任务准备流程。已完成任务不可改写，制作新版使用原音频和已登记SRT新建任务。历史素材、发布快照、备份和恢复不重写。

## 原声视频任务（2026-11-01，v14）

新增 `0014_video_jobs.sql`，user_version=14。video_jobs 记录书籍、源音频、可选源字幕、文本模型、状态/阶段、递增run_id、plan_json、错误、字幕/视频结果素材ID及时间。plan_json 保存原声SHA-256、标题、时长、带时间码字幕和受约束分镜；不存密钥。状态包括draft/running/awaiting_confirmation/succeeded/failed/cancelled，部分唯一索引限制单个running任务。MP4与最终SRT同一事务登记，重复完成返回已有结果，迟到结果不能写入。

重启/恢复将running置failed并递增run_id，保留已保存字幕和分镜，须手动重试。素材ID复用assets；完整备份沿用原声/字幕必需、视频可选的规则，缓存不备份。运行中禁止源素材移除/重新定位、书籍删除及数据库恢复。v12/v13升级和备份恢复检查见 [MG视频验收](MG-VIDEO-VERIFICATION.md)。后文v13及之前条目为历史切片记录。

## 多尺寸封面 JSON 扩展（2026-11-01）

SQLite 结构保持 v13，无迁移脚本或表/列变更：

- `editor_drafts(kind=cover).content_json` 保存 `{schemaVersion:2, activeSize, covers:[4:3配置,3:4配置,16:9配置]}`，含各尺寸未完成内容。即使正式保存后仍保留该工作区，记录当前选择和完整配置；based_on 继续引用本书合法封面版本。旧 schemaVersion=1 单份草稿在前端读取时展开，不改写原历史。
- `cover_versions.config_json` 仍为单个 CoverConfig schemaVersion=1，新增 `backgroundPrompt`（缺失默认为空，正式保存最多2000字）。每条版本及 PNG 仍只有一种尺寸，发布准备的双封面选择不变。
- `writing_versions.content_json` 增加 `coverPromptWidescreen`（缺失默认为空），新全量 AI 输出要求完整；旧数据仍可编辑/按项补全。
- `ai_tasks(kind=cover).input_json` 新任务记录目标 width/height。启动时既有中断任务恢复策略不变，不自动重发历史任务。

多尺寸配置和工作区随 SQLite 备份/恢复保留；背景仍引用 assets 的 ID，完整备份既有素材收集和路径重映射不变。兼容方向为新版读取旧记录；未承诺旧版应用能读取新版 JSON。验证见 `COVER-INDEPENDENT-VERIFICATION.md`。

## 新建书籍与来源文件原子保存（2026-10-28）

本地书籍绑定复用 `assets.asset_type=document` 与现有项目外键，不新增表或列，版本保持 v13。书籍和本次新增文档关联在同一事务内写入，路径重复、不可读、缺失或不支持的文件均使整次保存回滚；重开应用及备份恢复继续使用现有素材记录。

## 自动音频任务 v13（2026-10-28）

2026-10-30 来源流程调整：沿用 `notebook_identified` 先保存地址，再由 `notebook_created` 进入添加来源，但不再自动命名；旧命名阶段任务继续时核对原 URL 后进入上传。页面结构化错误经宿主转换为 `audio_step_failed`，复用现有错误字段、人工核对和提交不明保护。无新表、列或迁移，schema 仍为 v13。下段为之前命名恢复修复的历史说明。

2026-10-29 身份恢复修复：`notebook_identified` 在命名前保存既有 `notebook_url`，保留 `creating_notebook` 阶段。已记录地址的命名失败及重启可继续命名，只有命名回读成功才进入添加来源。旧无地址任务仅在用户确认且宿主核对为空白笔记本后原行关联，递增 `run_id`；禁止替换已记录的笔记本或重新关联已提交任务。继续使用 v13，无表、列或迁移变更。

2026-10-29 网站恢复补充：刷新/重新打开使用既有 paused 状态及递增 run_id；已完成与停止记录仅查看网页，不自动恢复。用户明确继续 failed/cancelled 时原行恢复，检查活动任务唯一性；adding_source/submitting 阶段恢复先只读 verify_remote。冻结输入、原笔记本、下载摘要及成品引用保持，无新迁移。

新增 `0013_audio_jobs.sql`，`user_version=13`。`audio_jobs` 保存项目与发布文案版本、冻结 `input_json`、唯一持久状态/阶段、递增运行编号、错误、远端 Notebook 身份、下载结果、素材引用及创建/提交/检查时间。`input_json` 只保存本次指导、目标秒数、格式和唯一来源快照；文档来源包含素材 ID、名称、大小和 SHA-256，文本来源保存资料文本。密钥、Cookie、临时签名下载 URL、浏览器 profile、标签页和 downloadId 不进入数据库。

部分唯一索引保证全局至多一个 `status NOT IN ('succeeded','cancelled')` 的任务；失败任务仍占位，只有用户明确停止跟进后才可开始新任务。状态为 created/waiting_login/preparing/generating/downloading/importing/succeeded/waiting_user/paused/failed/cancelled。页面观察只由 Rust 根据当前状态和阶段接受；提交结果不明时进入人工核对，不自动重新点击生成。

下载完成后 Rust 校验真实音频容器并复制到项目 `audio/`，再在同一事务中登记 `assets.asset_type=audio` 和任务 succeeded；重复恢复返回同一素材。完整备份通过既有 assets 规则自动包含最终音频，不包含未完成浏览器下载。应用启动与恢复把已开始任务置为 waiting_user/verify_remote 并递增运行编号；尚未开始、无 URL/提交记录的 opening/旧等待扩展任务可从 opening_site 继续。迟到结果不能写入。有未结束音频任务时拒绝恢复数据库，需先停止跟进。

当前数据库支持 v2–v13 备份恢复，旧备份在内存顺序升级且源文件不改写。v12→v13、单活动任务、冻结快照、跨书来源拒绝、文件指纹、真实音频归档、事务失败重试、备份恢复和发布素材关联均有 Rust 回归。2026-10-29 内置窗口替换无新迁移；缓存路径按任务/运行推导，摘要沿用 output_size/output_sha256。当前证据见 IN-APP-AUDIO-VERIFICATION.md；旧 Chrome 历史证据另见 `AUDIO-AUTOMATION-VERIFICATION.md`。

## 音频目标时长 v12（2026-10-27）

迁移 `0012_audio_duration.sql` 仅为 `book_projects` 新增可空 `audio_duration_source`（ai/manual），复用原 `target_duration_seconds`。NULL表示尚未设置，允许首次AI推荐；旧目标秒数、书籍资料、ID、时间戳和历史提示词均保留。迁移与user_version=12事务提交；冲突回滚保留v11。新入口只接受60—86400秒且为整分钟，数据库旧字段约束不收紧。

推荐任务复用 `ai_tasks.kind=publishing`，Prompt版本为 `audio-duration-v1`，input_json存推荐标记及项目/模型ID；不保存凭据或原书全文。有效推荐成功时，项目目标秒数/source=ai与任务succeeded在同一事务提交，不追加writing_versions；取消、结构错误或事务失败均不改变书籍时长。手动时长只改目标/source=manual及更新时间，不回写整份项目资料。常规生成input_json冻结targetDurationSeconds，音频按项仍先预览再追加版本。

既有备份校验按迁移清单支持v2—v12，保存的秒数和source随数据库备份恢复；旧备份在内存升级，不改写源文件。历史结果JSON不新增字段、不批量替换时长。回退旧程序需使用升级前数据库备份。

## 封面推荐兼容扩展（2026-10-27）

无表结构变更，数据库保持 v11，不新增 SQL 迁移。`writing_versions.content_json` 可包含 `coverDesign` 推荐对象；旧记录读取为无推荐且不改写原 JSON。`cover_versions.config_json`、封面草稿和 `cover_presets.style_json` 增加 `subtitleColor`，缺失时沿用该配置的 textColor；兼容 classic/night，新增 spotlight/ember/ocean 模板 ID。推荐和副标题色使用原有追加历史与备份恢复流程。

## 智能辅助发布 v11（2026-10-27）

`0011_douyin_collection.sql` 仅为 `publish_tasks` 增加可空且校验 JSON 的 `douyin_collection`。NULL 表示未选择；对象的 `name=null` 表示明确不加入合集，否则为真实选项名称，另存可空合集 ID、公开账号 ID 和显示昵称。既有任务、时间戳、素材、文字快照与发布记录不回填、不重写。

`save_douyin_collection` 在同一事务内保存任务意图及可选默认值。默认值复用 `app_settings` 的 `douyin_collection:{公开账号ID}`，昵称不足以启用记忆。当前适配器尚未验证稳定公开 ID，会返回 null，因此 UI 不提供持久化默认复选框。更改本次合集不会改账号默认；修改默认不会改旧任务。在线归类不属于媒体 manifest，修改合集不会失效 ready 包，也不修改包或原文件。

当前 `user_version=11`，数据库备份接受 v2–v11，旧备份在内存中升级。合集意图与默认随 SQLite 和完整目录备份恢复；浏览器会话、上传进度、头像指纹及 Cookie 不持久化。任务删除继续随项目级联。回归覆盖 v10→v11 原数据保留、迁移冲突回滚、旧备份逐版本恢复、合集重启/恢复与完整备份恢复；实际结果见 `DOUYIN-FLOW-VERIFICATION.md`。

应用更新偏好（2026-10-25）：复用既有 `app_settings`，键 `auto_update` 保存字符串 `true` / `false`，未设置默认为开启；通过受限 bool 命令读取/修改，随数据库备份恢复。版本、下载内容与进度属于运行状态，不新增业务表。schema 保持 v9，无迁移脚本。

## 1. 设计原则

- SQLite 作为第一版结构化业务数据主存储。
- 使用迁移脚本维护数据库版本。
- 使用事务保证关联数据一致性。
- 业务主键建议使用 UUID。
- 时间统一保存为 UTC 时间戳或规范 ISO 8601 字符串，并在 UI 转换为本地时间。
- 大型文件存储在文件系统，数据库保存路径与元数据。
- API Key 不存入普通业务表。
- 删除项目不得默认删除原始视频文件。
- 对常用过滤字段建立索引。
- JSON 字段仅用于适合扩展的结构，不用 JSON 取代所有关系表。

## 2. 核心表

> 下列为整体模型设计；M0 实现见第 7 节，M1 实际表及暂缓字段见第 8 节，M2 实际模型及创作版本见第 9 节。

### 2.1 book_projects

| 字段 | 类型 | 说明 |
|---|---|---|
| id | TEXT PK | 项目 ID |
| title | TEXT NOT NULL | 书名 |
| author | TEXT | 作者 |
| publisher | TEXT | 出版社 |
| isbn | TEXT | ISBN |
| description | TEXT | 简介 |
| source_notes | TEXT | 用户资料与笔记 |
| target_audience | TEXT | 目标受众 |
| content_style | TEXT | 内容风格 |
| target_duration_seconds | INTEGER | 目标时长 |
| status | TEXT | 项目状态 |
| workspace_path | TEXT | 工作目录 |
| created_at | TEXT | 创建时间 |
| updated_at | TEXT | 更新时间 |
| archived_at | TEXT | 归档时间，可空 |

### 2.2 script_versions

| 字段 | 类型 | 说明 |
|---|---|---|
| id | TEXT PK | 版本 ID |
| project_id | TEXT FK | 所属项目 |
| version_no | INTEGER | 版本号 |
| outline_json | TEXT | 大纲结构 |
| content_markdown | TEXT | 讲稿 |
| source_type | TEXT | ai / manual / mixed |
| prompt_version | TEXT | Prompt 版本 |
| model_name | TEXT | 模型名称 |
| is_confirmed | INTEGER | 是否确认 |
| created_at | TEXT | 创建时间 |

一个项目可以有多个讲稿版本。建议对 (project_id, version_no) 建立唯一约束。

### 2.3 publish_materials

| 字段 | 类型 | 说明 |
|---|---|---|
| id | TEXT PK | 素材 ID |
| project_id | TEXT FK | 所属项目 |
| material_type | TEXT | title / description / hashtags / cover-copy |
| content | TEXT | 内容 |
| version_no | INTEGER | 版本号 |
| is_selected | INTEGER | 是否选中 |
| is_confirmed | INTEGER | 是否确认 |
| model_name | TEXT | 模型名称 |
| created_at | TEXT | 创建时间 |

建议对项目、素材类型和版本号建立索引。

### 2.4 assets

| 字段 | 类型 | 说明 |
|---|---|---|
| id | TEXT PK | 素材 ID |
| project_id | TEXT FK | 所属项目 |
| asset_type | TEXT | video / cover / image / subtitle / document |
| file_path | TEXT | 路径 |
| original_name | TEXT | 原始文件名 |
| mime_type | TEXT | MIME 类型 |
| file_size | INTEGER | 文件大小 |
| checksum | TEXT | 校验值，可空 |
| width | INTEGER | 宽度 |
| height | INTEGER | 高度 |
| duration_seconds | REAL | 视频时长 |
| exists_status | TEXT | available / missing / unknown |
| created_at | TEXT | 创建时间 |

### 2.5 cover_versions

| 字段 | 类型 | 说明 |
|---|---|---|
| id | TEXT PK | 封面版本 ID |
| project_id | TEXT FK | 所属项目 |
| background_asset_id | TEXT FK | 背景素材，可空 |
| exported_asset_id | TEXT FK | 导出文件，可空 |
| template_id | TEXT | 模板 ID |
| layout_json | TEXT | 可编辑排版配置 |
| version_no | INTEGER | 版本号 |
| is_selected | INTEGER | 是否选中 |
| created_at | TEXT | 创建时间 |

### 2.6 model_providers

| 字段 | 类型 | 说明 |
|---|---|---|
| id | TEXT PK | 配置 ID |
| name | TEXT | 显示名称 |
| provider_type | TEXT | 服务类型 |
| base_url | TEXT | 服务地址 |
| model_name | TEXT | 模型名称 |
| reasoning_effort | TEXT NULL | v15：服务默认或文本模型的显式推理强度 |
| capabilities_json | TEXT | 能力声明 |
| is_default | INTEGER | 是否默认 |
| is_enabled | INTEGER | 是否启用 |
| credential_ref | TEXT | 系统凭据引用，可空 |
| created_at | TEXT | 创建时间 |
| updated_at | TEXT | 更新时间 |

不得保存 API Key 明文。credential_ref 只保存安全凭据引用或标识。

### 2.7 ai_tasks

| 字段 | 类型 | 说明 |
|---|---|---|
| id | TEXT PK | 任务 ID |
| project_id | TEXT FK | 所属项目 |
| task_type | TEXT | 任务类型 |
| provider_id | TEXT FK | 服务配置 |
| model_name | TEXT | 模型名称 |
| status | TEXT | 任务状态 |
| input_json | TEXT | 脱敏后的任务输入 |
| output_json | TEXT | 输出摘要 |
| error_code | TEXT | 错误码 |
| error_message | TEXT | 脱敏错误 |
| started_at | TEXT | 开始时间 |
| completed_at | TEXT | 完成时间 |
| created_at | TEXT | 创建时间 |

禁止将密钥、完整敏感请求头写入任务输入或日志。

### 2.8 publish_tasks

| 字段 | 类型 | 说明 |
|---|---|---|
| id | TEXT PK | 发布任务 ID |
| project_id | TEXT FK | 所属项目 |
| platform | TEXT | douyin 等 |
| video_asset_id | TEXT FK | 视频素材 |
| cover_version_id | TEXT FK | 封面版本 |
| title_material_id | TEXT FK | 标题素材 |
| description_material_id | TEXT FK | 描述素材 |
| status | TEXT | 状态 |
| task_directory | TEXT | 任务包目录 |
| checklist_json | TEXT | 检查结果 |
| created_at | TEXT | 创建时间 |
| updated_at | TEXT | 更新时间 |

### 2.9 publish_records

| 字段 | 类型 | 说明 |
|---|---|---|
| id | TEXT PK | 记录 ID |
| publish_task_id | TEXT FK | 发布任务 |
| platform | TEXT | 发布平台 |
| published_at | TEXT | 实际发布时间 |
| post_url | TEXT | 作品链接 |
| status | TEXT | 状态 |
| views | INTEGER | 播放量 |
| likes | INTEGER | 点赞量 |
| comments | INTEGER | 评论量 |
| favorites | INTEGER | 收藏量 |
| notes | TEXT | 备注 |
| created_at | TEXT | 创建时间 |
| updated_at | TEXT | 更新时间 |

### 2.10 app_settings

| 字段 | 类型 | 说明 |
|---|---|---|
| key | TEXT PK | 设置键 |
| value_json | TEXT | 普通设置 JSON |
| updated_at | TEXT | 更新时间 |

仅保存工作目录、默认模型 ID、封面尺寸和文案偏好等普通配置。不得将密钥写入该表。

## 3. 关系

```text
book_projects
  ├── script_versions
  ├── publish_materials
  ├── assets
  │    └── cover_versions
  ├── ai_tasks
  └── publish_tasks
       └── publish_records

model_providers
  └── ai_tasks

app_settings
  └── 应用级普通设置
```

## 4. 状态值

### 项目状态
- draft
- researching
- scripting
- material_preparing
- ready_to_publish
- published
- archived

项目流程允许跳步，状态不能强迫用户完成所有创作环节。

### 发布任务状态
- draft
- preparing
- ready
- publishing_manual
- published
- failed
- cancelled

第一版只有在用户确认发布成功后才能将任务标记为 published。

### AI 任务状态
- pending
- running
- succeeded
- failed
- cancelled

## 5. 数据一致性与迁移

- 启用 SQLite 外键约束。
- 为常用查询字段建立索引。
- 重要多表操作使用事务。
- 每次结构变更新增迁移脚本。
- 启动时检查并按序执行未执行迁移。
- 迁移失败时明确报错并保留恢复路径。
- 不允许通过删除数据库来“修复”迁移问题。
- 删除项目时使用明确的关联清理策略，不删除外部原始视频。
- 对文件系统操作与数据库写入设计补偿逻辑，避免单侧成功后数据失配。

## 6. 备份与恢复

- 提供手动备份。
- 备份数据库和必要配置。
- 不默认复制原始视频。
- 恢复前先备份当前数据。
- 恢复后校验数据库可读。
- 对路径失效的素材保留记录，并允许用户重新定位。

## 7. M0 技术验证数据库（2026-10-23）

- 文件：`%LOCALAPPDATA%\com.shuyin.desktop\shuyin.sqlite3`。
- 迁移：`src-tauri/migrations/0001_m0_probe.sql`，版本号 `PRAGMA user_version = 1`。
- 表：`m0_probe(id INTEGER PRIMARY KEY CHECK(id = 1), note TEXT NOT NULL, updated_at TEXT NOT NULL)`；文字限制 2000 字符，UTC 时间由 SQLite 生成。
- 仅保存一条可更新的技术验证文字，不保存视频路径、书籍内容或配置密钥。
- 首次建表及版本更新在同一事务中执行；重复启动只读取版本；迁移失败保留原数据库并返回错误；更高版本拒绝打开，不降级或删库。
- M1 应从版本 2 开始添加业务迁移，保留本地已有数据；不要重置版本号或复用 0001。

## 8. M1 实际数据库（2026-10-23）

新增迁移 `0002_projects_assets.sql`，`user_version=2`。按顺序、每版本一个事务执行；版本 1 升级保留 `m0_probe`，结构冲突回滚本次迁移，较高版本拒绝打开。

实际新增表：
- `book_projects`：第 2.1 节字段，加 `theme TEXT NOT NULL`；可选文字用空字符串，目标时长 1–86400 秒；限制状态和非空书名；归档时间随归档/取消归档更新。
- `assets`：仅实现 id、project_id、asset_type、file_path、original_name、file_size、modified_at（Unix 秒）、created_at。`exists_status` 每次读文件系统计算，不把过期状态作为数据库事实。MIME、尺寸、视频时长和 checksum 暂未实现。
- `app_settings(key TEXT PRIMARY KEY, value TEXT NOT NULL)`：目前只有纯文字 `workspace_root`，不提前保存 JSON 配置或密钥。

主键使用 SQLite `randomblob(16)` 生成的 32 位十六进制随机 ID，无新增 UUID 依赖。索引包含项目状态/更新时间、素材项目 ID；同一项目的规范化文件路径唯一。素材外键级联删除只清理数据库关联，不进行文件删除。

M1 当时的备份包含这三张业务表及 M0 验证表，仅接受 v2。M2 后的备份策略见下节。源文件、工作目录内容需要另行保管。恢复前的自动备份位于数据库同级 `backups` 目录；拒绝损坏、未知结构、额外触发器或外键失效的备份。恢复不会搬迁或复制路径指向的素材。

## 9. M2 实际数据库（2026-10-23）

新增 `0003_ai_writing.sql`，`user_version=3`；迁移失败回滚本次版本，保留 v2 数据。新增三表：

- `model_providers`：id、name、provider_type（当前仅 openai-compatible）、base_url、model_name、is_default、is_enabled、credential_ref、created_at、updated_at。部分唯一索引保证至多一个默认模型，默认模型必须启用。credential_ref 为随机系统凭据条目标识，不保存密钥。
- `writing_versions`：id、project_id、kind、version_no、content_json、source_type、model_name、prompt_version、is_confirmed、created_at。kind 为 outline / script / titles / descriptions / hashtags；`(project_id,kind,version_no)` 唯一。大纲和讲稿保存 `{format:"markdown",text}`；候选列表保存 `{format:"list",items}`。与第 2 节早期规划不同，M2 共用一张版本表，不并行创建 script_versions/publish_materials。
- `ai_tasks`：id、project_id、kind、provider_id、model_name、prompt_version、status、input_json、version_id、error_code、error_message、created_at、completed_at。输入仅记录项目/模型/参考版本 ID、类型和数量，不保存密钥、授权头或完整书籍资料；成功关联结果版本，错误为本地固定脱敏信息。

版本只追加，不修改或覆盖历史已确认内容；来源为 ai/manual/mixed。生成成功时，新版本、项目更新时间和任务成功状态在同一事务提交。任务取消后迟到响应不能写版本。应用重启将 pending/running 任务标为 failed/interrupted，不自动重试。

项目删除级联清理创作版本和任务，不删除媒体。模型删除保留历史任务和模型名，provider_id 设 NULL；有未完成任务时拒绝删除模型。系统凭据与 SQLite 不能共享事务：密钥替换先写新随机条目，数据库保存失败时删除新条目，旧条目保留；成功后清理旧条目，清理失败明确返回提示。

备份包含全部上述表但不含密钥。恢复接受 v2/v3：先核验对应原始 schema、完整性与外键，再在内存快照迁移到 v3，自动备份当前数据库后恢复。源备份文件保持原版本；有运行任务时拒绝恢复。备份中的未完成任务恢复为 failed/interrupted；恢复后按当前系统凭据库重新检查密钥，不伪造“已配置”状态。

## 10. 三项结果数据库 v4（2026-10-23）

新增 0004_publishing.sql。事务内同步重建 writing_versions 和 ai_tasks，扩展 kind=publishing，复制旧行后替换，保留任务到旧版本的外键引用、ID、时间戳及旧五类内容。模型表和凭据引用不改动。

publishing 的 content_json 为 `{format:"publishing",title,description,audioPrompt}`。一套结果一个版本，新生成/编辑只追加。标题≤30字，内容≤1000字，提示词≤20000字；AI 原始草案必须有五个完整章节，模板组装后再保存。任务 input_json 仅记录 projectId/providerId，不保存密钥或完整资料。

备份接受 v2/v3/v4，仍在内存中迁移旧备份，原备份不改写；恢复前备份当前数据库。迁移失败回滚，保留旧 schema 和数据，不重置数据库。旧格式只用于保留历史数据，新界面查询 publishing。

## 11. M3 封面版本 v5（2026-10-23）

新增 `0005_covers.sql`，user_version=5。只增加 cover_versions，原七张表及其记录不改写。迁移和版本更新在同一事务内执行。

用户澄清发布封面比例后，新保存/导出仅接受 1440×1080（4:3）与 1080×1440（3:4），本次调整不改变表结构或 schemaVersion。一次导出生成两条独立版本记录。旧尺寸 config_json、exported_path 与文件保留；转换比例只发生在页面恢复编辑后的新草稿，不重写旧行。

实际字段：id、project_id（关联 book_projects，ON DELETE CASCADE）、version_no、config_json、exported_path（配置保存时可空）、created_at。唯一约束 `(project_id, version_no)`；没有更新历史配置的接口。

与第 2.5 节早期草图不同，本轮将模板与背景素材 ID 保存在完整 config_json 中，不重复维护 template_id/background_asset_id 列；不增加导出素材表或 is_selected 状态。JSON 包含 schemaVersion=1，反序列化及保存时校验固定模板、尺寸、文字长度、颜色、字号、对齐与位置。

新版本和项目更新时间事务提交。PNG 只写项目 covers 目录中的唯一新文件；写入或数据库提交失败不会产生成功版本，并尝试清理本次新文件。删除项目只级联删除版本行，保留原图片与所有已导出文件。

备份现在接受 v2–v5，按原 schema 核验并在内存中顺序升级到 v5，不修改源备份。备份包含封面配置与路径，不包含背景/PNG 二进制；外部文件需另行备份。被删除或移动的背景保留引用以便提示恢复，不以删除历史记录修复缺失。

## 12. 可选图片生成 v6（2026-10-24）

`0006_image_generation.sql` 在模型表增加 `model_kind`（text/image，旧行默认 text），将单个默认文本模型索引替换为按用途唯一的默认模型索引；在 ai_tasks 增加可空 `asset_id`，外键指向 assets，移除关联时设 NULL。不新增表，不改写既有封面配置、路径或凭据引用；迁移失败整次回滚并保留 v5。

图片任务使用 `kind=cover`，input_json 仅保存 projectId/providerId/description，不包含 API Key。生成成功时以事务新增 assets、设置任务 asset_id/succeeded 及项目更新时间；实际 PNG 写入项目 covers 子目录中的唯一 `ai-background-{随机ID}.png`。失败清理本次未登记文件；取消后不允许迟到结果写入。背景未自动成为封面历史，用户保存/导出时才追加 cover_versions。

备份接受 v2–v6，继续核验原 schema 后在内存中迁移，不修改源备份；媒体不包含在数据库备份内。v5→v6 数据/凭据引用保留、迁移回滚、旧备份恢复均有 Rust 回归；隔离 Windows 实测 v6 备份恢复后模型、背景引用和封面历史一致，完整性/外键检查通过。

## 13. M4 发布准备 v7（2026-10-24）

新增 `0007_publish_tasks.sql`，事务内增加两张表及索引，旧表及记录不改写：

- `publish_tasks`：id、project_id、title、description、tags、video_asset_id、landscape_cover_id、portrait_cover_id、title_confirmed、covers_confirmed、status、task_directory、created_at、updated_at。标题/内容/标签是发布时的文字快照；不并行新增早期草图中的 publish_materials。视频和封面外键移除时设 NULL，任务仍可重新选素材。
- `publish_records`：publish_task_id（主键兼外键，一项任务一次确认）、published_at、post_url、notes、created_at。仅在明确确认后插入；记录、任务 published 状态和项目状态在同一事务提交。已发布任务固定，另一作品另建任务；不引入运营指标。

当前单一平台为抖音，平台名记录在任务包 manifest 中；未增加可选平台或重复配置。实际任务状态只使用 draft / ready / published。保存修改退回 draft，生成完整且有效的任务包后为 ready；每次查询按素材路径、文件大小/修改时间及任务包文件重查，失效时退回 draft。published 为已确认的历史事实，不因源文件后来移动而撤销。

迁移支持 v1 顺序升级至 v7。备份恢复接受 v2–v7，在内存迁移并提前备份当前库；旧备份文件保持原样。备份不含视频、封面和任务包目录，需另行保管。源视频仅引用；删除项目只级联数据库行，不删除视频、封面或任务包。

## 14. M5 数据验证（2026-10-24）

本轮没有数据库结构变更，schema 保持 v7。新增 v2–v7 逐版本恢复及安全备份回退回归，保留原备份字节、书籍资料、时间戳和缺失素材引用；三项目回归核对文案/封面历史、任务包、任务记录与凭据可用状态。任务包封面内容校验只影响查询时的就绪判定，沿用现有 ready→draft 转换，不新增持久化校验字段。

## 15. 封面素材结果扩展（2026-10-24）

表结构、索引与 `user_version=7` 均不变，无 SQL 迁移。`writing_versions.content_json` 的 publishing 对象新增四个字符串：`coverTitle`（≤30字）、`coverSubtitle`（≤60字）、`coverPromptLandscape` 和 `coverPromptPortrait`（各≤2000字）。新生成必填全部七项，并标注 `publishing-v2`。

旧三项 JSON 读取时由 serde 默认补空字符串，不执行 UPDATE 或批量回填，原始 JSON、ID、版本、时间及引用保持原样。人工编辑允许封面字段为空，因此旧版无需先生成封面才能保存。新保存仍追加版本；不把结果页封面素材重复写入 cover_versions，只有在封面页确认保存/导出才生成封面版本。

备份继续接受 v2–v7，现有快照包含完整 content_json。Rust 回归验证旧三项原始 JSON 在备份恢复后字节不变、新四项在重启后完整保留、超长字段拒绝新增版本，以及三书全流程的新字段随备份保留。升级后的结果由本次新代码读取；旧程序不具备新字段契约，回退需使用升级前的数据库备份。

## 16. 封面 16:9 尺寸扩展（2026-10-25）

保存校验增加 1920×1080，沿用 `cover_versions.config_json` 的宽高字段和 `schemaVersion=1`；数据库仍为 v7，无 SQL 迁移。批量导出追加 4:3、3:4、16:9 三条独立版本，原有行与文件不重写。已有 1920×1080 历史配置可直接恢复编辑，不再转换为 4:3。发布任务的两张封面引用保持原有比例要求。

## 17. 按项调整 v8（2026-10-25）

新增 `0008_generation_preview.sql`，只为 `ai_tasks` 增加可空且校验 JSON 的 `preview_json`，原记录、内容、时间戳及凭据引用不变。迁移与 `user_version=8` 在同一事务内提交；失败保留旧版本。

按项任务仍使用 `kind=publishing`，`input_json` 增加可选 `revision`：`basedOn`、`fields`、`instruction`。不记录原书全文、当前内容快照或密钥。请求使用来源版本，拒绝跨项目/跨类型引用、空字段集合、重复字段及超长要求；Prompt 版本为 `publishing-revision-v1`。

候选生成成功把完整合并结果写入 `preview_json` 并标记 succeeded，不新增 `writing_versions`。采用时事务内追加来源 mixed 的版本、写入实际模型和 Prompt 版本、设置 `version_id` 并清空候选；重复采用返回已关联版本。取消后的迟到响应不能写入候选，采用失败保留候选和旧版本。

备份接受 v2–v8，继续核验原 schema、完整性和外键，在内存中迁移旧备份；源备份不改写。v8 备份包含候选数据，正式 UI 不提供跨重启恢复候选。回退旧程序须使用升级前数据库备份，不对 v8 强制降级。

## 18. 创作草稿、个人样式与发布来源 v9（2026-10-25）

迁移 `0009_creator_workflow.sql` 在同一事务内新增：

- `editor_drafts`：联合主键 `(project_id, kind)`，kind 为 writing/cover，保存 `based_on`、`content_json`、`updated_at`；项目删除级联。来源版本由业务服务核验同项目/类型；允许未完成对象，JSON 上限512 KB。不新增历史版本，显式保存成功清除对应草稿。
- `cover_presets`：id、唯一 name、style_json、created_at，全应用共享；风格只含白名单字段，不携带书籍文字/素材引用。名称重复明确拒绝，应用与删除不改动封面历史。
- `publish_tasks.writing_version_id`：可空外键引用 writing_versions，删除来源时置空；旧任务为空，继续保留原文字快照。新保存校验 publishing 类型与同项目，任务包 manifest 记录来源和实际文本。

`cover_versions.config_json` 的 `schemaVersion=1` 增加 `backgroundX`、`backgroundY`（0–1）和 `backgroundZoom`（1–3）；旧 JSON 不重写，读取缺省0.5/0.5/1。所有比例共用同一草稿裁切值，分别追加导出版本。

v9 当时的 `user_version=9`，支持顺序升级和 v2–v9 数据库备份恢复。兼容迁移不删除旧行；结构冲突回滚整个 v9，保留 v8 数据与版本。回退旧程序需使用升级前数据库备份。

完整备份格式版本为1，与数据库版本独立。目录包含一致性 SQLite 快照、文件清单及 SHA-256，登记的素材/导出封面/当前任务包均复制；可选原始视频。草稿及样式随数据库保留。恢复在内存核验/迁移快照，将文件复制到新目录后重建 `workspace_path`、`file_path`、`exported_path`、`task_directory` 及包内引用，再自动备份当前库并替换。不复制未登记文件、旧的无引用任务包或系统凭据；未包含视频继续引用原路径，缺失时记录保留且任务退回草稿。

回归覆盖 v8→v9 保留/失败回滚、草稿重启、样式白名单、跨书来源拒绝、备份目录搬移、源文件移除后的恢复、遗漏视频、同大小损坏与越界路径拒绝。Windows 真实文件/数据库证据见 `CREATOR-WORKFLOW-VERIFICATION.md`。

## 19. M6 辅助发布（2026-10-26）

M6 当时 schema 为 v9，无迁移或新增持久化状态。`publish_snapshot` 只读取已校验 ready 任务的文字快照、视频引用和包内封面；上传会话与停止标志保留在 Rust 内存，不存网页、账号、Cookie 或浏览器进度。上传/填写完成不改任务状态、不插入发布记录；仅原有人工确认事务写入 published。会话数据不纳入业务备份，旧版数据库备份继续按原校验/恢复路径处理。独立安装版的完整性、外键、备份及升级数据比较见 `M6-VERIFICATION.md`。

M7沿用相同schema：全局任务列表关联book_projects读取书名，逐项使用现有checked校验；不新增队列表或缓存状态。文案来源仍是publish_tasks.writing_version_id，作品链接仍是publish_records.post_url；记录成功仅释放匹配任务的内存快照。备份恢复保留这些已有行，测试与隔离安装模拟记录边界见`M7-VERIFICATION.md`。

## 20. 音频制作与成片回填 v10（2026-10-26）

新增 `0010_audio_workflow.sql`，在同一事务内重建 `assets`、`publish_tasks` 与 `publish_records`：

- `assets.asset_type` 增加 `audio`，原视频、图片、封面、字幕与文档行原样复制。
- `publish_tasks` 增加可空 `audio_asset_id`，同项目音频外键；旧任务该字段为空。其余文字快照、视频、封面、状态、时间戳、任务目录和文案来源不变。
- `publish_records` 原样保留并继续引用重建后的任务。迁移后重新建立 `assets_project` 与 `publish_tasks_project` 索引。

v10 当时的 `user_version=10`，数据库备份支持 v2–v10。任务包 manifest 从 schema 1 升至 2，增加可空 `audio` 文件引用；旧任务包仍可读取，但缺少音频的待发布任务不会保持 ready。发布检查使用 `mp4parse 0.17.0` 只读取 MP4 ftyp/moov，不扫描完整 mdat，验证正时长、可读取画面尺寸与音轨，不限制横竖屏比例。音频只登记路径，不复制，不写入发布记录，也不上传抖音。
