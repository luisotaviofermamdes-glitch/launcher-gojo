# Verifica o Microsoft Visual C++ Redistributable 2015-2022.
# Não descarrega DLLs avulsas nem instala software sem consentimento.
$ErrorActionPreference = "Stop"

$keys = @(
  "HKLM:\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64",
  "HKLM:\SOFTWARE\WOW6432Node\Microsoft\VisualStudio\14.0\VC\Runtimes\x64"
)

$installed = $false
foreach ($key in $keys) {
  if (Test-Path $key) {
    $value = Get-ItemProperty -Path $key -ErrorAction SilentlyContinue
    if ($value.Installed -eq 1) { $installed = $true }
  }
}

if ($installed) {
  Write-Host "Microsoft Visual C++ Redistributable x64 encontrado." -ForegroundColor Green
  exit 0
}

Write-Host "Microsoft Visual C++ Redistributable x64 não encontrado." -ForegroundColor Yellow
Write-Host "Abre o instalador oficial da Microsoft:"
Write-Host "https://aka.ms/vc14/vc_redist.x64.exe"
exit 1
