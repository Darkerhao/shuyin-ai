# 正式讲稿与长稿配音

## 当前行为（2026-12-06）

一键生成不再生成正式讲稿，仍生成发布文案、标签、音频指导和封面资料。“按项调整”保留“正式讲稿”，用户选中后仍可生成、预览并采用。支持手动编辑、历史对照、复制、导入和最多30000字的本地配音。

全量提示词使用 `publishing-v14`，返回结构不包含 `narrationScript`；新备选版本该字段为空，不覆盖当前稿或历史讲稿。全量流式预览忽略讲稿字段；按项生成保留原提示词、输出校验和讲稿预览。无数据库迁移、新依赖或数据清理。

## 本次验证（2026-12-06）

- 新全量契约测试修改前失败（缺少 `narrationScript`），修改后通过；覆盖全量无需讲稿、拒绝额外讲稿、全量预览不展示讲稿与按项预览保留讲稿。
- `cargo test --manifest-path src-tauri/Cargo.toml --locked --lib`：356 通过、3 个原有真实环境用例忽略；包括按项补稿、章节来源和存储回归。
- `npx vitest run tests/ai.test.ts tests/narration.test.ts tests/generation.test.ts tests/chapters.test.ts tests/drafts.test.ts --maxWorkers=2`：121 通过，覆盖一键无讲稿、按项生成并采用讲稿、当前手稿保留。
- `npm run lint`：通过。
- `npm run build`：TypeScript 与生产构建通过，存在大于500KB的产物提示。
- `npm run check:rust`：首次指出新增断言格式，修正后 fmt 与全部目标 Clippy 通过。
- 本次未调用真实收费模型、未执行桌面人工验收或重新打包安装版；未提交或推送。安装版生效需使用包含本次改动的新桌面构建。

## 历史行为与验证（2026-11-30，生成范围已由上文替代）

一键生成增加可直接朗读的完整正式讲稿，包含引子、甲子欢迎语、书名/完整章节报题、展开正文、呼应收束和固定结尾。默认以约8000—12000字为目标，来源不足允许较短，不编造、不重复凑字数。支持最多30000字的编辑、复制、TXT/Markdown导入与本地配音。

正式讲稿与发布文案、音频指导、封面资料保存为同一创作版本，可流式预览、版本对照和按项调整；旧版本可单独选择“正式讲稿”补充。配音框为空时带入当前生成稿，已有配音稿保持原样，用户点击“使用当前生成讲稿”并确认后才替换。配音启动先保存讲稿，再提交完整文本；相关按钮显式使用button类型，避免触发外层创作表单保存。

NotebookLM继续消费audioPrompt，本地单人配音消费正式讲稿。生成讲稿不自动发起语音合成。原自动视频流程保持原音频来源，后置内容校核不能改写audioPrompt或narrationScript。

## 实现与数据

- prompts/publishing-v13.md、publishing-revision-v12.md：完整口播要求、篇幅目标、事实及章节范围约束。
- src-tauri/src/ai.rs、ai/publishing.rs、ai/revision.rs、ai/preview.rs、ai/content_check.rs：生成、校验、预览、修订与后置校核保稿。生成时讲稿必填且不超过30000字；读取旧保存内容缺省为空。使用Box<str>缩小长文本字段内存表示，不改变JSON格式。
- src/modules/writing/WritingPage.vue、NarrationPanel.vue、src/types/ai.ts：编辑、计数、历史对照、复制、空稿带入和手写稿保护。
- src-tauri/src/narration.rs、narration/worker.py：30000字校验、导入与分段；单段仍不超过220字，保留异常音轨检查。CPU合成工作时限由6小时调整至36小时，不再拒绝超过2小时的合法成品。此时限不是完成时长承诺。
- src-tauri/src/ai_commands.rs：创作/按项请求超时由5分钟延至15分钟，其他模型请求不变；仍允许取消，不增加重试或第二次模型调用。
- 复用writing_versions.content_json、editor_drafts和ai_tasks，无SQL迁移、新表、新依赖或手工升版。旧程序不识别新增JSON字段，回退需恢复升级前备份。

## 验收标准与证据

- 一键生成返回独立正式讲稿并与版本保存：Rust输出契约、前端完整生成回归通过；空/缺失/30001字生成结果拒绝，30000字完整保留。
- 旧数据、章节和历史：旧版本读取为空；按项补稿不改其他字段；来源不一致时不得单独取用历史讲稿。现有保存、备份与重启回归通过。
- 配音衔接与草稿：空稿自动带入；手写稿保留；拒绝替换时内容不变；确认采用后保存；长文本原样传给配音接口，超限不能开始。
- 分段：Python验证恰好30000字的文字、标点与顺序保持，每段不超过220字。

## 实际执行

- `npm run lint`：通过。
- `npm run build`：TypeScript与Vite生产构建通过，仍有原有bundle大于500KB提醒。
- `npx vitest run tests/ai.test.ts tests/narration.test.ts tests/generation.test.ts tests/chapters.test.ts tests/drafts.test.ts --maxWorkers=2`：首次117通过、1失败，原测试写死9个文本框，加入正式讲稿后更新为10并增加字段断言。
- `npx vitest run tests/ai.test.ts tests/narration.test.ts --maxWorkers=2`：随后102项通过。
- `npx vitest run --maxWorkers=2`：最终全量578项中574通过，封面4项在与构建并行时触发原有5秒超时；未修改测试超时或断言。停止构建竞争后执行 `npx vitest run tests/covers.test.ts --maxWorkers=1`，封面61项全部通过。全部用例均有通过记录，但全量命令本次退出码为1。
- `python -B tests/narration-worker.test.py`：9项通过。
- `cargo test --manifest-path src-tauri/Cargo.toml --locked --lib`：最终353通过，3项依赖真实环境的测试按原设置忽略。
- `npm run check:rust`：fmt与全部目标Clippy通过。中间曾因新增字段触发large_enum_variant，缩小文本内存表示后通过，未关闭规则。

- ego-browser真实生产前端配合模拟Tauri接口：一键生成并保存9900字测试稿，空配音框自动带入；配音提交9900字且保存先于启动，外层创作表单没有误提交，未处理接口数为0。1366/800/390宽度均无页面横向溢出并检查截图。证据在忽略目录 `output/narration-script-check/receipt.json`、`script-*.png`。该测试稿用于长度与交互验证，不代表模型生成质量；没有调用真实模型或本地TTS。
- `git diff --check`：通过。

## 验证边界

本轮没有调用真实收费文本模型，篇幅目标与讲稿自然度尚待实测；没有执行完整30000字TTS、长音频响度处理或安装包验收，不将分段测试等同于长稿端到端质量通过。未提交、推送、替换正式安装版。下一步在包含改动的桌面构建中用真实资料生成一篇讲稿，核对事实和口播表达，再按需完成实际长稿配音。
