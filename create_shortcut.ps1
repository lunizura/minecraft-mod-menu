# Create a Desktop shortcut for Minecraft Mod Menu (paths derived, not hardcoded).
$Desktop = [Environment]::GetFolderPath('Desktop')
$Proj = $PSScriptRoot
$WshShell = New-Object -ComObject WScript.Shell
$Shortcut = $WshShell.CreateShortcut((Join-Path $Desktop "Minecraft Mod Menu.lnk"))
$Shortcut.TargetPath = Join-Path $Desktop "Minecraft_Mod_Menu.exe"
$Shortcut.WorkingDirectory = $Proj
$Shortcut.IconLocation = (Join-Path $Proj "assets\icon.ico") + ",0"
$Shortcut.Save()
Write-Host "Shortcut created successfully on the Desktop."
