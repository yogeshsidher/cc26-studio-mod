@echo off
setlocal enabledelayedexpansion
title CC26 Studio v2.0.0 - Plug & Play Installer

echo ============================================================
echo   CC26 Studio v2.0.0 - Plug ^& Play Mod Installer
echo ============================================================
echo.

set "SRC_DIR=%~dp0"
set "MOD_DLL="
if exist "%SRC_DIR%mod menu.dll" set "MOD_DLL=%SRC_DIR%mod menu.dll"
if not defined MOD_DLL if exist "%SRC_DIR%SDL2.dll" set "MOD_DLL=%SRC_DIR%SDL2.dll"
if not defined MOD_DLL if exist "%SRC_DIR%dist\SDL2.dll" set "MOD_DLL=%SRC_DIR%dist\SDL2.dll"

if not defined MOD_DLL (
    echo [ERROR] Could not find "mod menu.dll" next to this script.
    pause
    exit /b 1
)

set "GAME_DIR="
if exist "%SRC_DIR%CricketCaptain.exe" (
    set "GAME_DIR=%SRC_DIR%"
)

if not defined GAME_DIR (
    for %%P in (
        "C:\Program Files (x86)\Steam\steamapps\common\Cricket Captain 2026"
        "C:\Program Files\Steam\steamapps\common\Cricket Captain 2026"
        "D:\SteamLibrary\steamapps\common\Cricket Captain 2026"
        "E:\SteamLibrary\steamapps\common\Cricket Captain 2026"
        "D:\CC26"
    ) do (
        if not defined GAME_DIR if exist "%%~P\CricketCaptain.exe" set "GAME_DIR=%%~P\"
    )
)

if not defined GAME_DIR (
    echo CricketCaptain.exe was not found in the current folder.
    set /p "USER_DIR=Paste or drag your Cricket Captain 2026 folder path here and press Enter: "
    set "USER_DIR=!USER_DIR:"=!"
    if "!USER_DIR:~-1!" neq "\" set "USER_DIR=!USER_DIR!\"
    if exist "!USER_DIR!CricketCaptain.exe" (
        set "GAME_DIR=!USER_DIR!"
    ) else (
        echo [ERROR] CricketCaptain.exe not found in: "!USER_DIR!"
        pause
        exit /b 1
    )
)

echo Game folder: "%GAME_DIR%"

tasklist /FI "IMAGENAME eq CricketCaptain.exe" 2>nul | find /I "CricketCaptain.exe" >nul
if %errorlevel%==0 (
    echo.
    echo [ERROR] CricketCaptain.exe is currently running!
    echo Please close Cricket Captain 2026 and run "mod setup.cmd" again.
    pause
    exit /b 1
)

if not exist "%GAME_DIR%SDL2_orig.dll" (
    if exist "%GAME_DIR%SDL2.dll" (
        echo Renaming original SDL2.dll -^> SDL2_orig.dll ...
        ren "%GAME_DIR%SDL2.dll" "SDL2_orig.dll"
        if errorlevel 1 (
            echo [ERROR] Failed to rename SDL2.dll. Try running as Administrator.
            pause
            exit /b 1
        )
    ) else (
        echo [ERROR] Neither SDL2.dll nor SDL2_orig.dll found in "%GAME_DIR%".
        pause
        exit /b 1
    )
) else (
    echo Existing SDL2_orig.dll detected ^(keeping original backup untouched^).
)

echo Installing CC26 Studio SDL2.dll ...
copy /Y "%MOD_DLL%" "%GAME_DIR%SDL2.dll" >nul
if errorlevel 1 (
    echo [ERROR] Failed to copy SDL2.dll to "%GAME_DIR%". Try running as Administrator.
    pause
    exit /b 1
)

echo.
echo ============================================================
echo   SUCCESS! CC26 Studio v2.0.0 is installed.
echo   Launch Cricket Captain 2026 and press F2 in-game!
echo ============================================================
echo.
pause
