# Builds optimized release binaries for Minecraft Mod Menu, gzips the payloads,
# embeds them into Minecraft_Mod_Menu_Setup.exe, and writes dist/SHA256SUMS.txt.
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$PayloadDir = Join-Path $Root "crates\mc-installer\payload"
$DistDir = Join-Path $Root "dist"
New-Item -ItemType Directory -Force -Path $PayloadDir | Out-Null
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

function Compress-FileGzip([string]$InputPath, [string]$OutputPath) {
    $inStream = [System.IO.File]::OpenRead($InputPath)
    try {
        $outStream = [System.IO.File]::Create($OutputPath)
        try {
            $gzStream = New-Object System.IO.Compression.GZipStream($outStream, [System.IO.Compression.CompressionLevel]::Optimal)
            try {
                $inStream.CopyTo($gzStream)
            } finally {
                $gzStream.Dispose()
            }
        } finally {
            $outStream.Dispose()
        }
    } finally {
        $inStream.Dispose()
    }
}

Write-Host "[1/4] Building mc-gui and mc-cli (release)..." -ForegroundColor Cyan
cargo build --release -p mc-gui -p mc-cli
if ($LASTEXITCODE -ne 0) { throw "cargo build failed for mc-gui/mc-cli" }

$GuiExe = Join-Path $Root "target\release\Minecraft_Mod_Menu.exe"
$CliExe = Join-Path $Root "target\release\mc-cli.exe"

Write-Host "[2/4] Compressing payloads for one-click installer..." -ForegroundColor Cyan
Compress-FileGzip $GuiExe (Join-Path $PayloadDir "Minecraft_Mod_Menu.exe.gz")
Compress-FileGzip $CliExe (Join-Path $PayloadDir "mc-cli.exe.gz")

Write-Host "[3/4] Building self-contained Minecraft_Mod_Menu_Setup.exe..." -ForegroundColor Cyan
cargo build --release -p mc-installer --features bundled-payload
if ($LASTEXITCODE -ne 0) { throw "cargo build failed for mc-installer" }

$SetupExe = Join-Path $Root "target\release\Minecraft_Mod_Menu_Setup.exe"

Write-Host "[4/4] Packaging dist/ and SHA256SUMS.txt..." -ForegroundColor Cyan
Copy-Item -Force $GuiExe (Join-Path $DistDir "Minecraft_Mod_Menu.exe")
Copy-Item -Force $CliExe (Join-Path $DistDir "mc-cli.exe")
Copy-Item -Force $SetupExe (Join-Path $DistDir "Minecraft_Mod_Menu_Setup.exe")

$Artifacts = @(
    "Minecraft_Mod_Menu_Setup.exe",
    "Minecraft_Mod_Menu.exe",
    "mc-cli.exe"
)

$Lines = @()
Write-Host ""
Write-Host "Build Artifacts:" -ForegroundColor Green
foreach ($name in $Artifacts) {
    $full = Join-Path $DistDir $name
    $item = Get-Item $full
    $mb = [math]::Round($item.Length / 1MB, 2)
    $hash = (Get-FileHash -Algorithm SHA256 $full).Hash.ToLower()
    $Lines += "$hash  $name"
    Write-Host ("  {0,-32} {1,6:N2} MB  {2}" -f $name, $mb, $hash.Substring(0, 16))
}

Set-Content -Path (Join-Path $DistDir "SHA256SUMS.txt") -Value $Lines -Encoding UTF8
Write-Host ""
Write-Host "Done! Artifacts saved to $DistDir" -ForegroundColor Green
