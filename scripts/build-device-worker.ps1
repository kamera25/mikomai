#!/usr/bin/env pwsh
$ErrorActionPreference = "Stop"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Python = if ($env:MIKOMAI_BUILD_PYTHON) { $env:MIKOMAI_BUILD_PYTHON } else { Join-Path $Root "venv\Scripts\python.exe" }
if (-not (Test-Path $Python)) {
    $Python = "python"
}
$env:PYINSTALLER_CONFIG_DIR = Join-Path $Root "target\device-worker-cache"
$OutDir = if ($env:MIKOMAI_WORKER_DIST_DIR) { $env:MIKOMAI_WORKER_DIST_DIR } else { Join-Path $Root "target\debug" }
$CleanArgs = @()
if ($env:MIKOMAI_WORKER_CLEAN -eq "1") {
    $CleanArgs += "--clean"
}
& $Python -m PyInstaller --noconfirm @CleanArgs `
    --distpath $OutDir `
    --workpath (Join-Path $Root "target\device-worker-build") `
    (Join-Path $Root "workers\device-worker\worker.spec")
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}
Write-Host "Built device worker in $OutDir\mikomai-device-worker-windows-x64.exe"
