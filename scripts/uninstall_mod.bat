@echo off
setlocal
set "GAME_DIR=%~1"
if "%GAME_DIR%"=="" set "GAME_DIR=%~dp0.."
if not exist "%GAME_DIR%\CricketCaptain.exe" (
    if exist "%~dp0CricketCaptain.exe" (
        set "GAME_DIR=%~dp0"
    ) else (
        echo ERROR: Could not find CricketCaptain.exe in "%GAME_DIR%"
        echo Usage: uninstall_mod.bat "C:\Path\To\Cricket Captain 2026"
        pause
        exit /b 1
    )
)

if exist "%GAME_DIR%\SDL2_orig.dll" (
    del /f /q "%GAME_DIR%\SDL2.dll"
    ren "%GAME_DIR%\SDL2_orig.dll" "SDL2.dll"
    echo [OK] Restored original SDL2.dll.
) else (
    echo SDL2_orig.dll not found in "%GAME_DIR%"; nothing to restore.
)
pause
