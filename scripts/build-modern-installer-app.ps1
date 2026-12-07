param([switch]$SkipAppBuild)
$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($env:CLIPLY_INSTALLER_TEST_MANIFEST -eq "1") {
  throw "发布构建不能使用测试 manifest，请清除 CLIPLY_INSTALLER_TEST_MANIFEST。"
}
Push-Location $repoRoot
try {
  if (-not $SkipAppBuild) {
    cargo build --manifest-path src-tauri/Cargo.toml --release --locked
    if ($LASTEXITCODE -ne 0) { throw "Cliply 原生程序构建失败：$LASTEXITCODE" }
  }
  & (Join-Path $PSScriptRoot "prepare-modern-installer-payload.ps1")
  cargo build --manifest-path apps/cliply-installer/src-tauri/Cargo.toml --release --locked
  if ($LASTEXITCODE -ne 0) { throw "CPUI 安装器构建失败：$LASTEXITCODE" }
  Get-Item -LiteralPath "apps/cliply-installer/src-tauri/target/release/cliply-modern-installer.exe" |
    Select-Object FullName, Length, LastWriteTime
} finally {
  Pop-Location
}
