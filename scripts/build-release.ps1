[CmdletBinding()]
param(
    [string]$Target = "x86_64-pc-windows-msvc"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw "cargo fmt falhou." }

    cargo check --target $Target
    if ($LASTEXITCODE -ne 0) { throw "cargo check falhou." }

    cargo build --release --target $Target
    if ($LASTEXITCODE -ne 0) { throw "cargo build falhou." }

    $exe = Join-Path $root "target\$Target\release\launcher-gojo.exe"
    if (-not (Test-Path $exe)) { throw "Executável não foi criado: $exe" }

    $dist = Join-Path $root "dist"
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    Copy-Item $exe (Join-Path $dist "Launcher-Gojo.exe") -Force
    Write-Host "Build concluído: $dist\Launcher-Gojo.exe" -ForegroundColor Green
} finally {
    Pop-Location
}
