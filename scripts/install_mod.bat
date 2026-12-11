@echo off
setlocal
set "GAME_DIR=%~1"
if "%GAME_DIR%"=="" set "GAME_DIR=%~dp0.."
if not exist "%GAME_DIR%\CricketCaptain.exe" (
    if exist "%~dp0CricketCaptain.exe" (
        set "GAME_DIR=%~dp0"
    ) else (
        echo ERROR: Could not find CricketCaptain.exe in "%GAME_DIR%"
        echo Usage: install_mod.bat "C:\Path\To\Cricket Captain 2026"
        pause
        exit /b 1
    )
)

set "MOD_DLL=%~dp0..\dist\SDL2.dll"
if not exist "%MOD_DLL%" set "MOD_DLL=%~dp0..\target\release\SDL2.dll"
if not exist "%MOD_DLL%" set "MOD_DLL=%~dp0SDL2.dll"
if not exist "%MOD_DLL%" (
    echo ERROR: Could not find compiled SDL2.dll in dist\ or target\release\
    pause
    exit /b 1
)

if not exist "%GAME_DIR%\SDL2_orig.dll" (
    if exist "%GAME_DIR%\SDL2.dll" (
        echo Backing up original SDL2.dll to SDL2_orig.dll...
        ren "%GAME_DIR%\SDL2.dll" "SDL2_orig.dll"
        if errorlevel 1 (
            echo ERROR: Failed to rename SDL2.dll. Make sure the game is closed.
            pause
            exit /b 1
        )
    ) else (
        echo ERROR: Neither SDL2.dll nor SDL2_orig.dll found in "%GAME_DIR%"
        pause
        exit /b 1
    )
)

copy /y "%MOD_DLL%" "%GAME_DIR%\SDL2.dll"
if errorlevel 1 (
    echo ERROR: Failed to copy SDL2.dll. Make sure CricketCaptain.exe is closed.
    pause
    exit /b 1
)

echo.
echo [OK] Installed CC26 Studio Mod!
echo Launch CricketCaptain.exe and press F2 to open or hide the menu.
pause
