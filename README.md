<div align="center">

# RAM Connect

**Application-managed shared RAM pools over a private LAN, implemented in Rust.**

</div>

## Architecture

RAM Connect can use a Windows control GUI with headless workers on Linux or Windows. The current release build produces **only the Linux headless worker**.

- **Arch Linux workers:** Run the Linux `ramconnect-node` binary.
- **Windows GUI and Windows workers:** Their source remains in the repository, but they are not compiled or published by the current build workflow.

## Cross-compile Linux from Windows

This builds the Linux executable directly on Windows. It does not use WSL or Docker.

1. Install stable Rust from https://rustup.rs.
2. Install Zig for Windows and add `zig.exe` to your PATH.
3. Open a new CMD window in the repository root.
4. Run:

```cmd
build-all.cmd
```

The script installs `cargo-zigbuild` if needed, adds the Rust Linux target, and cross-compiles only the headless Linux worker.

Output:

```
target\x86_64-unknown-linux-gnu\release\ramconnect-node
```

Copy that binary to the Arch Linux machine and run:

```bash
chmod +x ./ramconnect-node
./ramconnect-node
```

The output targets x86_64 Linux using the GNU ABI. The build host is Windows; the resulting executable is for Linux, not Windows.

## Build directly on Arch Linux

Alternatively, install Rust on Arch and run:

```bash
cargo build --release --bin ramconnect-node
```

## Network

Allow RAM Connect through the private-network firewall on each worker. TCP API traffic and UDP discovery both use port **8765**. Set `RAMCONNECT_PORT` to change the shared port on every machine. Set `RAMCONNECT_MAX_POOL_BYTES` to override the default pool quota (70% of available RAM at worker startup).

## What this does — and does not do

This is **application-managed remote memory**, not merged physical RAM or system paging. Programs must explicitly use the HTTP API / Rust SDK. Network RAM has much higher latency than local RAM. Individual allocations are capped at 256 MiB; larger regions are composed of segments.

## Security

The API is unauthenticated by design and trusts the private LAN. Any device on that LAN can access RAM Connect services. Use only a trusted private network; never run it on public/guest Wi-Fi and **never port-forward port 8765 to the internet**.

## Limitations

- Allocations are volatile and lost when the service exits.
- Disabling a node prevents new allocations but does not migrate existing ones.
- Disconnected node allocations become unavailable.
- No replication, persistence, crash recovery, or system paging.
- Validate on real multi-PC hardware before production use.

## API

See [docs/REMOTE_MEMORY_API.md](docs/REMOTE_MEMORY_API.md) for endpoints and SDK usage.

## License

GNU Affero General Public License v3.0. See [LICENSE](LICENSE).
