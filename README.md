<div align="center">

# RamConnect

**Cross-platform remote-memory API and system-memory integration research.**

![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-blue)
![Language](https://img.shields.io/badge/implementation-Rust-orange)

</div>

## What this version provides

- Native Rust library: `RamClient` and multi-node `RamMesh`.
- Native Rust contributor daemon: `ramd`.
- A language-independent HTTP API, so programs in other languages can allocate,
  write, read and release remote memory blocks.
- Per-token allocation ownership, bounded allocations, bounded transfers,
  checked offsets, and pool quotas.
- Windows, Linux/Arch and macOS can run the same Rust daemon and API.
- LAN connections use SSH local forwarding; router port forwarding is not
  required.

**Important:** this is application-managed remote memory, not merged physical
RAM. Programs must explicitly use the API. Remote memory has network latency.

## Build

Install the stable Rust toolchain, then:

```sh
cargo check --all-targets
cargo test --all-targets
cargo build --release --bins
```

Launch the desktop manager with:

```sh
cargo run --release --bin ramconnect-gui
```

The GUI lets you add RAM nodes, connect using each node endpoint and bearer token,
view pool usage, create allocations and release them. Tokens are held in memory
only for the GUI session.

``````

Binaries are written to `target/release/` (Windows adds `.exe`).

## Start a contributor node

PowerShell:
```powershell
$env:RAMCONNECT_TOKEN = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
.\target\release\ramd.exe
```

Linux/macOS:
```sh
export RAMCONNECT_TOKEN="$(openssl rand -hex 32)"
./target/release/ramd
```

The daemon binds to `127.0.0.1:8765` only. By default, its pool quota is
90% of currently available physical RAM measured at startup. Memory is
allocated only when requested. A single allocation can use up to the pool
quota; each read/write transfer is limited to 1 MiB. Override the pool with
`RAMCONNECT_MAX_POOL_BYTES` if needed. The token must be at least 32 characters.

## Connect over the private LAN

Configure SSH access on the contributor PC. From the controller PC:

```sh
ssh -N -L 8765:127.0.0.1:8765 user@CONTRIBUTOR_LAN_IP
```

Keep the tunnel open. The controller can now use `http://127.0.0.1:8765`.
For multiple contributors, create one tunnel per node on a different local
port, then pass the corresponding clients to `RamMesh`.

Do not bind `ramd` to `0.0.0.0` or expose its HTTP port directly. SSH
protects the network leg; no router port forwarding is needed for LAN use.

## Any programming language

See [docs/REMOTE_MEMORY_API.md](docs/REMOTE_MEMORY_API.md) for the HTTP
protocol, curl examples, Rust SDK usage, quotas and limitations. Any language
with an HTTP client can use the API; no Python runtime or Python source files
are required.

## System-wide RAM / paging

The project also tracks the OS-specific work needed to make remote memory
appear as system-managed RAM. **That functionality is not implemented yet.**
The runtime capability API reports it as unsupported rather than making unsafe
changes to system paging.

- Linux/Arch: remote paging needs a dedicated kernel/block-device backend;
  zram is compressed local RAM, not remote RAM.
- Windows: a supported signed driver or memory-manager integration is needed.
- macOS: the OS controls its VM/swap subsystem and does not provide a supported
  general-purpose third-party remote-swap interface.

See [docs/SYSTEM_MEMORY.md](docs/SYSTEM_MEMORY.md).

## Current limitations

- Allocations are volatile and lost if the daemon exits.
- Applications must explicitly use the API; this does not transparently expand
  arbitrary processes' heaps.
- A disconnected node makes its allocations unavailable.
- There is no replication, crash recovery, automatic eviction or system paging.
- This is an experimental foundation, not a production-ready distributed
  memory system.

## Existing local dashboards

The Organizer and Contributor dashboards remain in safe-local mode and expose
read-only status. The new remote-memory API runs separately as `ramd`; the
old unauthenticated TCP/QUIC/UDP transports remain disabled.

## iOS companion

The separate [ramconnect-ios](https://github.com/Nico044037/ramconnect-ios)
repository contains a SwiftUI status-client scaffold. iOS does not permit
third-party apps to expose physical iPhone RAM as general-purpose system RAM
or OS swap for another device.

## License

This project remains licensed under the GNU Affero General Public License v3.0.
See [LICENSE](LICENSE).
