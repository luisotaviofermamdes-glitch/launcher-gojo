[CmdletBinding()]
param(
    [switch]$InstallVcRuntime,
    [switch]$OpenMinecraftDownload
)

$ErrorActionPreference = "Stop"

function Test-VcRuntime {
    $keys = @(
        "HKLM:\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64",
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\VisualStudio\14.0\VC\Runtimes\x64"
    )
    foreach ($key in $keys) {
        if (Test-Path $key) {
            $runtime = Get-ItemProperty -Path $key -ErrorAction SilentlyContinue
            if ($runtime.Installed -eq 1) { return $true }
        }
    }
    return $false
}

Write-Host "=== Launcher Gojo - preparação do Windows ===" -ForegroundColor Cyan

if (Test-VcRuntime) {
    Write-Host "[OK] Microsoft Visual C++ Redistributable x64 instalado." -ForegroundColor Green
} else {
    Write-Host "[AVISO] Microsoft Visual C++ Redistributable x64 não encontrado." -ForegroundColor Yellow
    if ($InstallVcRuntime) {
        $installer = Join-Path $env:TEMP "vc_redist.x64.exe"
        Invoke-WebRequest "https://aka.ms/vc14/vc_redist.x64.exe" -OutFile $installer
        $process = Start-Process -FilePath $installer -ArgumentList "/install","/passive","/norestart" -Wait -PassThru
        if ($process.ExitCode -notin @(0, 1638, 3010)) {
            throw "Instalação do Visual C++ falhou. Código: $($process.ExitCode)"
        }
        Write-Host "[OK] Instalador do Visual C++ terminou." -ForegroundColor Green
    } else {
        Write-Host "Para instalar automaticamente, executa: .\scripts\setup-windows.ps1 -InstallVcRuntime"
        Write-Host "Download oficial: https://aka.ms/vc14/vc_redist.x64.exe"
    }
}

$java = Get-Command java.exe -ErrorAction SilentlyContinue
if ($java) {
    Write-Host "[OK] Java encontrado: $($java.Source)" -ForegroundColor Green
    & java.exe -version
} else {
    Write-Host "[INFO] Java não está no PATH. O launcher oficial pode gerir o runtime do Minecraft." -ForegroundColor Yellow
}

$launcherPaths = @(
    "$env:ProgramFiles(x86)\Minecraft Launcher\MinecraftLauncher.exe",
    "$env:ProgramFiles\Minecraft Launcher\MinecraftLauncher.exe",
    "$env:LOCALAPPDATA\Programs\Minecraft Launcher\MinecraftLauncher.exe"
)
$launcher = $launcherPaths | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($launcher) {
    Write-Host "[OK] Minecraft Launcher encontrado: $launcher" -ForegroundColor Green
} else {
    $startApp = Get-StartApps | Where-Object { $_.Name -match "Minecraft.*Launcher|Launcher.*Minecraft" } | Select-Object -First 1
    if ($startApp) {
        Write-Host "[OK] Atalho do Minecraft Launcher encontrado no menu Iniciar." -ForegroundColor Green
    } else {
        Write-Host "[AVISO] Minecraft Launcher não encontrado." -ForegroundColor Yellow
    }
}

if ($OpenMinecraftDownload) {
    Start-Process "https://www.minecraft.net/download"
}
