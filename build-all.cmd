@echo off
setlocal EnableExtensions

rem Cross-compile the Linux x86_64 headless worker from native Windows.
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
  echo ERROR: Zig is required for Windows-to-Linux cross-linking.
  echo Install Zig and add zig.exe to PATH, then reopen this terminal.
  exit /b 1
)

where cargo-zigbuild >nul 2>nul
if errorlevel 1 (
  echo Installing cargo-zigbuild...
  cargo install cargo-zigbuild
  if errorlevel 1 exit /b 1
)

echo Adding Linux target...
rustup target add x86_64-unknown-linux-gnu
if errorlevel 1 exit /b 1

echo.
echo Cross-compiling Linux headless worker from Windows...
cargo zigbuild --release --bin ramconnect-node --target x86_64-unknown-linux-gnu
if errorlevel 1 exit /b 1

echo.
echo SUCCESS: Linux binary created at:
echo target\x86_64-unknown-linux-gnu\release\ramconnect-node
exit /b 0
