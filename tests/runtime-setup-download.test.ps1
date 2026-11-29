$ErrorActionPreference = 'Stop'
$source = Join-Path $PSScriptRoot '../scripts/runtime-setup/install.ps1'
$ast = [Management.Automation.Language.Parser]::ParseFile($source, [ref]$null, [ref]$null)
$function = $ast.Find({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Download-Verified' }, $true)
. ([scriptblock]::Create($function.Extent.Text))
$directory = Join-Path ([IO.Path]::GetTempPath()) ('shuyin-download-test-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $directory | Out-Null
$cache = Join-Path $directory 'cache'
New-Item -ItemType Directory -Path $cache | Out-Null
try {
    $payload = Join-Path $directory 'source.bin'
    $bytes = New-Object byte[] 524288
    (New-Object Random(42)).NextBytes($bytes)
    [IO.File]::WriteAllBytes($payload, $bytes)
    $component = [pscustomobject]@{name='download.bin';label='test';sha256=(Get-FileHash $payload).Hash;url=([uri]$payload).AbsoluteUri}
    $file = Download-Verified $component
    if ((Get-FileHash $file).Hash -ne $component.sha256) { throw 'Initial download mismatch' }
    $component.url = 'https://invalid.invalid/must-not-request'
    if ((Download-Verified $component) -ne $file) { throw 'Valid cache was not reused' }
    Move-Item -LiteralPath $file -Destination "$file.part"
    if ((Download-Verified $component) -ne $file) { throw 'Complete partial file was not recovered' }
    Remove-Item -LiteralPath $file
    [IO.File]::WriteAllBytes("$file.part", $bytes[0..262143])
    $component.url = ([uri]$payload).AbsoluteUri
    if ((Get-FileHash (Download-Verified $component)).Hash -ne $component.sha256) { throw 'Partial download resume failed' }
    Remove-Item -LiteralPath $file
    $component.sha256 = '0' * 64
    $rejected = $false
    try { $null = Download-Verified $component } catch { $rejected = $true }
    if (!$rejected -or (Test-Path -LiteralPath $file) -or (Test-Path -LiteralPath "$file.part")) { throw 'Bad download was accepted or retained' }
    Write-Output 'PASS: initial download, cache reuse, completed partial, partial resume, corrupt hash rejection'
} finally {
    $resolved = [IO.Path]::GetFullPath($directory)
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
    if (!$resolved.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase) -or !(Split-Path -Leaf $resolved).StartsWith('shuyin-download-test-')) { throw 'Unexpected cleanup path' }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
