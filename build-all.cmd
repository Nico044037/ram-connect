@echo off
setlocal EnableExtensions

rem Build every RAM Connect binary for native Windows and Linux.
rem Linux is built through WSL (preferred) or Docker (fallback).

if not exist Cargo.toml (
  echo ERROR: Run this script from the RAM Connect repository root.
  exit /b 1
)

where cargo >nul 2>nul
if errorlevel 1 (
  echo ERROR: Rust/Cargo is not installed on Windows.
  echo Install it from https://rustup.rs and reopen this terminal.
  exit /b 1
)

echo.
echo [1/2] Building Windows release binaries...
set "CARGO_TARGET_DIR=%CD%\target\windows"
cargo build --release --bins
if errorlevel 1 (
  echo ERROR: Windows build failed.
  exit /b 1
)
echo Windows binaries: target\windows\release\

echo.
echo [2/2] Building Linux release binaries...

where wsl.exe >nul 2>nul
if not errorlevel 1 (
  for /f "delims=" %%I in ('wsl.exe wslpath -a "%CD%" 2^>nul') do set "WSL_ROOT=%%I"
  if defined WSL_ROOT (
    wsl.exe bash -lc "command -v cargo >/dev/null 2>&1"
    if not errorlevel 1 (
      wsl.exe bash -lc "cd '%WSL_ROOT%' && CARGO_TARGET_DIR='%WSL_ROOT%/target/linux' cargo build --release --bins"
      if errorlevel 1 (
        echo ERROR: Linux build failed inside WSL.
        exit /b 1
      )
      goto :success
    )
    echo WSL is installed but Cargo is missing in its Linux distribution.
  )
)

where docker >nul 2>nul
if not errorlevel 1 (
  echo WSL Rust toolchain unavailable; trying Docker rust image...
  docker run --rm -v "%CD%:/work" -w /work -e CARGO_TARGET_DIR=/work/target/linux rust:1-bookworm cargo build --release --bins
  if errorlevel 1 (
    echo ERROR: Linux Docker build failed.
    exit /b 1
  )
  goto :success
)

echo ERROR: A Linux build environment is required.
echo Install Rust inside WSL2, or install Docker Desktop and enable Linux containers.
exit /b 1

:success
echo.
echo SUCCESS: Windows and Linux release builds completed.
echo Windows: target\windows\release\
echo Linux:   target\linux\release\
echo.
echo Binaries include ramd.exe / ramconnect-gui.exe / contributor.exe / organizer.exe
echo and Linux ramd / ramconnect-gui / contributor / organizer.
exit /b 0
