# Desktop control design

The optional PC-control feature is separate from RAM pooling.

## First implementation
Each Windows, Linux, or macOS target runs the visible `pc-agent` process in
its signed-in desktop session. The agent binds to loopback only and exposes a
small, token-authenticated action API. Another PC reaches it through an SSH
local forward (`ssh -L`), so the network leg is encrypted and authenticated
by SSH. No router port forwarding is needed on the same private network.

The agent supports bounded mouse movement/clicks, bounded text entry, a
restricted keyboard shortcut set, screenshots, and a small per-OS application
allowlist. It has no arbitrary shell command endpoint and does not run as
Administrator/root.

## Before integrating an AI controller
The Organizer still needs:
- explicit device enrollment and a visible owner-approved control session;
- device selection and a per-session permission summary;
- confirmation for consequential actions (sending messages, purchases,
  deleting/modifying files, changing settings, or submitting forms);
- a persistent action log and an obvious stop button;
- session expiry, replay-resistant pairing, and token rotation;
- tests for authentication failures, malformed requests, oversized payloads,
  coordinate bounds, and stop behavior.

Do not expose the agent's port directly to the internet. For remote access,
prefer a private overlay VPN such as WireGuard/Tailscale or an authenticated
relay, retaining end-to-end authentication. Router port forwarding is not
required for the LAN design.
