# 自动制作常用配置

## 用户流程

在「自动制作并准备发布」说明下、视频制作方式上方选择常用配置。配置在本机跨书籍与章节共用。

- 保存为新配置：输入唯一名称（1—80字符），保留原配置；第一套自动设为默认。
- 更新当前配置：显式更新所选配置；临时修改不自动覆盖已保存版本。
- 切换：应用整套参数并刷新原表单预览。有修改时提供保存并切换、放弃修改并切换、取消；尚无命名配置时先命名。
- 管理：按名称搜索、使用、重命名、设为默认／取消默认、确认删除。只允许一套默认；删除默认配置后不自动改设其他项。
- 新打开表单时带入默认配置；启动期间等待设置加载完成。活动任务期间禁止修改与切换，仍使用冻结参数。
- 保存失败保留表单和弹窗；读取失败允许重试，禁止覆盖未读取的配置集合。

## 保存边界

保存文本／图片模型 ID、动画／图文模式、动画主题、封面文字模式、指定排版样式、字幕完整样式、配乐音量、目标合集名称和允许保存视频设置。

不保存模型密钥、书籍或章节 ID、原书与生成素材、音乐素材 ID、账号身份和授权勾选。已有曲目保持本次选择，应用配置只调整音量；换书时仍按现有规则清空曲目。模型已删除或停用时将对应选择置空并提示重新选择，不能直接启动。合集仍按当前账号和既有发布流程核对。

## 实现

- `AutomationPresets.vue` 负责命名配置的选择、保存与管理，`AutomationSetup.vue` 负责应用到现有参数；没有新增侧栏页面或制作执行路径。
- `automationPresets.ts` 通过 `automation_presets` / `save_automation_presets` 调用桌面后端。
- `database/automation_presets.rs` 使用现有 `app_settings` 的 `automation_presets` 键保存 `{items, defaultId}` JSON。单次 SQL 原子替换整个集合，写入前验证名称／标识唯一、默认引用、模式、主题、封面样式、字幕及音量范围；失败不覆盖旧值。
- 主窗口 `allow-automation` 权限增加上述两个命令；写命令另检查主窗口身份。
- 无数据库 schema 变更或迁移，无新增依赖。配置随现有 SQLite 备份路径保存；历史 `automation_runs.input_json` 不改写。
- 属于 `feat` / minor 兼容增强；版本由发布流水线处理，本次不手动升版。

## 验证

- `npx vitest run --maxWorkers=2`：40 个文件、616 项通过（最终增加启动等待和失效模型回归后另跑相关测试）。
- `npx vitest run tests/automation-presets.test.ts tests/automation.test.ts --maxWorkers=2`：最终相关回归 47 项通过，覆盖启动等待、失效模型、保存失败、重名、切换保护及管理操作。
- `npm run lint`：通过。`npm run build`：类型检查与 Vite 生产构建通过，保留已有大分块及 npm 用户配置提示。
- `cargo test --manifest-path src-tauri/Cargo.toml --locked automation_presets`：2 项通过；使用临时 SQLite 验证重新打开保留多套配置、独立更新、删除、非法输入拒绝且旧数据保留。
- `cargo fmt --manifest-path src-tauri/Cargo.toml --check`、Rust Clippy 全目标检查通过。
- 浏览器采用真实 Vue 组件和隔离 IPC 夹具，验证保存两套配置、搜索、切换默认、刷新回填。截图与脚本位于忽略目录 `output/automation-presets-ui/`；夹具使用独立浏览器测试数据，不读取用户数据库。

未安装新桌面版本，未执行真实账号发布或外部 AI 调用。浏览器夹具的持久化检查与 Rust SQLite 重新打开测试分别提供 UI 和数据证据，不等同于正式安装版端到端验收。
