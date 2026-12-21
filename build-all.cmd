@echo off
setlocal EnableExtensions

rem Build only the Linux headless worker.
if not exist Cargo.toml (
  echo ERROR: Run this script from the repository root.
  exit /b 1
)

set "WSL_ROOT="
where wsl.exe >nul 2>nul
if not errorlevel 1 (
  for /f "delims=" %%I in ('wsl.exe wslpath -a "%CD%" 2^>nul') do set "WSL_ROOT=%%I"
  if defined WSL_ROOT (
    wsl.exe bash -lc "command -v cargo >/dev/null 2>&1"
    if not errorlevel 1 (
      echo Building Linux worker with WSL2...
      wsl.exe bash -lc "cd '%WSL_ROOT%' && cargo build --release --bin ramconnect-node"
      if errorlevel 1 exit /b 1
      goto :success
    )
    echo WSL is installed but Cargo is missing in its Linux distribution.
  )
)

where docker >nul 2>nul
if not errorlevel 1 (
  echo Building Linux worker with Docker...
  docker run --rm -v "%CD%:/work" -w /work rust:1-bookworm cargo build --release --bin ramconnect-node
  if errorlevel 1 exit /b 1
  goto :success
)

echo ERROR: Install Rust inside WSL2 or start Docker Desktop with Linux containers.
exit /b 1

:success
echo.
echo SUCCESS: Linux worker built at target\release\ramconnect-node
exit /b 0
