param(
    [switch]$NoBundle
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path $cargoBin) { $env:Path = "$cargoBin;$env:Path" }

Set-Location $root

& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'verify.ps1')
if ($LASTEXITCODE -ne 0) { throw "验证未通过，终止打包" }

$pkg = Get-Content (Join-Path $root 'package.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$version = $pkg.version
$outDir = Join-Path $root "release\v$version"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

if ($NoBundle) {
    & npm run build:portable
} else {
    & npm run tauri:build
}
if ($LASTEXITCODE -ne 0) { throw "Tauri 构建失败" }

$candidates = @()
$exe = Join-Path $root 'src-tauri\target\release\hongguo-desktop.exe'
if (Test-Path $exe) { $candidates += $exe }
$bundleDir = Join-Path $root 'src-tauri\target\release\bundle'
if (Test-Path $bundleDir) {
    $candidates += Get-ChildItem $bundleDir -Recurse -File -Include *.exe, *.msi | Where-Object { $_.Name -like "*$version*" } | ForEach-Object { $_.FullName }
}

if ($candidates.Count -eq 0) { throw "未找到构建产物" }

foreach ($file in $candidates) {
    $name = [System.IO.Path]::GetFileName($file)
    $dest = Join-Path $outDir $name
    Copy-Item -LiteralPath $file -Destination $dest -Force
    Write-Host "已输出：$dest" -ForegroundColor Green
}
