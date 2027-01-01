param(
    [switch]$SkipFrontendBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path $cargoBin) { $env:Path = "$cargoBin;$env:Path" }

Set-Location $root

function Invoke-Step {
    param([string]$Name, [scriptblock]$Action)
    Write-Host ""
    Write-Host "==> $Name" -ForegroundColor Cyan
    & $Action
    if ($LASTEXITCODE -ne 0) { throw "$Name 失败（退出码 $LASTEXITCODE）" }
}

Invoke-Step "敏感文件检查" {
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'check-sensitive.ps1')
}

Invoke-Step "版本号一致性检查" {
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'check-version.ps1')
}

Invoke-Step "前端类型检查" { & npm run typecheck }
if (-not $SkipFrontendBuild) {
    Invoke-Step "前端构建" { & npm run build }
}

Invoke-Step "Rust 格式检查" { & cargo fmt --manifest-path src-tauri/Cargo.toml --check }
Invoke-Step "Rust Clippy" { & cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings }
Invoke-Step "Rust 单元测试" { & cargo test --manifest-path src-tauri/Cargo.toml }

Write-Host ""
Write-Host "全部验证通过。" -ForegroundColor Green
