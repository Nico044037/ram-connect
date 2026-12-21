# Distributed Compute and AI Design

## Goal

RAM Connect is intended to provide an opt-in, private-LAN compute pool alongside
its application-managed remote-memory pool. The coordinator and node agent are
native Rust. No Python runtime is required.

This document is an implementation contract and roadmap. It does not claim
that GPU execution or multi-node model parallelism is implemented yet.

## One-port network contract

Each node uses the configured port (default TCP 8765 and UDP 8765):

- TCP: node control, capability reports, job submission, worker streams,
  model metadata, chunk transfer and result streaming.
- UDP: local-network discovery request/reply.
- No cloud coordinator, public listener, port forwarding or separate worker
  port is required.
- The daemon binds only to a detected private LAN interface. The LAN is the
  trust boundary; do not run on guest/public Wi-Fi or forward the port.

Large model files should not be broadcast. The coordinator schedules work and
sends only required model shards/tensors or task data to selected workers.

## Hardware/backend abstraction

A node reports zero or more compute devices with stable IDs and capability
metadata. Detection must never imply that a backend can execute a model.

Planned adapters:

| Vendor / platform | Preferred adapter | Fallback |
|---|---|---|
| NVIDIA | CUDA | Vulkan where supported |
| AMD | ROCm/HIP | Vulkan |
| Intel | oneAPI/SYCL where supported | Vulkan |
| Apple Silicon | Metal | CPU |
| Other Vulkan-capable GPUs | Vulkan | CPU |
| Any CPU | native CPU backend | — |

The adapter interface must expose device enumeration, memory capacity,
supported data types, operation support, utilization when available, device
health, execution and cancellation. Missing vendor drivers must result in a
clear unavailable status, never a fake GPU entry.

Backend support is platform- and driver-dependent. In particular, ROCm and
oneAPI are not available on every operating system or every device. Vulkan is
a portability path, not a guarantee of equivalent performance or operator
coverage.

## Current implementation status\n\nThe current code includes a `wgpu`-based GPU adapter inventory at `GET /v1/compute/devices` and a bounded native CPU vector-add worker at `POST /v1/compute/vector-add`. The CPU worker parallelizes across available CPU cores; `RamMesh::vector_add` splits a vector operation across configured nodes. This is the first executable distributed-compute primitive, not a general job scheduler. GPU adapters remain `detected_only`; there is no GPU kernel execution, model loader, inference runtime, tensor/pipeline parallelism or fault-tolerant scheduler in this release.\n\n## Distributed inference

A coordinator must use an inference engine that explicitly supports the
selected model architecture and distributed execution mode.

Supported execution modes should be implemented incrementally:

1. Independent replicas: send separate requests to different nodes. This is
   the easiest and most broadly compatible form of distributed throughput.
2. Pipeline parallelism: place consecutive model layers on different devices
   and stream intermediate activations.
3. Tensor parallelism: split supported matrix operations across devices and
   combine partial results. This requires compatible kernels, collectives and
   careful network-aware scheduling.

Do not claim that multiple GPUs form one transparent GPU or that every model
can be split. A model may run on one device, multiple devices in one PC, or
multiple PCs only when its engine, architecture, precision and memory layout
support that arrangement.

The scheduler should account for VRAM, RAM, compute capability, supported
operators/dtypes, measured network bandwidth and latency, current load,
node enable/disable state and failure history. It must reject a placement
when the model's requirements cannot be met.

## Job lifecycle and safety

Jobs have explicit IDs and states: queued, preparing, running, completed,
failed, cancelled. Workers accept only RAM Connect job protocol messages,
never arbitrary shell commands or executable payloads.

Required controls:

- Per-node independent switches for RAM, CPU and each GPU.
- Per-node resource limits and a global concurrency limit.
- Cancellation and timeout handling.
- Bounded queues, payload limits and backpressure.
- Model/shard integrity hashes before execution.
- No silent migration of live GPU state after a node disconnects.
- Clear error when a job cannot be resumed or a shard is lost.
- Do not expose host process execution as a compute API.

## API direction

The existing RAM API remains separate. Planned compute endpoints on the same
TCP port:

- GET /v1/compute/devices — GPU adapter inventory (detection only).\n- POST /v1/compute/vector-add — bounded native CPU vector-add job.
- POST /v1/compute/jobs — submit a supported compute/inference job.
- GET /v1/compute/jobs/{id} — inspect job state and progress.
- POST /v1/compute/jobs/{id}/cancel — cancel a job.
- GET /v1/compute/engines — list installed inference engines and supported
  model formats.
- POST /v1/compute/nodes/{node_id}/resources — enable/disable CPU or GPU
  scheduling on a node.

The vector-add endpoint validates equal, non-empty inputs and caps each request at 32,000 elements. The other planned endpoints still require versioned schemas and validation before implementation.
The API must not accept arbitrary code, scripts, shell commands or remote
desktop-control instructions.

## Native implementation strategy

Keep the control plane and scheduler in Rust. GPU adapters may link to vendor
runtime libraries installed on the node. Ship optional backend features so a
machine does not need every vendor SDK installed.

A practical first inference integration should use a native engine with a
documented Rust/C API and explicit multi-device support. Backend selection
must be based on runtime capability probing, not compile-time vendor names
alone. Add integration tests on real hardware for each claimed backend.

## Release gates

Do not call distributed GPU compute production-ready until all of these pass:

- Windows, Linux and macOS compile/test matrices.
- Hardware detection tests on real NVIDIA, AMD, Intel and Apple systems.
- CPU-only operation when no GPU backend is available.
- Single-node inference correctness for each supported engine/backend.
- Multi-node replica scheduling and failure handling.
- Multi-device model splitting correctness for each advertised model family.
- Throughput/latency benchmarks over wired LAN and Wi-Fi.
- Cancellation, node disable, disconnect and resource exhaustion tests.
- Security review of the unauthenticated trusted-LAN protocol.

Until these gates pass, show backend and distributed-execution status as
experimental or unavailable rather than implying universal support.
