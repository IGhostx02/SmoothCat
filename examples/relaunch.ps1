# Rebuilds, restarts the app from target\release, opens its window and screenshots it to measure\ui.png.
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Set-Location "$PSScriptRoot\.."
# single-instance app: the installed copy would otherwise answer the launch below
Get-Process smoothcat -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 1200
cmd /c "cargo build --release 2>&1" | Select-String "^(warning|error)|Finished"
Start-Process target\release\smoothcat.exe; Start-Sleep 3
Start-Process target\release\smoothcat.exe; Start-Sleep 2  # a second launch brings the window forward
& "$PSScriptRoot\capture_ui.ps1"

