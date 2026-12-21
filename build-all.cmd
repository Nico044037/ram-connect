@echo off
setlocal EnableExtensions

rem Build the Windows GUI + Windows worker, then the Linux headless worker.
if not exist Cargo.toml (
  echo ERROR: Run this script from the repository root.
  exit /b 1
)

where cargo >nul 2>nul
if errorlevel 1 (
  echo ERROR: Rust/Cargo is not installed on Windows.
  echo Install Rust from https://rustup.rs and reopen CMD.
  exit /b 1
)

echo.
echo [1/2] Building Windows GUI and worker...
cargo build --release --bin ramconnect --bin ramconnect-node
if errorlevel 1 exit /b 1

echo.
echo [2/2] Building Linux headless worker...
where zig >nul 2>nul
if errorlevel 1 (
  echo ERROR: Zig is required for Windows-to-Linux cross-compilation.
  echo Install Zig for Windows, add zig.exe to PATH, and reopen CMD.
  exit /b 1
)

where cargo-zigbuild >nul 2>nul
if errorlevel 1 (
  echo Installing cargo-zigbuild...
  cargo install cargo-zigbuild
  if errorlevel 1 exit /b 1
)

rustup target add x86_64-unknown-linux-gnu
if errorlevel 1 exit /b 1

cargo zigbuild --release --bin ramconnect-node --target x86_64-unknown-linux-gnu
if errorlevel 1 exit /b 1

echo.
echo SUCCESS.
echo Windows GUI: target\release\ramconnect.exe
echo Windows worker: target\release\ramconnect-node.exe
echo Linux worker: target\x86_64-unknown-linux-gnu\release\ramconnect-node
exit /b 0
