<div align="center">

# RAM Connect

**Application-managed shared RAM pools over a private LAN, implemented in Rust.**

</div>

## Architecture

RAM Connect supports a Windows control GUI with headless workers on Linux or Windows:

- **Windows control PC:** Run `ramconnect.exe`. It provides the desktop GUI and runs a worker locally.
- **Windows workers:** Run `ramconnect-node.exe`.
- **Arch Linux workers:** Run the Linux `ramconnect-node` binary.

## Build on Windows

Install stable Rust from https://rustup.rs and Zig for Windows. Add `zig.exe` to PATH, then reopen CMD in the repository root.

### Build everything

Run:

```cmd
build-all.cmd
```

This builds the Windows GUI, Windows worker, and Linux headless worker.

Outputs:

```
target/release/ramconnect.exe
target/release/ramconnect-node.exe
target/x86_64-unknown-linux-gnu/release/ramconnect-node
```

### Build Linux only

Run:

```cmd
build-linux.cmd
```

This cross-compiles only the Linux headless worker. It does not build the Windows GUI or Windows worker.

Output:

```
target/x86_64-unknown-linux-gnu/release/ramconnect-node
```

Both scripts compile on Windows. The Linux output is an x86_64 Linux executable using the GNU ABI; it is not a Windows executable. The Linux build uses `cargo-zigbuild`, which the scripts install if it is missing, plus Zig.

## Run

On the Windows control PC:

```cmd
target\release\ramconnect.exe
```

On an additional Windows worker:

```cmd
target\release\ramconnect-node.exe
```

On each Arch Linux worker, copy the Linux binary and run:

```bash
chmod +x ./ramconnect-node
./ramconnect-node
```

You can also build directly on Arch Linux:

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
