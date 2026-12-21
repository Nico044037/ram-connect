@echo off
setlocal EnableExtensions

rem Build the Windows control GUI + Windows worker, then the Linux headless worker.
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
echo [1/2] Building Windows GUI and worker...
set "CARGO_TARGET_DIR=%CD%\target\windows"
cargo build --release --bin ramconnect --bin ramconnect-node
if errorlevel 1 exit /b 1
echo Windows outputs: target\windows\release\ramconnect.exe and ramconnect-node.exe

echo.
echo [2/2] Building Linux headless worker...
set "WSL_ROOT="
where wsl.exe >nul 2>nul
if not errorlevel 1 (
  for /f "delims=" %%I in ('wsl.exe wslpath -a "%CD%" 2^>nul') do set "WSL_ROOT=%%I"
  if defined WSL_ROOT (
    wsl.exe bash -lc "command -v cargo >/dev/null 2>&1"
    if not errorlevel 1 (
      wsl.exe bash -lc "cd '%WSL_ROOT%' && CARGO_TARGET_DIR='%WSL_ROOT%/target/linux' cargo build --release --bin ramconnect-node"
      if errorlevel 1 exit /b 1
      goto :success
    )
    echo WSL is installed but Cargo is missing in its Linux distribution.
  )
)
where docker >nul 2>nul
if not errorlevel 1 (
  docker run --rm -v "%CD%:/work" -w /work -e CARGO_TARGET_DIR=/work/target/linux rust:1-bookworm cargo build --release --bin ramconnect-node
  if errorlevel 1 exit /b 1
  goto :success
)
echo ERROR: Install Rust inside WSL2 or start Docker Desktop with Linux containers.
exit /b 1

:success
echo.
echo SUCCESS.
echo Windows control GUI + worker: target\windows\release\
echo Linux headless worker only: target\linux\release\
exit /b 0
