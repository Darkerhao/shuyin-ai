# 自动制作封面排版样式

实现日期：2026-12-07。

## 醒目黄（2026-12-09）

新增第六套样式 `signal`「醒目黄 · 明亮反差 · 问题聚焦」。明黄底 `#ffe234`、深海军蓝主标题 `#14213d`、深灰蓝副标题 `#303b50`、朱红点缀 `#851f1a`；黑体、左对齐、居中布局，主标题 156px、副标题 42px。复用原有三比例渲染与文字适配，不增加局部高亮或新渲染路径。

设计依据是视觉显著性、易读性和具体问题带来的好奇：明亮大色块吸引注意，深色短标题降低阅读负担，小面积朱红只用于品牌与短线。建议文案两行、只提出一个有内容依据的问题，正文兑现答案；不以虚假危机或夸大承诺制造点击。配色本身不保证点击率提升，需要在相近选题和流量条件下观察点击与留存。

蒙层设为 0.8，优先缩略图可读性，取舍是背景图细节更弱。纯色底主／副标题对比度约 12.31:1／8.67:1；覆盖纯黑背景后仍约 7.75:1／5.46:1，朱红品牌约 4.62:1。实际 AI 图的美感仍需逐张检查。

工坊卡片、自动制作选择和常用配置沿用共享目录。TypeScript 模板 ID 从目录推导，Rust 保存校验也查同一目录，删除重复手写名单；未知模板继续拒绝。已保存封面不自动替换。无数据库迁移、新依赖或额外模型调用。新增用户可选能力，版本影响为 feat/minor，本次不手动升版本。

验证覆盖工坊逐样式应用／保存、整书与章节选择／传参、整图模式排除本地样式、三比例排版、Rust 配置与个人样式保存／重启，以及自动导出失败恢复。浏览器使用真实渲染器生成三比例 PNG，并在隔离挂载的实际 `AutomationSetup` 中选择醒目黄，检查颜色及无横向溢出。示例在 `output/signal-cover/`，文案与纹理仅作排版示例，未调用真实模型或安装版 IPC。

实际命令结果：`npx vitest run tests/automation.test.ts tests/covers.test.ts tests/coverRenderer.test.ts` 127 项通过；`cargo test --manifest-path src-tauri/Cargo.toml --locked --lib cover` 46 项通过；`npm run build`（含 TypeScript）、`npm run lint`、`npm run check:rust`、`git diff --check` 通过。首次 Rust 执行发现旧测试按章节硬编码两套颜色，与新增样式及黑金恢复不符，已改为逐字段核对共享模板，未删减校验字段。最终小字点缀色加深后已重新渲染并复跑前后端相关测试。生产构建仍有大 chunk 提示；未提交、打包安装或验证真实发布点击效果。

## 黑金焦点配色恢复（2026-12-09）

恢复主标题亮金黄 `#ffe45c`、副标题纯白 `#ffffff`，修正此前改为米白／灰金后黑金辨识度减弱的问题。保留黑底 `#141414`、橙色点缀及当前字号和 0.4 蒙层。修改共享样式目录，同时作用于自动制作样式示意、工坊新应用的样式和自动制作新生成的封面配置；已保存封面不批量重写。无数据库迁移或新增依赖。桌面安装版需要重新构建后验收。

本次验证：Node 直接读取共享 JSON 断言两项历史颜色，修改前失败、修改后通过；`npx vitest run tests/automation.test.ts tests/covers.test.ts tests/coverRenderer.test.ts` 共 124 项通过；`npm run typecheck` 与 `git diff --check` 通过。未执行安装包构建、浏览器或桌面视觉验收。

## 原始实现与验证

自动制作选择「AI 背景 + 本地排字」后，可选择 AI 推荐、纸页、深林、黑金焦点、醒目黄、赤焰醒目或蓝调纪实。指定样式显示示意，统一应用到 4:3、3:4、16:9 封面的字体、字号、颜色、遮罩、对齐及位置；保留对应尺寸的 AI 背景和校核后的文案。AI 推荐仍为默认选项。

工坊和自动制作共用 `src/types/coverTemplates.json`，没有新增依赖或第二份样式配置。自动制作的选择保存在既有 `automation_runs.input_json.selection.coverTemplateId`，无表结构变更或 SQL 迁移。旧记录缺少此字段时继续采用 AI 推荐。运行中选择锁定，暂停、恢复及封面导出重试均使用已保存的选择。未增加全局默认偏好，下一条新任务仍默认 AI 推荐。

AI 整图模式的文字已经绘入图片，因此隐藏本地排版选项，并发送 null；后端拒绝整图与指定本地样式的无效组合。没有增加图片请求或更改 AI 文案与背景生成过程，也没有修改已生成封面。

实际验证：

- `npm run build`：通过，包含 TypeScript 检查及 Vite 构建；存在大于 500 kB 的 chunk 提示。
- `npx vitest run tests/automation.test.ts tests/automation-tasks.test.ts tests/covers.test.ts tests/coverRenderer.test.ts`：4 个测试文件、122 项通过。
- `cargo test --manifest-path src-tauri/Cargo.toml --locked automation_`：57 项通过。
- `cargo fmt --manifest-path src-tauri/Cargo.toml`：修正本次 Rust 新增代码格式；随后 `npm run check:rust`（fmt 检查及 all-targets Clippy，警告视为失败）通过。
- `npm run lint`：通过。
- `git diff --check`：通过。
- `npm run dev` 与 ego-browser：挂载实际 AutomationSetup 组件的隔离页面，检查六个选项、选择黑金焦点后的提示与样式示意、无水平溢出，并检查截图 `output/automation-cover-style/spotlight.png`。该页面没有真实桌面 IPC，不作为安装版验收。

验收对应：整书与章节启动传参、整图切换清除样式、旧任务缺省、运行中回显与锁定由前端测试验证；无效样式／无效组合、重复启动输入变化、数据库重启恢复由 Rust 测试验证；三尺寸导出与本地失败重试验证黑金和纸页的实际配置及文案保留，原 AI 推荐和整图用例继续通过。

未执行安装包构建、人工安装版验收或收费模型完整制作。代码未提交、未推送；下一步可打包后用实际书籍验收。版本影响为兼容功能增强 `feat` / minor，本次不手动修改版本号。
