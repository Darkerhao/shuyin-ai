# 自动制作封面排版样式

实现日期：2026-12-07。

自动制作选择「AI 背景 + 本地排字」后，可选择 AI 推荐、纸页、深林、黑金焦点、赤焰醒目或蓝调纪实。指定样式显示示意，统一应用到 4:3、3:4、16:9 封面的字体、字号、颜色、遮罩、对齐及位置；保留对应尺寸的 AI 背景和校核后的文案。AI 推荐仍为默认选项。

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
