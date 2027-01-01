$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
    Write-Host "未找到 git，无法检查敏感文件。" -ForegroundColor Red
    exit 1
}

function Test-SensitivePath {
    param([string]$Path)

    $normalized = $Path -replace '\\', '/'
    $segments = @($normalized.Split('/') | Where-Object { $_ -ne '' })
    if ($segments.Count -eq 0) { return $false }

    $name = $segments[$segments.Count - 1]
    if ($name -ieq 'anonymous.json' -or $name -ieq '.window-state.json') { return $true }
    if ($name -like 'account-session.bin*') { return $true }

    $lower = $name.ToLowerInvariant()
    foreach ($ext in @('.db', '.db-shm', '.db-wal', '.log')) {
        if ($lower.EndsWith($ext)) { return $true }
    }

    for ($i = 0; $i -lt $segments.Count - 1; $i++) {
        if ($segments[$i] -ieq 'stream-cache' -or $segments[$i] -ieq '.data') { return $true }
    }

    return $false
}

$tracked = @(& git -c core.quotepath=false ls-files)
if ($LASTEXITCODE -ne 0) {
    Write-Host "读取已跟踪文件失败。" -ForegroundColor Red
    exit 1
}

$staged = @(& git -c core.quotepath=false diff --cached --name-only --diff-filter=ACMR)
if ($LASTEXITCODE -ne 0) {
    Write-Host "读取已暂存文件失败。" -ForegroundColor Red
    exit 1
}

$seen = New-Object 'System.Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
$offenders = @()
foreach ($path in @($tracked + $staged)) {
    if ([string]::IsNullOrWhiteSpace($path)) { continue }
    if (-not $seen.Add($path)) { continue }
    if (Test-SensitivePath $path) { $offenders += $path }
}

if ($offenders.Count -gt 0) {
    Write-Host "发现可能包含本地登录信息或运行数据的文件，禁止提交：" -ForegroundColor Red
    $offenders | ForEach-Object { Write-Host " - $_" -ForegroundColor Red }
    exit 1
}

Write-Host "未发现敏感本地数据文件。" -ForegroundColor Green
