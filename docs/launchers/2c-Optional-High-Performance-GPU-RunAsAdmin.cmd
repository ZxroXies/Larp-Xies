@echo off
setlocal
title Larp-Xies - Optional: set High Performance GPU in Windows Graphics (Run as Administrator)
set "LARP_ROOT=%~dp0"
if "%LARP_ROOT:~-1%"=="\" set "LARP_ROOT=%LARP_ROOT:~0,-1%"
set "LARP_EXE=%LARP_ROOT%\bin\larp.exe"
set "GAME_DIR_FILE=%LARP_ROOT%\game-dir.txt"

net session >nul 2>&1
if errorlevel 1 (
    echo ====================================================================
    echo  ERROR: Please right-click this file and choose:
    echo         "Run as administrator"
    echo ====================================================================
    echo.
    pause
    exit /b 1
)

echo ====================================================================
echo  OPTIONAL: Windows Graphics "High performance" GPU preference
echo ====================================================================
echo.
echo  Sets GpuPreference=2 (High performance) in Windows Graphics settings:
echo    %LARP_EXE%
if exist "%GAME_DIR_FILE%" (
    echo    (and game_scarlett_master.exe from game-dir.txt, if present)
)
echo.
echo    [1] Add High performance GPU preference
echo    [2] Remove GPU preference
echo    [3] Cancel
echo.
choice /c 123 /n /m "Press 1, 2 or 3: "
if errorlevel 3 exit /b 0
if errorlevel 2 (
    powershell -NoProfile -ExecutionPolicy Bypass -Command ^
        "$reg='HKCU:\Software\Microsoft\DirectX\UserGpuPreferences';" ^
        "if (Test-Path $reg) {" ^
        "  Remove-ItemProperty -Path $reg -Name '%LARP_EXE%' -ErrorAction SilentlyContinue;" ^
        "  if (Test-Path '%GAME_DIR_FILE%') {" ^
        "    $gd=(Get-Content '%GAME_DIR_FILE%' -TotalCount 1).Trim().Trim([char]0xFEFF).Trim('\"');" ^
        "    if ($gd) { Remove-ItemProperty -Path $reg -Name (Join-Path $gd 'game_scarlett_master.exe') -ErrorAction SilentlyContinue }" ^
        "  }" ^
        "}"
    echo Removed.
) else (
    powershell -NoProfile -ExecutionPolicy Bypass -Command ^
        "$reg='HKCU:\Software\Microsoft\DirectX\UserGpuPreferences';" ^
        "New-Item -Path $reg -Force | Out-Null;" ^
        "Set-ItemProperty -Path $reg -Name '%LARP_EXE%' -Value 'GpuPreference=2;' -Type String;" ^
        "if (Test-Path '%GAME_DIR_FILE%') {" ^
        "  $gd=(Get-Content '%GAME_DIR_FILE%' -TotalCount 1).Trim().Trim([char]0xFEFF).Trim('\"');" ^
        "  if ($gd) {" ^
        "    $gexe=Join-Path $gd 'game_scarlett_master.exe';" ^
        "    if (Test-Path $gexe) { Set-ItemProperty -Path $reg -Name $gexe -Value 'GpuPreference=2;' -Type String }" ^
        "  }" ^
        "}"
    echo Added High performance GPU preference.
)
echo.
pause
