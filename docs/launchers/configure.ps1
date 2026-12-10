# Names the game's folder (the one holding game_scarlett_master.exe) in game-dir.txt, in the package's
# folder. Started by configure.cmd.
#
#   configure.cmd                 opens folder picker (or asks for the folder)
#   configure.cmd -GameDir D:\Games\Game
param([string]$GameDir)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $PSScriptRoot
$file = Join-Path $here 'game-dir.txt'

if ([string]::IsNullOrWhiteSpace($GameDir)) {
    try {
        Add-Type -AssemblyName System.Windows.Forms
        $dlg = New-Object System.Windows.Forms.FolderBrowserDialog
        $dlg.Description = 'Select the folder of the game (the one with game_scarlett_master.exe)'
        $dlg.ShowNewFolderButton = $false
        if (Test-Path -LiteralPath $file) {
            $prev = (Get-Content -LiteralPath $file -TotalCount 1).Trim().Trim([char]0xFEFF).Trim('"')
            if ($prev -and (Test-Path -LiteralPath $prev -PathType Container)) {
                $dlg.SelectedPath = $prev
            }
        }
        if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
            $GameDir = $dlg.SelectedPath
        }
    } catch {
        $GameDir = $null
    }
}

if ([string]::IsNullOrWhiteSpace($GameDir)) {
    $GameDir = Read-Host 'Folder of the game (the one with game_scarlett_master.exe)'
}

$GameDir = $GameDir.Trim().Trim([char]0xFEFF).Trim('"')
if ([string]::IsNullOrWhiteSpace($GameDir) -or -not (Test-Path -LiteralPath (Join-Path $GameDir 'game_scarlett_master.exe') -PathType Leaf)) {
    throw "no game_scarlett_master.exe in $GameDir"
}
$GameDir = (Resolve-Path -LiteralPath $GameDir).Path

[System.IO.File]::WriteAllText($file, $GameDir + [Environment]::NewLine, [System.Text.UTF8Encoding]::new($false))
Write-Host "game folder: $GameDir"
Write-Host 'now start series-x.cmd or series-s.cmd'
