Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
Name "书引 AI 完整依赖安装器"
OutFile "..\..\output\runtime-setup\assets\shuyin-ai-runtime-windows-x64-setup.exe"
InstallDir "$LOCALAPPDATA\ShuyinAI-Runtime"
RequestExecutionLevel user
!define MUI_WELCOMEPAGE_TEXT "为已经安装的书引 AI 自动准备视频、字幕识别和本地配音环境。首次需下载约 4 GB，建议预留 12 GB 磁盘空间。请先关闭书引 AI。账号、API 密钥及个人音色由您自己提供。"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "SimpChinese"
Section
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "此安装器需要 Windows x64。"
    Abort
  ${EndIf}
  ${DisableX64FSRedirection}
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "install.ps1"
  File "manifest.json"
  File "configure.py"
  File "verify.mjs"
  File "verify.py"
  DetailPrint "正在下载和检查依赖，进度显示在 PowerShell 窗口中……"
  ExecWait '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "$PLUGINSDIR\install.ps1" -Directory "$INSTDIR"' $0
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONSTOP "安装未完成。请查看控制台错误；重新运行可复用已下载文件。"
    SetErrorLevel 1
    Abort
  ${EndIf}
SectionEnd
