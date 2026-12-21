# OS-managed memory integration status

RAM Connect now has a cross-platform remote-memory block API. Making remote
memory appear as ordinary system RAM is a separate kernel/OS integration and
is **not implemented** by this release.

| OS | Current status | What a real system-wide backend requires |
|---|---|---|
| Linux / Arch | Not implemented | A dedicated remote block/paging backend with bounded I/O, failure handling, memory-pressure policy and kernel compatibility testing. zram is local compressed RAM, not remote RAM. |
| Windows 10/11 | Not implemented | A signed, supported kernel-mode driver or a documented memory-manager integration. A user-mode service cannot simply add physical RAM. |
| macOS | Not implemented | Apple-controlled VM/swap integration; no supported general third-party remote-swap interface is provided to this app. |

The Rust function `system_memory::capability()` reports this platform
limitation at runtime. It does not change system settings.

## Why this is staged

Remote paging can stall or destabilize an entire machine if a contributor
disconnects, becomes overloaded, or returns data too slowly. Before any
system-wide backend is enabled, it needs:
- authenticated, encrypted, replay-resistant transport;
- strict per-device memory quotas and bounded I/O;
- timeouts, cancellation, and well-defined behavior when a node disappears;
- dirty-page consistency and write ordering;
- pressure-aware eviction and local-memory reserve;
- OS-specific recovery and crash testing;
- signed driver packaging where the OS requires it.

The supported cross-platform feature today is explicit application-managed
remote memory through the API. Do not configure a remote RAM node as a normal
swapfile/pagefile or expose it as a block device.
