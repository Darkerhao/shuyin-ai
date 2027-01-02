param(
    [string]$Voice = 'zh-CN-XiaoyiNeural',
    [string]$Rate = '+0%',
    [string]$Pitch = '+0Hz',
    [string]$Proxy = '',
    [string]$Ffmpeg = 'ffmpeg',
    [string]$EdgeTts = '',
    [switch]$NoChime
)

$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($Proxy)) {
    if (-not [string]::IsNullOrWhiteSpace($env:HTTPS_PROXY)) {
        $Proxy = $env:HTTPS_PROXY
    } elseif (-not [string]::IsNullOrWhiteSpace($env:HTTP_PROXY)) {
        $Proxy = $env:HTTP_PROXY
    }
}

$ffmpegCommand = Get-Command $Ffmpeg -ErrorAction SilentlyContinue
if (-not $ffmpegCommand) {
    throw "FFmpeg not found: $Ffmpeg. Pass -Ffmpeg <path> or add ffmpeg to PATH."
}
$ffmpegExe = $ffmpegCommand.Source

$ttsExe = $null
$ttsBaseArgs = @()
if (-not [string]::IsNullOrWhiteSpace($EdgeTts)) {
    $ttsExe = (Get-Command $EdgeTts -ErrorAction Stop).Source
} elseif ($cmd = Get-Command 'edge-tts' -ErrorAction SilentlyContinue) {
    $ttsExe = $cmd.Source
} elseif ($cmd = Get-Command 'uvx' -ErrorAction SilentlyContinue) {
    $ttsExe = $cmd.Source
    $ttsBaseArgs = @('--from', 'edge-tts', 'edge-tts')
} else {
    throw "edge-tts not found. Install edge-tts (pip install edge-tts) or uv (uvx), or pass -EdgeTts <path>."
}

function Invoke-LoudnessMeasure {
    param(
        [string]$Executable,
        [string]$InputPath
    )
    $psi = [System.Diagnostics.ProcessStartInfo]::new()
    $psi.FileName = $Executable
    $psi.Arguments = "-hide_banner -nostdin -i `"$InputPath`" -vn -af `"loudnorm=I=-16:TP=-1.5:LRA=11:print_format=json`" -f null -"
    $psi.RedirectStandardError = $true
    $psi.RedirectStandardOutput = $true
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $proc = [System.Diagnostics.Process]::Start($psi)
    $stderr = $proc.StandardError.ReadToEnd()
    $proc.WaitForExit()
    if ($proc.ExitCode -ne 0) {
        throw "FFmpeg loudness measurement failed for ${InputPath}: $stderr"
    }
    $start = $stderr.LastIndexOf('{')
    $end = $stderr.LastIndexOf('}')
    if ($start -lt 0 -or $end -le $start) {
        throw "FFmpeg loudness JSON not found for ${InputPath}."
    }
    return ($stderr.Substring($start, $end - $start + 1) | ConvertFrom-Json)
}

$voiceDirectory = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../src/assets/voice'))
$phrases = Get-Content -LiteralPath (Join-Path $voiceDirectory 'phrases.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$tempDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ("shuyin-voice-" + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tempDirectory | Out-Null
$utf8NoBom = [System.Text.UTF8Encoding]::new($false)
$chimeExpr = '0.44*(min(t/0.003,1)*exp(-t/0.070)*(sin(2*PI*1318.51*t)+0.28*sin(2*PI*2637.02*t)*exp(-t/0.032)+0.10*sin(2*PI*3955.53*t)*exp(-t/0.018)) + gte(t,0.095)*min((t-0.095)/0.003,1)*exp(-(t-0.095)/0.105)*(sin(2*PI*987.77*(t-0.095))+0.25*sin(2*PI*1975.53*(t-0.095))*exp(-(t-0.095)/0.040)+0.08*sin(2*PI*2963.30*(t-0.095))*exp(-(t-0.095)/0.020)))*if(gt(t,0.20),max(0,1-(t-0.20)/0.05),1)'
$staged = @()

try {
    foreach ($phrase in $phrases.PSObject.Properties) {
        $name = [string]$phrase.Name
        $text = [string]$phrase.Value
        $txtPath = Join-Path $tempDirectory ($name + '.txt')
        $rawPath = Join-Path $tempDirectory ($name + '.raw.mp3')
        $normWavPath = Join-Path $tempDirectory ($name + '.norm.wav')
        $outPath = Join-Path $tempDirectory ($name + '.mp3')
        [System.IO.File]::WriteAllText($txtPath, $text, $utf8NoBom)

        $ttsArgs = @() + $ttsBaseArgs + @(
            '--voice', $Voice,
            "--rate=$Rate",
            "--pitch=$Pitch",
            '--file', $txtPath,
            '--write-media', $rawPath
        )
        if (-not [string]::IsNullOrWhiteSpace($Proxy)) {
            $ttsArgs += @('--proxy', $Proxy)
        }

        $synthesized = $false
        for ($attempt = 1; $attempt -le 2; $attempt++) {
            & $ttsExe @ttsArgs
            if ($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath $rawPath) -and (Get-Item -LiteralPath $rawPath).Length -gt 0) {
                $synthesized = $true
                break
            }
            if ($attempt -lt 2) {
                Start-Sleep -Seconds 1
            }
        }
        if (-not $synthesized) {
            throw "edge-tts failed for $name"
        }

        $stats = Invoke-LoudnessMeasure -Executable $ffmpegExe -InputPath $rawPath
        $filter = "loudnorm=I=-16:TP=-1.5:LRA=11:linear=true:measured_I=$($stats.input_i):measured_TP=$($stats.input_tp):measured_LRA=$($stats.input_lra):measured_thresh=$($stats.input_thresh):offset=$($stats.target_offset)"
        if ($NoChime) {
            & $ffmpegExe -y -v error -i $rawPath -vn -af $filter -ac 1 -ar 24000 -b:a 64k -map_metadata -1 $outPath
        } else {
            & $ffmpegExe -y -v error -i $rawPath -vn -af $filter -ac 1 -ar 24000 -c:a pcm_s16le $normWavPath
            if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $normWavPath)) {
                throw "ffmpeg normalization failed for $name"
            }
            & $ffmpegExe -y -v error `
                -f lavfi -i "aevalsrc=exprs='${chimeExpr}':s=24000:d=0.25:c=mono" `
                -i $normWavPath `
                -filter_complex '[1:a]silenceremove=start_periods=1:start_silence=0.03:start_threshold=-50dB:detection=peak[v];[0:a][v]concat=n=2:v=0:a=1[out]' `
                -map '[out]' -ac 1 -ar 24000 -b:a 64k -map_metadata -1 $outPath
        }
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $outPath) -or (Get-Item -LiteralPath $outPath).Length -le 10000) {
            throw "ffmpeg encoding failed for $name"
        }

        $staged += [PSCustomObject]@{
            Name = $name
            Source = $outPath
            Target = (Join-Path $voiceDirectory ($name + '.mp3'))
        }
        Write-Host "Generated $name.mp3 ($((Get-Item -LiteralPath $outPath).Length) bytes)"
    }

    foreach ($item in $staged) {
        Copy-Item -LiteralPath $item.Source -Destination $item.Target -Force
    }
    Write-Host "Updated $($staged.Count) voice reminders using $Voice."
} finally {
    if (Test-Path -LiteralPath $tempDirectory) {
        Remove-Item -LiteralPath $tempDirectory -Recurse -Force -ErrorAction SilentlyContinue
    }
}
