# The definition of "green" (AGENTS.md): run before merging. .github/workflows/ci.yml mirrors it (manual runs only).
#   scripts/check.ps1              # everything except the installer
#   scripts/check.ps1 -Installer   # also build the Windows installer (tauri build --bundles nsis)
#   scripts/check.ps1 -E2E         # also open every screen of the real app; needs tauri-driver
#                                  # and msedgedriver on PATH
# Keep this list in step with ci.yml and scripts/check.sh.
param([switch]$Installer, [switch]$E2E)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

function Invoke-Step {
    param([string]$Exe, [string[]]$Arguments)
    Write-Host "`n==> $Exe $($Arguments -join ' ')"
    & $Exe @Arguments
    if ($LASTEXITCODE -ne 0) { throw "failed ($LASTEXITCODE): $Exe $($Arguments -join ' ')" }
}

# No licensed data in git (tracked files and the index).
$pattern = '(^|/)(target|\.cache|node_modules|stl-hackathon-2026-grid-starter)/|^ui/dist/|\.(zst|jsonl|parquet|sqlite|duckdb|data|mp4|mkv|webm)$|\.scrim[^/]*\.json$'
$bad = git ls-files | Where-Object { $_ -match $pattern }
if ($bad) { throw ("Licensed data, caches, videos or scrims are tracked:`n  " + ($bad -join "`n  ")) }
Invoke-Step powershell @('-NoProfile', '-File', 'scripts/check-no-data.ps1')

# Frontend: tauri::generate_context! embeds ui/dist, so build it before any cargo step.
Invoke-Step npm @('--prefix', 'ui', 'ci')
Invoke-Step npm @('--prefix', 'ui', 'run', 'build')
Invoke-Step npm @('--prefix', 'ui', 'run', 'check')
Invoke-Step npm @('--prefix', 'ui', 'test')

# Rust.
Invoke-Step cargo @('fmt', '--all', '--check')
Invoke-Step cargo @('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings')
Invoke-Step cargo @('clippy', '--workspace', '--all-targets', '--all-features', '--', '-D', 'warnings')
Invoke-Step cargo @('test', '--workspace')
Invoke-Step cargo @('test', '-p', 'core-model', '--features', 'specta')

# Web version: the page builds, and the compiled program plays a draft on invented games.
Invoke-Step rustup @('target', 'add', 'wasm32-unknown-unknown')
Invoke-Step cargo @('build', '-p', 'web', '--target', 'wasm32-unknown-unknown')
Invoke-Step cargo @('run', '-p', 'web', '--example', 'sample', '--', 'target/web-sample.data')
Invoke-Step npm @('--prefix', 'ui', 'run', 'test:web')

if ($E2E) {
    Invoke-Step npm @('--prefix', 'e2e', 'ci')
    Invoke-Step npm @('--prefix', 'e2e', 'test')
}
if ($Installer) {
    Invoke-Step 'ui/node_modules/.bin/tauri.cmd' @('build', '--bundles', 'nsis')
}
Write-Host "`nGreen: all checks passed."
