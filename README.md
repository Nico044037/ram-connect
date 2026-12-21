<div align="center">

# RAM Connect

**Application-managed shared RAM pools over a private LAN, implemented in Rust.**

</div>

## Architecture

RAM Connect uses one Windows control PC and any number of headless worker PCs:

- **Windows control PC:** Run `ramconnect.exe`. This is the only supported desktop GUI. It also runs a RAM worker on the Windows PC itself, discovers the other workers, and manages allocations across the network.
- **Windows workers:** Run `ramconnect-node.exe`.
- **Arch Linux workers:** Run the Linux `ramconnect-node` binary. No desktop environment or GUI is required on worker PCs.

The GUI does not need to run on Arch Linux. Workers can be a mixture of Windows and Arch Linux, as long as they are connected to the same trusted private LAN. Start the GUI on the Windows control PC and the headless worker on each additional PC. Newly started workers are discovered automatically.

## Build

Install stable Rust, then run from the repository root on Windows:

```cmd
build-all.cmd
```

The script builds:

- Windows: `target\windows\release\ramconnect.exe` and `ramconnect-node.exe`
- Linux: `target\linux\release\ramconnect-node` only

Linux builds use WSL2 with Rust installed in the WSL distribution, or Docker Desktop with Linux containers enabled. The Linux GUI binary is intentionally not built; the GUI belongs on the Windows control PC.

## Run

On the Windows control PC:

```cmd
target\windows\release\ramconnect.exe
```

On each additional Windows PC:

```cmd
target\windows\release\ramconnect-node.exe
```

On each Arch Linux PC, copy the Linux worker binary and run:

```bash
chmod +x ./ramconnect-node
./ramconnect-node
```

On Arch Linux, build the worker directly from the repository with:

```bash
cargo build --release --bin ramconnect-node
```

Allow RAM Connect through the private-network firewall on each worker. TCP API traffic and UDP discovery both use port **8765**. Set `RAMCONNECT_PORT` to change the shared port on every machine. Set `RAMCONNECT_MAX_POOL_BYTES` to override the default pool quota (70% of available RAM at worker startup).

## What this does — and does not do

This is **application-managed remote memory**, not merged physical RAM or system paging. Programs must explicitly use the HTTP API / Rust SDK. Network RAM has much higher latency than local RAM. Individual allocations are capped at 256 MiB; larger regions are composed of segments.

The Windows GUI discovers workers directly over LAN broadcast and queries their APIs. The GUI process also hosts the Windows control PC's own RAM service. There is no central server: the control PC communicates directly with each worker.

## Security

The API is unauthenticated by design and trusts the private LAN. Any device on that LAN can access RAM Connect services. Use only a trusted private network; never run it on public/guest Wi-Fi and **never port-forward port 8765 to the internet**.

## Limitations

- Allocations are volatile and lost when the service exits.
- Disabling a node prevents new allocations but does not migrate existing ones.
- Disconnected node allocations become unavailable.
- No replication, persistence, crash recovery, or system paging.
- Validate on all target operating systems and real multi-PC hardware before production use.

## API

See [docs/REMOTE_MEMORY_API.md](docs/REMOTE_MEMORY_API.md) for endpoints and SDK usage.

## License

GNU Affero General Public License v3.0. See [LICENSE](LICENSE).
