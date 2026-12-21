<div align="center">

# RamConnect

**Cross-platform, application-managed remote memory over a private LAN.**

![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-blue)
![Language](https://img.shields.io/badge/implementation-Rust-orange)

</div>

## Current architecture

- Native Rust library: `RamClient` and multi-node `RamMesh`.
- Native Rust memory service: `ramd`.
- Native Rust desktop dashboard: `ramconnect-gui`.
- Language-independent HTTP API for applications that explicitly integrate it.
- Automatic LAN discovery; no manual IP entry, cloud service, mesh password,
  router port forwarding, or public-facing listener.
- One configured port number: TCP 8765 for the API and UDP 8765 for discovery.
- Live node RAM statistics, new-node notifications, and a per-node control to
  stop new allocations on a selected node. Individual allocation requests are
  capped at 256 MiB; larger working sets can be built from multiple blocks.

**Important:** this is application-managed remote memory, not merged physical
RAM. Programs must explicitly use the API. Remote memory has network latency.

## Build

Install the stable Rust toolchain on Windows, then run the one-command builder from the repository root:

```cmd
build-all.cmd
```

The script builds all four binaries for native Windows, then builds Linux using
WSL2 (with Rust installed inside the WSL distribution) or Docker as a fallback.
Outputs are kept separate to avoid cross-target Cargo cache collisions:

- Windows: `target\\windows\\release\\`
- Linux: `target\\linux\\release\\`

To build only the current operating system manually:

```sh
cargo check --all-targets
cargo test --all-targets
cargo build --release --bins
```

Launch the GUI:

```sh
cargo run --release --bin ramconnect-gui
```

The GUI starts the adjacent `ramd` service automatically when the executable
is available. Keep `ramd` beside `ramconnect-gui` when copying the binaries.
The GUI continuously searches the local broadcast network and shows discovered
nodes, RAM capacity, available memory, pool usage and accepting/disabled state.
A new node triggers an in-app notification. The API explorer lists the
available endpoints.

## Node configuration

The default port is 8765 for both TCP and UDP. Set `RAMCONNECT_PORT` to
change the port number; the same number is used for both transports.

By default, the pool quota is 70% of available physical RAM measured at daemon
startup. Memory is allocated only when requested. Override the pool with
`RAMCONNECT_MAX_POOL_BYTES`.

Run a node manually if needed:

Windows PowerShell:
```powershell
.\target\release\ramd.exe
```

Linux/macOS:
```sh
./target/release/ramd
```

## Security boundary

The daemon binds its TCP API to a detected private IPv4 interface. UDP
discovery replies only to private/loopback source addresses. The API is
unauthenticated because the requested design trusts the private LAN: any
device on that LAN can access the API and manage allocations. **Only use this
on a trusted private network. Do not use guest/public Wi-Fi and never forward
port 8765 from your router to the internet.** A private IP alone is not
cryptographic authentication; other devices on the same LAN are inside this
trust boundary.

## Any programming language

See [docs/REMOTE_MEMORY_API.md](docs/REMOTE_MEMORY_API.md) for the API,
discovery protocol, curl examples, Rust SDK usage and limitations. Any
language with an HTTP client can use the API; no Python runtime or Python
source files are required.

## Distributed CPU/GPU compute

The node now exposes `GET /v1/compute/devices` using wgpu adapter enumeration. This is hardware inventory only; devices are marked `detected_only`. It does not execute GPU kernels or run distributed AI models yet.


The cross-vendor distributed-compute architecture and implementation roadmap is
documented in [docs/DISTRIBUTED_COMPUTE.md](docs/DISTRIBUTED_COMPUTE.md).
It covers NVIDIA CUDA, AMD ROCm/Vulkan, Intel oneAPI/SYCL/Vulkan, Apple Metal,
CPU fallback, model parallelism, job scheduling and release gates.

**GPU execution and multi-node AI inference are not implemented yet.** The
document is a design contract, not a claim of working GPU pooling.

## System-wide RAM / paging

System paging is not implemented. Remote allocations are available only to
applications that explicitly use the RAM Connect API.

- Linux/Arch: remote paging needs a dedicated kernel/block-device backend;
  zram is compressed local RAM, not remote RAM.
- Windows: a supported signed driver or memory-manager integration is needed.
- macOS: the OS controls its VM/swap subsystem and does not provide a supported
  general-purpose third-party remote-swap interface.

## Current limitations

- Allocations are volatile and lost if the daemon exits.
- Disabling a node stops new allocations but does not migrate existing ones.
- A disconnected node's allocations become unavailable.
- There is no replication, crash recovery, persistence, automatic eviction or
  system paging.
- This is still an evolving implementation; cross-platform CI and real
  multi-machine integration tests must pass before calling it production-ready.

## iOS companion

The separate [ramconnect-ios](https://github.com/Nico044037/ramconnect-ios)
repository contains a SwiftUI status-client scaffold. iOS does not permit
third-party apps to expose physical iPhone RAM as general-purpose system RAM
or OS swap for another device.

## License

This project remains licensed under the GNU Affero General Public License v3.0.
See [LICENSE](LICENSE).
