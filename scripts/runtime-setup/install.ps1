param(
    [string]$Directory = '',
    [switch]$Launch,
    [switch]$Voice,
    [switch]$VerifyOnly,
    [string]$DatabasePath = '',
    [switch]$NoSystemChanges
)
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$ProgressPreference = 'SilentlyContinue'
$manifest = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'manifest.json') -Raw -Encoding UTF8 | ConvertFrom-Json
if (!$Directory) { $Directory = Join-Path $env:LOCALAPPDATA 'ShuyinAI-Runtime' }
$installBase = [IO.Path]::GetFullPath($Directory)
$runtimeRoot = Join-Path $installBase $manifest.version
$cache = Join-Path $installBase 'downloads'
$database = if ($DatabasePath) { [IO.Path]::GetFullPath($DatabasePath) } else { Join-Path $env:LOCALAPPDATA 'com.shuyin.desktop\shuyin.sqlite3' }
$python = Join-Path $runtimeRoot 'video-python\python.exe'

function Assert-ApplicationClosed {
    if ($NoSystemChanges -and $DatabasePath) { return }
    if (Get-Process -Name 'shuyin-ai' -ErrorAction SilentlyContinue) { throw '请关闭书引 AI 后重试；安装器不会强行终止创作任务。' }
}

function Install-MicrosoftRuntime([string]$Url, [string]$Name, [string[]]$Arguments) {
    $file = Join-Path $cache $Name
    Invoke-WebRequest $Url -OutFile $file -UseBasicParsing
    $signature = Get-AuthenticodeSignature -LiteralPath $file
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') { throw "$Name 的微软签名验证失败。" }
    $installer = Start-Process -FilePath $file -ArgumentList $Arguments -Wait -PassThru -WindowStyle Hidden
    if ($installer.ExitCode -notin 0,3010,1638) { throw "$Name 安装失败：$($installer.ExitCode)" }
    if ($installer.ExitCode -eq 3010) { Write-Host '微软运行库安装后需要重新启动 Windows。' }
}

function Invoke-Native([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "执行失败（$LASTEXITCODE）：$Program" }
}

function Download-Verified($component) {
    $file = Join-Path $cache $component.name
    if ((Test-Path -LiteralPath $file -PathType Leaf) -and ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -eq $component.sha256)) { return $file }
    $partial = "$file.part"
    if ((Test-Path -LiteralPath $partial -PathType Leaf) -and ((Get-FileHash -LiteralPath $partial -Algorithm SHA256).Hash -eq $component.sha256)) {
        Move-Item -LiteralPath $partial -Destination $file -Force
        return $file
    }
    $curl = Join-Path $env:SystemRoot 'System32\curl.exe'
    # Resume from the exact same immutable URL; never execute an unverified download.
    & $curl --silent --show-error --fail --location --retry 2 --connect-timeout 30 --continue-at - --output $partial $component.url
    if ($LASTEXITCODE -ne 0) { throw "下载未完成：$($component.label)。已保留进度，重新运行安装器即可继续。" }
    if ((Get-FileHash -LiteralPath $partial -Algorithm SHA256).Hash -ne $component.sha256) {
        Remove-Item -LiteralPath $partial
        throw "文件校验失败：$($component.label)，请重试。"
    }
    Move-Item -LiteralPath $partial -Destination $file -Force
    return $file
}

function Check-Runtime {
    $env:HF_HUB_OFFLINE = '1'
    $env:TRANSFORMERS_OFFLINE = '1'
    $env:PYTHONUTF8 = '1'
    $env:CHROME_PATH = Join-Path $runtimeRoot 'browser\chrome-win64\chrome.exe'
    $env:FFMPEG_PATH = Join-Path $runtimeRoot 'ffmpeg\ffmpeg.exe'
    Invoke-Native (Join-Path $runtimeRoot 'node\node.exe') @((Join-Path $PSScriptRoot 'verify.mjs'), $runtimeRoot)
    Invoke-Native $python @('-I', (Join-Path $PSScriptRoot 'verify.py'), 'whisper', $runtimeRoot)
    Invoke-Native (Join-Path $runtimeRoot 'voice-python\python.exe') @('-I', (Join-Path $PSScriptRoot 'verify.py'), 'qwen', $runtimeRoot)
}

try {
    if ($NoSystemChanges -and !$DatabasePath -and !$VerifyOnly) { throw '隔离测试必须显式指定测试数据库。' }
    if (![Environment]::Is64BitOperatingSystem) { throw '此安装器需要 Windows x64。' }
    if (!$Voice -and !$VerifyOnly) { Assert-ApplicationClosed }
    if (!$Launch -and !$Voice) {
        New-Item -ItemType Directory -Force -Path $runtimeRoot,$cache | Out-Null
        if (!$VerifyOnly) {
            $index = 0
            foreach ($component in $manifest.components) {
                $index++
                Write-Host "[$index/$($manifest.components.Count)] $($component.label)"
                $download = Download-Verified $component
                $target = Join-Path $runtimeRoot $component.target
                if ($component.kind -eq 'zip') {
                    New-Item -ItemType Directory -Force -Path $target | Out-Null
                    Invoke-Native (Join-Path $env:SystemRoot 'System32\tar.exe') @('-xf', $download, '-C', $target)
                } elseif ($component.kind -eq 'gzip') {
                    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $target) | Out-Null
                    $inputStream = [IO.File]::OpenRead($download)
                    $gzip = New-Object IO.Compression.GZipStream($inputStream, [IO.Compression.CompressionMode]::Decompress)
                    $outStream = [IO.File]::Create($target)
                    try { $gzip.CopyTo($outStream) } finally { $outStream.Dispose(); $gzip.Dispose(); $inputStream.Dispose() }
                } else {
                    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $target) | Out-Null
                    Copy-Item -LiteralPath $download -Destination $target -Force
                }
            }
        }
        # Microsoft installers handle already-installed versions; run only when needed.
        if (!$NoSystemChanges -and !$VerifyOnly) {
            $vc = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64' -ErrorAction SilentlyContinue
            if (!$vc -or $vc.Installed -ne 1 -or $vc.Minor -lt 40) {
                Install-MicrosoftRuntime 'https://aka.ms/vs/17/release/vc_redist.x64.exe' 'vc_redist.x64.exe' @('/install','/passive','/norestart')
            }
            $webview = Get-ChildItem 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients','HKCU:\Software\Microsoft\EdgeUpdate\Clients' -ErrorAction SilentlyContinue |
                Get-ItemProperty | Where-Object { $_.name -match 'WebView2' -and $_.pv -and $_.pv -ne '0.0.0.0' }
            if (!$webview) {
                Install-MicrosoftRuntime 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' 'MicrosoftEdgeWebview2Setup.exe' @('/silent','/install')
            }
        }
        Write-Host '正在启动浏览器、加载字体和离线模型，请稍候……'
        Check-Runtime
        if ($VerifyOnly) { Write-Host '运行环境检查通过。'; exit 0 }
        $helper = Join-Path $installBase 'setup'
        New-Item -ItemType Directory -Force -Path $helper | Out-Null
        foreach ($file in @('install.ps1','manifest.json','configure.py','verify.mjs','verify.py')) { Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination (Join-Path $helper $file) -Force }
        if (!$NoSystemChanges) {
            $shell = New-Object -ComObject WScript.Shell
            foreach ($entry in @(@('书引 AI（完整环境）','-Launch'),@('书引 AI－配置我的声音','-Voice'))) {
                $shortcut = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) ($entry[0]+'.lnk')))
                $shortcut.TargetPath = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
                $shortcut.Arguments = '-NoProfile -ExecutionPolicy Bypass -File "'+(Join-Path $helper 'install.ps1')+'" -Directory "'+$installBase+'" '+$entry[1]
                $shortcut.WorkingDirectory = $installBase
                $shortcut.Save()
            }
        }
    }
    if ($Voice) {
        Add-Type -AssemblyName System.Windows.Forms
        $dialog = New-Object System.Windows.Forms.OpenFileDialog
        $dialog.Title = '选择自己的 Qwen3-TTS 音色（同目录须有同名 JSON）'
        $dialog.Filter = '个人音色|*.safetensors'
        if ($dialog.ShowDialog() -eq 'OK') {
            Invoke-Native $python @((Join-Path $PSScriptRoot 'configure.py'), 'voice', $runtimeRoot, $dialog.FileName)
            [Windows.Forms.MessageBox]::Show('配置已生成：'+(Join-Path $runtimeRoot 'my-voice-config.json')+"`n请在软件的‘我的声音’中导入这个配置。",'书引 AI') | Out-Null
        }
        exit 0
    }
    Assert-ApplicationClosed
    $env:PYTHONUTF8 = '1'
    Invoke-Native $python @((Join-Path $PSScriptRoot 'configure.py'), 'configure', $runtimeRoot, $database)
    if ($Launch) {
        $env:CHROME_PATH = Join-Path $runtimeRoot 'browser\chrome-win64\chrome.exe'
        $env:FFMPEG_PATH = Join-Path $runtimeRoot 'ffmpeg\ffmpeg.exe'
        $env:PATH = (Join-Path $runtimeRoot 'node')+';'+$env:PATH
        $saved = Join-Path $installBase 'application-path.txt'
        $appPath = if (Test-Path -LiteralPath $saved) { (Get-Content -LiteralPath $saved -Raw -Encoding UTF8).Trim() } else { '' }
        if (!$appPath) {
            $uninstall = Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue |
                Get-ItemProperty | Where-Object { $_.DisplayName -eq '书引 AI' } | Select-Object -First 1
            if ($uninstall.InstallLocation) {
                $candidate = Join-Path $uninstall.InstallLocation 'shuyin-ai.exe'
                if (Test-Path -LiteralPath $candidate -PathType Leaf) { $appPath = $candidate }
            }
        }
        if (!$appPath -or !(Test-Path -LiteralPath $appPath -PathType Leaf)) {
            Add-Type -AssemblyName System.Windows.Forms
            $dialog = New-Object System.Windows.Forms.OpenFileDialog
            $dialog.Title = '首次启动：选择已安装的 shuyin-ai.exe'
            $dialog.Filter = '书引 AI|shuyin-ai.exe'
            if ($dialog.ShowDialog() -ne 'OK') { exit 0 }
            $appPath = $dialog.FileName
            [IO.File]::WriteAllText($saved, $appPath)
        }
        Start-Process -FilePath $appPath -WorkingDirectory (Split-Path -Parent $appPath) -WindowStyle Hidden
    } else { Write-Host '安装完成。请使用桌面上的“书引 AI（完整环境）”启动软件。首次个人配音请运行“配置我的声音”。' }
    exit 0
} catch {
    Write-Host $_.Exception.Message -ForegroundColor Red
    Write-Host '已下载文件和原有创作数据保留。修正问题后重新运行安装器。'
    exit 1
}
