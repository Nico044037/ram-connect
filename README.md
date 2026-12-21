<div align="center">

# RAM Connect

**Application-managed shared RAM pools over a private LAN, implemented in Rust.**

</div>

## Two-program architecture

Build produces exactly two supported applications:

- **Leader / GUI — `ramconnect.exe`** (Linux: `ramconnect`). This is the only desktop GUI. The RAM service runs inside the same process; no separate daemon executable is required on the leader PC. The GUI continuously discovers headless workers and displays their memory status.
- **Headless worker — `ramconnect-node.exe`** (Linux: `ramconnect-node`). Run this on every additional PC. It starts the RAM API and UDP discovery service without a GUI.

Run the GUI on one PC only. Run the headless worker on the other PCs. All nodes must be on the same trusted private LAN. Discovery continues automatically, so nodes started later appear in the GUI.

## Build

Install stable Rust, then run from the repository root:

```cmd
build-all.cmd
```

Windows artifacts: `target\windows\release\`  
Linux artifacts: `target\linux\release\`

Linux builds use WSL2 with Rust installed in the WSL distribution, or Docker Desktop with Linux containers enabled.

## Run

On the leader PC, run:

```cmd
ramconnect.exe
```

On each worker PC, run:

```cmd
ramconnect-node.exe
```

Allow RAM Connect on the private-network firewall profile. The same numeric port, **8765**, is used for TCP API traffic and UDP discovery. Set `RAMCONNECT_PORT` to change the shared port. Set `RAMCONNECT_MAX_POOL_BYTES` to override the default 70% of available RAM pool quota.

## What this does — and does not do

This is **application-managed remote memory**, not merged physical RAM or system paging. Programs must explicitly use the HTTP API / Rust SDK. Network RAM has much higher latency than local RAM. Individual allocations are capped at 256 MiB; larger regions are composed of segments.

The GUI currently discovers and queries workers directly over LAN broadcast. The GUI process hosts the leader PC's own RAM service, but there is not yet a server-side leader registry or proxy for every worker API request. Allocation orchestration in the GUI uses the discovered worker endpoints. Do not treat this version as a centralized authenticated cluster controller.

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
