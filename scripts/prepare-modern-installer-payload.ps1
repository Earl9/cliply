$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$payloadDir = Join-Path $repoRoot "apps/cliply-installer/src-tauri/payload"
$sourceExe = Join-Path $repoRoot "src-tauri/target/release/cliply.exe"
$sourceIcon = Join-Path $repoRoot "src-tauri/icons/icon.ico"
if (-not (Test-Path -LiteralPath $sourceExe -PathType Leaf)) {
  throw "找不到 Cliply 原生发布程序，请先运行 cargo build --manifest-path src-tauri/Cargo.toml --release --locked。"
}
$inputStream = [System.IO.File]::OpenRead($sourceExe)
try {
  if ($inputStream.ReadByte() -ne 0x4d -or $inputStream.ReadByte() -ne 0x5a) { throw "安装载荷不是 Windows PE 程序。" }
  $inputStream.Position = 0
  New-Item -ItemType Directory -Path $payloadDir -Force | Out-Null
  $temporary = Join-Path $payloadDir "cliply.exe.gz.new"
  $outputStream = [System.IO.File]::Create($temporary)
  try {
    $gzipStream = [System.IO.Compression.GzipStream]::new($outputStream, [System.IO.Compression.CompressionMode]::Compress, $true)
    try { $inputStream.CopyTo($gzipStream) } finally { $gzipStream.Dispose() }
  } finally { $outputStream.Dispose() }
} finally { $inputStream.Dispose() }
# 先验证压缩后的内容，再替换同一目标目录中的旧载荷。
$archive = [System.IO.File]::OpenRead($temporary)
try {
  $decoded = [System.IO.Compression.GzipStream]::new($archive, [System.IO.Compression.CompressionMode]::Decompress)
  try {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try { $actual = ([BitConverter]::ToString($sha.ComputeHash($decoded))).Replace("-", "") } finally { $sha.Dispose() }
  } finally { $decoded.Dispose() }
} finally { $archive.Dispose() }
if ($actual -ne (Get-FileHash -LiteralPath $sourceExe -Algorithm SHA256).Hash) { throw "安装载荷校验失败，旧载荷已保留。" }
Move-Item -LiteralPath $temporary -Destination (Join-Path $payloadDir "cliply.exe.gz") -Force
Copy-Item -LiteralPath $sourceIcon -Destination (Join-Path $payloadDir "cliply.ico") -Force
Get-Item -LiteralPath (Join-Path $payloadDir "cliply.exe.gz") | Select-Object FullName, Length
