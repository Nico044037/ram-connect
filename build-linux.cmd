@echo off
setlocal EnableExtensions

rem Build ONLY the Linux headless worker from Windows.
if not exist Cargo.toml (
  echo ERROR: Run this script from the repository root.
  exit /b 1
)

where cargo >nul 2>nul
if errorlevel 1 (
  echo ERROR: Rust/Cargo is not installed. Install Rust from https://rustup.rs
  exit /b 1
)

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

echo.
echo Building ONLY the Linux worker...
cargo zigbuild --release --bin ramconnect-node --target x86_64-unknown-linux-gnu
if errorlevel 1 exit /b 1

echo.
echo SUCCESS: Linux binary:
echo target\x86_64-unknown-linux-gnu\release\ramconnect-node
exit /b 0
