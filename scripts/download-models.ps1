# Downloads the TinyASR models into app\models (run once before building).
$ErrorActionPreference = "Stop"
$base = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models"
$dir = Join-Path $PSScriptRoot "..\app\models"
New-Item -ItemType Directory -Force $dir | Out-Null
foreach ($name in @("en-fa.tzf.gz", "silero_vad.onnx.gz", "tinylid.bin.gz")) {
    $gz = Join-Path $dir $name
    Write-Host "Downloading $name ..."
    Invoke-WebRequest "$base/$name" -OutFile $gz
    $out = $gz -replace '\.gz$', ''
    $in = [IO.File]::OpenRead($gz)
    $gzip = New-Object IO.Compression.GzipStream($in, [IO.Compression.CompressionMode]::Decompress)
    $fs = [IO.File]::Create($out)
    $gzip.CopyTo($fs)
    $fs.Close(); $gzip.Close(); $in.Close()
    Remove-Item $gz
    Write-Host "  -> $out"
}
Write-Host "Models ready. Now build with the commands in BUILD.md."
