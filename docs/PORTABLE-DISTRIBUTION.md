# Windows 完整依赖安装器

适用于已安装的书引 AI Windows x64 版（本轮核验 0.73.x）。用户只下载 `shuyin-ai-runtime-windows-x64-setup.exe`，选择依赖目录后，安装器自动下载、校验并配置运行环境。首次需要联网下载约 3.8 GB，建议预留 12 GB 空间，并保持电脑不休眠。

下载入口：[Windows 依赖发行页](https://github.com/Darkerhao/shuyin-ai/releases/tag/runtime-windows-x64-20261129-1)。主程序仍从普通应用版本发行页安装。此依赖发行版不参与 Tauri 应用更新，不占用 GitHub 的应用 latest 入口。

## 用户操作

1. 安装并启动书引 AI 一次，然后关闭软件。正在创作时安装器会提示先关闭，不强行终止任务。
2. 运行依赖安装器，建议选择空间充足的磁盘。Node、Python、模型、引擎、字体、FFmpeg 和渲染浏览器均自动准备；缺少微软 VC++ / WebView2 时会调用微软官方安装器，可能需要 Windows 管理员确认或重启。
3. 完成后使用桌面上的 **书引 AI（完整环境）** 启动。它为渲染子进程设置独立浏览器与 FFmpeg 路径；首次自动查找应用安装位置，找不到时选择已有的 `shuyin-ai.exe`。以后沿用所选位置。
4. 首次使用个人配音时，运行桌面上的 **书引 AI－配置我的声音**，选择自己的 `.safetensors` 音色及同目录同名 `.json`。安装器生成 `my-voice-config.json`，在软件“我的声音”中导入一次。已有音色配置会保留个人音色，只更新 Python、模型和 FFmpeg 路径。
5. 文本/图片 Provider、NotebookLM 和抖音仍使用用户自己的 API 密钥、账号和网络。依赖安装不包含账号、个人音色，也不执行最终发布。

如果下载中断，重新运行同一个安装器：已下载且摘要正确的文件直接复用，未下载完的文件继续下载。校验失败的半份文件删除后提示重试。下载完成、模型和浏览器检查通过后才更新应用设置。

## 包含的依赖

| 功能 | 固定依赖 |
| --- | --- |
| 视频渲染 | Node 24.22.2、Frametell 0.7.3 完整本地源码集合、42 个主题、字体及浏览器模块 |
| 渲染浏览器 | Chrome for Testing 153.0.8010.12，通过 Google 固定版本地址下载 |
| 音视频编码 | FFmpeg 6.1.1，通过 ffmpeg-static b6.1.1 原始分发地址下载 |
| 字幕识别 | CPython 3.12.4 嵌入环境、faster-whisper 1.2.1、av 16.1.0、Whisper small 多语言模型（CPU/int8） |
| 我的声音 | 独立 CPython 3.12.4 嵌入环境、qwen-tts 0.1.1 及已验证依赖、Qwen3-TTS 12Hz 0.6B Base 和语音 tokenizer（CPU） |
| 系统组件 | 按需检查并安装微软 VC++ x64 与 WebView2，下载后验证微软数字签名 |

模型 revision 和所有固定资产 SHA-256 记录在 `scripts/runtime-setup/manifest.json`。安装器从独立 GitHub Release 获取已准备好的 Python 与引擎资源，权重和第三方可执行程序从原始分发站点获取；用户电脑不需要预装 Python、Node、npm、Git、Rust 或编译工具。

Python 为独立嵌入环境，未复制开发机的 venv 启动器；`python312._pth` 限定本目录和本目录的 `Lib/site-packages`。字幕与配音依赖分开，沿用当前已验证版本，避免合并依赖导致模型版本冲突。原始包保留在安装目录的 `downloads` 中用于重试。

## 数据与分发

安装器只在应用关闭后更新现有 SQLite 的 `video_runtime` 和已有 `local_narration` 工具路径；旧设置先写入数据库同级的 `runtime-settings-backups`，设置更新使用同一事务。个人音色路径、书籍、历史任务和其他设置不变。没有数据库时不创建假库，提示先启动主程序再使用完整环境入口。无数据库结构变更。

Frametell 完整源码和原许可、各目录 NOTICE 随引擎资产分发。此 42 主题集合来自本机原先在用的引擎，和官方 `v0.7.3` 标签内容不同；`DISTRIBUTION-NOTICE.txt` 明确记录差异，不能仅凭 package.json 的版本号用官方标签代替该集合。引擎保持独立组件，并保留 AGPL 许可。Node、Python、模型和 Python 包的原许可随各自资源保留；Chrome、FFmpeg、微软运行库从其分发源下载。公开资源没有私人音色、音频、Cookie、密钥或业务数据库。

## 维护与验证

构建输入是隔离目录，结构为 `video-python/`、`voice-python/`、`engine/`、`node/`、`whisper/`、`qwen/`、`themes.json`；上游下载描述放在它同级的 `upstream-assets.json`。完整 Python 依赖清单与来源说明随 Release 提供，重建时应先核对实际模块与版本，不能复制 `pyvenv.cfg` 或个人工作目录。

```powershell
python -B tests/runtime-setup.test.py
python -B scripts/runtime-setup/build.py <隔离运行环境目录> <新输出目录>
& <NSIS目录>/makensis.exe /V2 scripts/runtime-setup/installer.nsi
```

安装脚本为 Windows PowerShell 5.1，源文件使用 UTF-8 BOM，安装器调用 x64 PowerShell。每次资源变更使用新的依赖版本、标签和摘要；发布前检查所有产物，先上传草稿，核验完整后公开，并设置 `make_latest=false`。`SHA256SUMS.txt` 覆盖安装器与全部 Release 资源。

本轮实际证据在忽略目录 `output/runtime-setup/verification`：中文空格目录安装（复用校验过的下载缓存）、离线模型加载、42 主题/字体/WebGL2、配置保留与回滚、实际短配音和字幕识别；已使用安装后环境真实生成 4.4 秒配音、识别对应字幕，并渲染 1920×1080 / 4.42 秒带音轨 MP4。下载脚本的首次下载、完整缓存、完成的半份文件、断点续传和坏摘要拒绝 5 项检查通过；配置数据保护 5 项回归通过。公开下载验证见最终回执。缓存安装不代表从空缓存下载全部大权重。尚未在全新 Windows 虚拟机安装微软组件，也不将局部验证承诺为所有电脑上的硬件性能或外部网站可用性。

## 公开交付（2026-11-30）

发行版已公开，13 个资源。安装器为 78,387 字节，SHA-256 为 `742ea635b16f240b2c49296c43ccf2ebf566257913886db0479b3e1b6968e2f0`。公开重下载安装器、源码、校验清单及主题文件均通过摘要验证。普通应用 latest 仍为 v0.73.0。所有资源与核验记录在 `output/runtime-setup/release-public.json` 和 `verification/public-download.json`。

公开下载的源码中的安装脚本已重新执行：实际联网获取 Node 35 MB 和主题文件、复用其他校验缓存，完成全部环境检查，重复配置返回 `changed=false`。日志为 `verification/public-install.log`。
