# RAM Connect LAN API

RAM Connect exposes a language-independent API for application-managed remote
memory. It does not merge physical RAM or change operating-system swap.

## Network model

- TCP port **8765**: HTTP API.
- UDP port **8765**: LAN discovery request/reply.
- Discovery request payload: `RAMCONNECT_DISCOVER_V1`.
- Discovery responses are JSON node status records containing the complete list of private IPv4 addresses and the API port.
- The daemon enumerates every private IPv4 interface and binds the HTTP API on each reachable address.
- UDP discovery responders run on every private IPv4 interface and ignore requests from non-private source addresses. The GUI sends discovery broadcasts separately on every private IPv4 interface.
- No cloud service, account, mesh secret, router port forwarding, or public
  listener is required.

Every peer learns all advertised private IP addresses for each discovered node and can use those addresses as alternate routes to that node. Multiple addresses on one PC do not multiply its RAM; they all expose the same allocation pool. A peer can only reach an address when the LAN routing/firewall permits it.\n\nThe private LAN is the trust boundary. The API has no authentication by
design: every device on that LAN can inspect node status, allocate memory,
read/write allocations if it knows their IDs, and enable/disable allocation
acceptance. Use only on a trusted network. Do not forward TCP or UDP port 8765
to the internet. Public or guest Wi-Fi is not a trusted LAN.

## Start

Build all release binaries:

```sh
cargo build --release --bins
```

Run `ramconnect-gui`. It starts the adjacent `ramd` executable automatically
when available and continuously discovers nodes on the local broadcast
network. To run a node without the GUI:

```sh
./target/release/ramd
```

Windows:

```powershell
.\target\release\ramd.exe
```

The default port is 8765. Set `RAMCONNECT_PORT` to change it (the same value
is used for TCP and UDP). The default memory pool is 70% of available physical
RAM measured at daemon startup. Override it with
`RAMCONNECT_MAX_POOL_BYTES`. Memory is allocated only when requested.
Each individual allocation request is limited to 256 MiB. Larger application
working sets can be assembled from multiple allocations. Each read/write
request is limited to 1 MiB.

## HTTP API

All endpoints are on `http://NODE_PRIVATE_IP:8765`.

| Method | Path | Purpose |
|---|---|---|
| GET | `/v1/status` | Node identity, total/available RAM, pool usage and accepting state |
| GET | `/v1/compute/devices` | GPU/compute adapter inventory (detection only) |
| GET | `/v1/compute/devices` | GPU/compute adapter inventory (detection only) |
| POST | `/v1/node/accepting` | Enable or disable new allocations |
| POST | `/v1/allocations` | Allocate a memory block |
| PUT | `/v1/allocations/{id}/{offset}` | Write up to 1 MiB |
| GET | `/v1/allocations/{id}/{offset}?length=N` | Read up to 1 MiB |
| DELETE | `/v1/allocations/{id}` | Free a block |

Disable new allocations:

```sh
curl -X POST -H "Content-Type: application/json" \
  -d '{"accepting":false}' http://NODE_PRIVATE_IP:8765/v1/node/accepting
```

Re-enable:

```sh
curl -X POST -H "Content-Type: application/json" \
  -d '{"accepting":true}' http://NODE_PRIVATE_IP:8765/v1/node/accepting
```

Get status:

```sh
curl http://NODE_PRIVATE_IP:8765/v1/status
```

Allocate:

```sh
curl -X POST -H "Content-Type: application/json" \
  -d '{"size_bytes":4096}' http://NODE_PRIVATE_IP:8765/v1/allocations
```

The allocation response contains a random allocation ID. Keep it in your
application and use it for subsequent reads, writes and release. Allocation
IDs are capabilities within the trusted LAN; do not share them with untrusted
devices.

## Rust SDK

```rust
use ram_connect_poc::{RamClient, remote_memory::RamMesh};

# async fn example() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
let node = RamClient::new("http://192.168.1.20:8765", "")?;
let mesh = RamMesh::new(vec![node])?;
let block = mesh.allocate(4096).await?;
mesh.write(&block, 0, b"hello from Rust").await?;
let bytes = mesh.read(&block, 0, 15).await?;
assert_eq!(&bytes, b"hello from Rust");
mesh.free(&block).await?;
# Ok(())
# }
```

## Important limitations

- Programs must explicitly integrate the API; arbitrary existing processes do
  not automatically gain remote memory.
- Memory is volatile and lost when its node exits.
- Disabling a node stops new allocations but does not migrate or free existing
  allocations.
- A disconnected node's allocations become unavailable.
- There is no replication, crash recovery, persistence, eviction, or system
  paging integration.
- Remote memory has network latency and is unsuitable for latency-sensitive
  general-purpose heap access.


## GPU inventory API

`GET /v1/compute/devices` returns adapters visible through wgpu's platform backends. This is detection only. It does not report a guaranteed VRAM budget and does not execute workloads. Each result includes `execution_status: detected_only` until a real execution backend has passed its hardware tests.


## Native compute jobs

The daemon exposes `POST /v1/compute/vector-add` on the same TCP port. Request JSON: `{"a":[1.0,2.0],"b":[3.0,4.0]}`. The response contains `operation`, `backend`, `elements` and `result`. Each node accepts at most 32,000 elements per request and performs the operation on its native CPU using available parallelism. The Rust SDK provides `RamClient::vector_add` and `RamMesh::vector_add`; the latter splits the input across its configured nodes. This is a bounded compute primitive, not arbitrary code execution and not an AI inference engine. GPU inventory remains detection-only; GPU kernels and model inference are not implemented by this endpoint.
