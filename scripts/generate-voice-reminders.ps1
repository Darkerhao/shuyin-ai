param(
    [string]$Voice = 'Microsoft Huihui Desktop',
    [string]$Ffmpeg = 'ffmpeg'
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$voiceDirectory = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../src/assets/voice'))
$phrases = Get-Content -LiteralPath (Join-Path $voiceDirectory 'phrases.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$speaker = [System.Speech.Synthesis.SpeechSynthesizer]::new()
try {
    $speaker.SelectVoice($Voice)
    $format = [System.Speech.AudioFormat.SpeechAudioFormatInfo]::new(22050, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
    foreach ($phrase in $phrases.PSObject.Properties) {
        $wavPath = Join-Path $voiceDirectory ($phrase.Name + '.wav')
        $mp3Path = Join-Path $voiceDirectory ($phrase.Name + '.mp3')
        $speaker.SetOutputToWaveFile($wavPath, $format)
        $speaker.Speak([string]$phrase.Value)
        $speaker.SetOutputToNull()
        & $Ffmpeg -y -v error -i $wavPath -vn -ac 1 -ar 22050 -b:a 64k -map_metadata -1 $mp3Path
        if ($LASTEXITCODE -ne 0) { throw "ffmpeg failed for $($phrase.Name)" }
        Remove-Item -LiteralPath $wavPath
    }
} finally {
    $speaker.Dispose()
}
