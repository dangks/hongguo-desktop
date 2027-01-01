$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$pkg = Get-Content (Join-Path $root 'package.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$pkgVersion = $pkg.version

$conf = Get-Content (Join-Path $root 'src-tauri\tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$confVersion = $conf.version

$cargo = Get-Content (Join-Path $root 'src-tauri\Cargo.toml') -Raw -Encoding UTF8
$cargoMatch = [regex]::Match($cargo, '(?m)^version\s*=\s*"([^"]+)"')
$cargoVersion = if ($cargoMatch.Success) { $cargoMatch.Groups[1].Value } else { '' }

$lockPath = Join-Path $root 'src-tauri\Cargo.lock'
$lockVersion = ''
if (Test-Path $lockPath) {
    $lock = Get-Content $lockPath -Raw -Encoding UTF8
    $m = [regex]::Match($lock, '(?ms)name = "hongguo-desktop"\r?\nversion = "([^"]+)"')
    if ($m.Success) { $lockVersion = $m.Groups[1].Value }
}

$readme = Get-Content (Join-Path $root 'README.md') -Raw -Encoding UTF8
$readmeMatch = [regex]::Match($readme, '版本：\*\*([0-9]+\.[0-9]+\.[0-9]+)\*\*')
$readmeVersion = if ($readmeMatch.Success) { $readmeMatch.Groups[1].Value } else { '' }

$problems = @()
if ($pkgVersion -ne $confVersion) { $problems += "package.json=$pkgVersion != tauri.conf.json=$confVersion" }
if ($pkgVersion -ne $cargoVersion) { $problems += "package.json=$pkgVersion != Cargo.toml=$cargoVersion" }
if ($lockVersion -and $pkgVersion -ne $lockVersion) { $problems += "package.json=$pkgVersion != Cargo.lock=$lockVersion" }
if ($pkgVersion -ne $readmeVersion) { $problems += "package.json=$pkgVersion != README.md=$readmeVersion" }

if ($problems.Count -gt 0) {
    Write-Host "版本号不一致：" -ForegroundColor Red
    $problems | ForEach-Object { Write-Host " - $_" -ForegroundColor Red }
    exit 1
}

Write-Host "版本号一致：$pkgVersion" -ForegroundColor Green
