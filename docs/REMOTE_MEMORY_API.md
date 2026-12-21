# RAM Connect remote-memory API (native Rust core)

RAM Connect exposes a bounded remote-memory block API. It is not transparent
physical RAM and does not change the operating system's pagefile/swap.

## Run one contributor node

Build the native Rust daemon:

```sh
cargo build --release --bin ramd
```

Set a long random token (32+ characters) and start the node. By default, the pool quota is 90% of currently available physical RAM measured at startup. The daemon allocates memory only when applications request it. You can override the computed quota with `RAMCONNECT_MAX_POOL_BYTES`. Examples:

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

The daemon binds to 127.0.0.1 only. The default pool quota is 90% of available physical RAM at startup; a single allocation can be as large as the configured pool quota; maximum read/write request is 1 MiB.
Set the token separately on each node. Do not commit it or share it publicly.

## Desktop GUI\n\nRun `cargo run --release --bin ramconnect-gui` to launch the native Rust desktop manager. Add a node, enter its endpoint and bearer token, connect, view pool status, create allocations, and free allocations created during the GUI session. The GUI does not inject memory into arbitrary applications; programs must explicitly use the SDK or HTTP API. The GUI keeps tokens in memory only.\n\n## Connect a controller PC over the private LAN

Configure SSH access on the contributor PC and verify its SSH host key. On
the controller PC:

```sh
ssh -N -L 8765:127.0.0.1:8765 user@CONTRIBUTOR_LAN_IP
```

Keep the tunnel open. The controller reaches the remote daemon at
http://127.0.0.1:8765. No router port forwarding is required. Do not change
the daemon bind address to 0.0.0.0 or expose the HTTP port directly.

For multiple contributors, create one SSH tunnel per node using a different
local port (for example 8765, 8766, 8767), and create one RamClient per
tunnel. RamMesh can then place each allocation on the node with the most
available capacity.

## HTTP API (usable from any programming language)

All requests require:
`Authorization: Bearer YOUR_NODE_TOKEN`

- `GET /v1/status` — capacity and current allocation count.
- `POST /v1/allocations` — JSON body `{"size_bytes":4096}`; returns an allocation ID.
- `PUT /v1/allocations/ALLOCATION_ID/OFFSET` — raw binary body, up to 1 MiB.
- `GET /v1/allocations/ALLOCATION_ID/OFFSET?length=4096` — returns raw bytes.
- `DELETE /v1/allocations/ALLOCATION_ID` — releases the allocation.

Every allocation is bound to the SHA-256 identity of the bearer token that
created it. Other tokens cannot read, write, or free it. Bounds and integer
overflow are checked. Memory is zero-initialized. Disconnecting does not
automatically free allocations; call DELETE or restart the daemon.

Example using curl:

```sh
curl -H "Authorization: Bearer $RAMCONNECT_TOKEN" http://127.0.0.1:8765/v1/status
curl -X POST -H "Authorization: Bearer $RAMCONNECT_TOKEN" \
  -H "Content-Type: application/json" -d '{"size_bytes":4096}' \
  http://127.0.0.1:8765/v1/allocations
```

The API is intentionally simple HTTP on loopback. The network connection from
controller to contributor must go through SSH or a trusted VPN. Do not send the
bearer token over plain LAN HTTP.

## Rust SDK

The crate exports `RamClient` and `RamMesh`:

```rust
use ram_connect_poc::{RamClient, remote_memory::RamMesh};

# async fn example() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
let token = std::env::var("RAMCONNECT_TOKEN")?;
let node = RamClient::new("http://127.0.0.1:8765", token)?;
let mesh = RamMesh::new(vec![node])?;
let block = mesh.allocate(4096).await?;
mesh.write(&block, 0, b"hello from Rust").await?;
let bytes = mesh.read(&block, 0, 15).await?;
assert_eq!(&bytes, b"hello from Rust");
mesh.free(&block).await?;
# Ok(())
# }
```

Any language with HTTP support can use the wire API; the Rust SDK is the
native convenience layer. Remote memory has network latency and should be
used for explicit application-managed data, not latency-sensitive heap access.

## What this does not do

- It does not merge multiple PCs' physical RAM into one hardware address space.
- It does not transparently make remote RAM available to arbitrary programs
  that were not written to use this API.
- It does not configure system swap/pagefiles.
- It does not implement automatic eviction, crash recovery, persistence, or
  replication. Treat allocations as volatile and lost if the node exits.
