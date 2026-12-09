# 发布正文固定栏目名修复

日期：2026-12-09。版本影响：fix／patch，应用版本由发布流水线管理。

## 根因与修改

章节请求固定传入 audio.seriesName=读懂一章，整书为读懂一本书；publishing-v15 明确要求 description 结尾邀请收听该系列。模型因此在不同章节生成“欢迎收听《读懂一章》”。正文保存仅 trim，不是 UI 追加或章节数据缺失。

- 删除 prepare_generation 中固定系列名输入，保留真实书名、章节标题和正文快照。
- publishing-v16、publishing-revision-v14 取消系列名引用，以真实内容自然收尾，邀请语可选；只调整被选中的正文。
- content-check-v7 对旧正文里的通用栏目邀请语仅作局部修正，保留准确字段、音频及音频指导。
- 旧提示词保留历史溯源，运行入口切换到新版。不添加字符串替换补丁、模型调用、依赖、配置或迁移。

## 验收边界

章节、整书及自动制作请求均不再注入固定系列名；已有请求测试更新为验证该边界。原来源冻结和未选字段保留测试继续执行。章节请求断言先在旧代码失败，再在修复后通过。

已有文案不批量回填；新构建下可只选“发布内容”按项调整，预览后采用。重新校核只影响本次结果，既有音轨不改变。真实模型输出仍需验收，本地回归不保证模型每次遵循语义要求。未调用付费模型、未替换正式安装程序。

## 实际验证

Rust 命令先执行 `. ./.tools/env.ps1`；全量测试的 TEMP／TMP／SQLITE_TMPDIR 指向仓库 output/publishing-series-test-temp。

- `cargo test --manifest-path src-tauri/Cargo.toml --locked --lib chapter_generation_freezes_the_selected_text_and_duration_only_updates_that_chapter -- --nocapture`：修改请求前 1 项失败，修复后 1 项通过。
- `cargo test --manifest-path src-tauri/Cargo.toml --locked --lib -- --quiet`：373 项通过，3 项原有忽略。
- `cargo fmt --manifest-path src-tauri/Cargo.toml`：完成格式化。
- `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings`：通过。
- `npm run lint`：通过。
- `npm run build`：TypeScript 检查及 Vite 生产构建通过。保留已有主分块超过 500 kB 及本机 npm python／msvs_version 配置提示。
- `git diff --check`：通过。
