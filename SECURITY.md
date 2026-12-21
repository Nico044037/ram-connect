# Security status

## Safe-local mode

This fork currently runs in **safe-local mode**. It is not a production-ready distributed-memory system.

The previous implementation exposed raw TCP/UDP/QUIC memory operations without a reliable authenticated session boundary. It also used a QUIC client certificate verifier that accepted every server certificate. Those paths are disabled in this fork rather than pretending that transport encryption alone would make them safe.

The Organizer and Contributor dashboards bind to `127.0.0.1` only. LAN discovery is disabled. The system-swap endpoint returns HTTP 501 and does not change operating-system paging configuration.

## Why these features are disabled

- A network peer must never be able to read or overwrite arbitrary memory by opening a socket.
- A six-hex-digit join code broadcast in plaintext is not a secure credential.
- Accepting every TLS certificate defeats server authentication.
- A WebDAV/network-mounted file system is not a safe backing store for OS pagefiles or swap.
- A local Linux swap file is disk-backed swap, not remote contributor RAM.

## Before enabling LAN mode

A future implementation must provide all of the following before any memory endpoint is exposed:

1. Cryptographically random, single-use pairing credentials with expiry and attempt limits.
2. Mutual peer authentication and certificate/public-key pinning; no accept-all verifier.
3. Authenticated, encrypted transport for every operation, including discovery-to-session binding.
4. Protocol versioning, strict frame-size limits, checked offset arithmetic, allocation quotas, timeouts, and per-peer isolation.
5. Authorization that binds every read/write to the caller's own allocation; no global arbitrary offsets.
6. Dashboard authentication, restrictive CORS, CSRF protections where cookies are used, and safe default bind addresses.
7. Integration tests for malformed frames, overflow, replay, unauthorized reads/writes, disconnect cleanup, and resource exhaustion.

## Reporting

Do not expose the old network ports to untrusted networks. Report security issues privately to the repository owner before publishing exploit details.


## Experimental remote-memory API (v0.2)

The new `ramd` daemon is separate from the legacy disabled transports.

- It binds to loopback only (`127.0.0.1`); do not change this to a public bind.
- Requests require a bearer token of at least 32 characters. The daemon stores
  a SHA-256 digest for comparison and uses that digest as the allocation owner.
- Allocation size, total pool size, transfer size, and read/write bounds are
  limited and checked.
- The intended LAN path is an SSH local port forward. Do not send the bearer
  token over an untrusted plain-HTTP network connection.
- This is an experimental API, not a fully audited security boundary. Protect
  the host account and SSH credentials, keep tokens private, and do not expose
  the daemon directly to the internet.
- Allocations are volatile. A daemon crash or host restart loses them.

The API does not provide transparent system paging. See
`docs/SYSTEM_MEMORY.md` for platform-specific limitations. Do not configure
a RAM Connect endpoint as a pagefile or swap device.
