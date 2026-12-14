@echo off
setlocal
title Gameshelf - Install Rust Toolchain (Windows)

echo ==================================================
echo   Gameshelf - Rust Toolchain Installer (Windows)
echo ==================================================
echo.
echo Note: Testers running Gameshelf.exe from GitHub Releases
echo do NOT need Rust installed. This script is only for
echo building Gameshelf from source.
echo.

where cargo >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    echo Rust and Cargo are already installed:
    rustc --version
    cargo --version
    echo.
    echo You can build Gameshelf from this folder with:
    echo   cargo build --release
    echo.
    pause
    exit /b 0
)

where winget >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    echo Installing Rustup via winget...
    winget install --id Rustlang.Rustup -e --source winget
    if %ERRORLEVEL% EQU 0 (
        echo.
        echo Rustup installed! Make sure "Desktop development with C++"
        echo is also installed via Visual Studio Build Tools:
        echo   https://visualstudio.microsoft.com/visual-cpp-build-tools/
        echo Then open a NEW terminal and run: cargo build --release
        echo.
        pause
        exit /b 0
    )
)

echo Opening official Rust installer download page in your browser...
start "" "https://win.rustup.rs/x86_64"
echo.
echo Run the downloaded rustup-init.exe and follow the prompts.
echo Also ensure Visual Studio Build Tools ("Desktop development with C++")
echo is installed: https://visualstudio.microsoft.com/visual-cpp-build-tools/
echo.
pause
