# One-line Windows installer for Minecraft Mod Menu (Rust Native).
# Usage:
#   irm https://raw.githubusercontent.com/lunizura/minecraft-mod-menu/main/install.ps1 | iex
#
# Optional flags when run as a script file:
#   .\install.ps1 -NoDesktop
#   .\install.ps1 -Uninstall

param(
    [switch]$NoDesktop,
    [switch]$Uninstall
)

$ErrorActionPreference = "Stop"
$Repo = "lunizura/minecraft-mod-menu"
$InstallDir = Join-Path $env:LOCALAPPDATA "MinecraftModMenu"

if ($Uninstall) {
    $Uninstaller = Join-Path $InstallDir "uninstall.exe"
    if (Test-Path $Uninstaller) {
        Write-Host "Uninstalling Minecraft Mod Menu..." -ForegroundColor Yellow
        $proc = Start-Process -FilePath $Uninstaller -ArgumentList "--uninstall", "--silent" -Wait -PassThru
        if ($proc.ExitCode -ne 0) {
            throw "Uninstaller exited with code $($proc.ExitCode)"
        }
        Write-Host "Uninstalled successfully. Your Minecraft worlds and backups were not touched." -ForegroundColor Green
    } else {
        Write-Host "Minecraft Mod Menu is not installed at $InstallDir." -ForegroundColor Yellow
    }
    return
}

Write-Host "Fetching latest release from github.com/$Repo..." -ForegroundColor Cyan
$Headers = @{ "User-Agent" = "minecraft-mod-menu-installer" }
$Release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers $Headers
$Asset = $Release.assets | Where-Object { $_.name -eq "Minecraft_Mod_Menu_Setup.exe" } | Select-Object -First 1
if (-not $Asset) {
    throw "Could not find Minecraft_Mod_Menu_Setup.exe in release $($Release.tag_name)."
}

$TempSetup = Join-Path $env:TEMP ("Minecraft_Mod_Menu_Setup_" + [guid]::NewGuid().ToString("N") + ".exe")
try {
    Write-Host "Downloading $($Release.tag_name) ($($Asset.name))..." -ForegroundColor Cyan
    Invoke-WebRequest -Uri $Asset.browser_download_url -OutFile $TempSetup -Headers $Headers -UseBasicParsing

    $SetupArgs = @("--silent")
    if ($NoDesktop) { $SetupArgs += "--no-desktop" }

    Write-Host "Installing to $InstallDir..." -ForegroundColor Cyan
    $proc = Start-Process -FilePath $TempSetup -ArgumentList $SetupArgs -Wait -PassThru
    if ($proc.ExitCode -ne 0) {
        throw "Installer exited with code $($proc.ExitCode)"
    }
} finally {
    if (Test-Path $TempSetup) {
        Remove-Item -Force $TempSetup -ErrorAction SilentlyContinue
    }
}

Write-Host ""
Write-Host "Minecraft Mod Menu $($Release.tag_name) installed!" -ForegroundColor Green
Write-Host "  GUI:  Start Menu / Desktop shortcut 'Minecraft Mod Menu'"
Write-Host "  CLI:  Open a new terminal and run: mc-cli scan"
Write-Host "  Dir:  $InstallDir"
