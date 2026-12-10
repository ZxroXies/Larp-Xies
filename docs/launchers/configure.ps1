param([string]$GameDir)
$ErrorActionPreference = 'Stop'

$bin = $PSScriptRoot
$here = Split-Path -Parent $bin
$outFile = Join-Path $here 'game-dir.txt'

if ([string]::IsNullOrWhiteSpace($GameDir)) {
    try {
        Add-Type -AssemblyName System.Windows.Forms
        $dlg = New-Object System.Windows.Forms.FolderBrowserDialog
        $dlg.Description = 'Select your GTA VI folder (containing game_scarlett_master.exe)'
        $dlg.ShowNewFolderButton = $false
        if (Test-Path -LiteralPath $outFile) {
            $prev = (Get-Content -LiteralPath $outFile -TotalCount 1).Trim().Trim([char]0xFEFF).Trim('"')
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
    $GameDir = Read-Host 'Enter path to your game folder (containing game_scarlett_master.exe)'
}

$GameDir = $GameDir.Trim().Trim([char]0xFEFF).Trim('"')
if ([string]::IsNullOrWhiteSpace($GameDir)) {
    throw 'No folder selected.'
}

$exe = Join-Path $GameDir 'game_scarlett_master.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "game_scarlett_master.exe not found in: $GameDir"
}

$resolved = (Resolve-Path -LiteralPath $GameDir).Path
[System.IO.File]::WriteAllText($outFile, $resolved + [Environment]::NewLine, [System.Text.UTF8Encoding]::new($false))
Write-Host "Saved game folder to ${outFile}:"
Write-Host "  $resolved"
