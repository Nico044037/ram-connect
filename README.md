<div align="center">

# RamConnect

**Cross-platform network-memory experiment — currently in safe-local mode.**

![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-blue)
![License](https://img.shields.io/badge/license-AGPLv3-orange)

</div>

## Security status

<aside>
</aside>

**This fork is not currently a multi-device RAM pool.** The previous raw TCP, QUIC and UDP memory transports were not adequately authenticated, the QUIC client accepted arbitrary server certificates, and the join code was broadcast in plaintext. Those network memory listeners and LAN discovery are disabled in this fork.

Both dashboards bind to `127.0.0.1` only. They expose read-only status endpoints; pairing, file transfer, WebDAV, mounting, memory mutation, and system swap routes are not registered. No remote memory is allocated by the Contributor in safe-local mode.

Read [SECURITY.md](SECURITY.md) before making any network changes. Do not expose the old ports or re-enable the old transports.

## What currently works

- Rust Organizer and Contributor binaries can be built on Windows, Linux and macOS.
- Local-only Organizer and Contributor dashboards.
- Read-only local status dashboards; state-changing API routes are disabled.
- CI checks and release builds on Windows, Linux and macOS.

The current implementation does **not** provide cross-device RAM, remote paging, or network swap. A file stored in a local RAM map or on local disk is not equivalent to system-wide remote RAM.

## Build from source

Install the stable Rust toolchain, then run:

```sh
cargo check --all-targets
cargo test --all-targets
cargo build --release --bins
```

Binaries are written to `target/release/` (Windows adds `.exe`).

## Run in safe-local mode

Start the Organizer:

```sh
./target/release/organizer
```

Start the Contributor in another terminal:

```sh
./target/release/contributor
```

Open the dashboard on the same machine:

- Organizer: `http://127.0.0.1:8080`
- Contributor: `http://127.0.0.1:9190`

The Contributor dashboard port is configurable as its second argument. Both services intentionally listen on loopback; they are not reachable from other devices on your LAN.

## Supported operating systems

- Windows 10/11 (x86-64)
- Linux (x86-64 and other Rust-supported targets)
- macOS (Intel and Apple Silicon)

Build each target natively or use the platform's supported Rust target toolchain. The CI workflow checks and builds on Windows, Ubuntu and macOS.

## Experimental PC control agent

The `pc-agent/` folder contains a separate visible desktop-control prototype
for Windows, Linux, and macOS. It supports bounded mouse/keyboard actions,
screenshots, and a small app allowlist. It binds to loopback only; connect from
another private-network PC through an SSH local port forward. Do not expose its
port directly or use router port forwarding for this agent.

See [PC_CONTROL.md](PC_CONTROL.md) and [pc-agent/README.md](pc-agent/README.md)
for setup, OS permissions, limitations, and the CLI. This prototype is not yet
integrated into the Organizer UI or an AI planner.

## iOS companion

The separate [ramconnect-ios](https://github.com/Nico044037/ramconnect-ios) repository contains a SwiftUI status-client scaffold. iOS does not permit third-party apps to expose physical iPhone RAM as general-purpose system RAM or OS swap for another device. The companion is not a RAM donor.

## Roadmap before LAN mode can return

- [ ] Cryptographically secure, expiring, single-use device pairing.
- [ ] Mutual peer authentication and pinned TLS identity.
- [ ] Authenticated, encrypted, versioned memory protocol.
- [ ] Per-peer memory isolation and strict allocation/read/write quotas.
- [ ] Checked arithmetic, frame-size limits, timeouts and replay protection.
- [ ] Authenticated dashboard APIs, restrictive CORS and CSRF protections.
- [ ] Integration and adversarial tests for unauthorized access and resource exhaustion.
- [ ] Re-enable LAN discovery only after the above controls are implemented and tested.

## License

This project remains licensed under the GNU Affero General Public License v3.0. See [LICENSE](LICENSE).
