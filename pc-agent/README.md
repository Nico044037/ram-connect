# RAM Connect desktop-control agent (experimental)

Visible desktop automation for a PC you own or are authorized to control.

## Security model
- Binds to **127.0.0.1 only**; never listens on LAN/public interfaces.
- Every request requires a bearer token of at least 32 characters.
- Use SSH local port forwarding between PCs. SSH supplies encrypted transport and host authentication.
- No arbitrary shell command endpoint; app launch is allowlisted.
- Runs as the signed-in user, not Administrator/root.
- Visible terminal; Ctrl+C stops it. Moving the pointer to a screen corner triggers PyAutoGUI's emergency fail-safe.
- Do not expose port 8765 directly with router port forwarding.

This is experimental, not a fully audited remote desktop product. Never control a device without its owner's informed permission.

## Install
Python 3.10+ and an active graphical session are required.

```sh
python -m pip install -r requirements.txt
```

On macOS, grant Accessibility and Screen Recording permissions to the terminal/Python process. Linux X11 is the most compatible starting point; Wayland may block synthetic input/screenshots depending on the compositor. On Windows, run inside the signed-in interactive desktop; UAC secure-desktop prompts cannot be controlled.

## Start

PowerShell:
```powershell
$env:RAMCONNECT_AGENT_TOKEN = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
python agent.py
```

Linux/macOS:
```sh
export RAMCONNECT_AGENT_TOKEN="$(python3 -c 'import secrets; print(secrets.token_hex(32))')"
python3 agent.py
```

Optional port: set RAMCONNECT_AGENT_PORT (default 8765). Keep the agent bound to loopback.

## Connect over the private network
Configure SSH server access on the target PC and use SSH keys. From the controller:
```sh
ssh -N -L 8765:127.0.0.1:8765 your-user@TARGET-PC-LAN-IP
```
Keep the tunnel open. The controller reaches the agent at http://127.0.0.1:8765 locally. Set the same token in the controller's RAMCONNECT_AGENT_TOKEN environment variable. Never paste the token into chat or commit it to Git.

## API
All endpoints require Authorization: Bearer <token>.

- GET /health — platform and screen dimensions.
- POST /action — JSON body examples:

```json
{"action":"move","x":400,"y":300}
{"action":"click","x":400,"y":300,"button":"left"}
{"action":"type","text":"Hello"}
{"action":"hotkey","keys":["ctrl","s"]}
{"action":"open_app","name":"notepad"}
{"action":"screenshot"}
{"action":"stop"}
```

App allowlists:
- Windows: notepad, calculator, paint, file-explorer
- macOS: textedit, calculator, finder
- Linux: file-manager, terminal, text-editor

Linux app availability varies. No privilege elevation or OS permission bypass is provided.

## Limitations
Not yet integrated into the Organizer UI or an AI planner. Integration must add device enrollment, per-session approvals for consequential actions, an audit log, and an obvious stop button. SSH must be configured on each target. No router port forwarding is needed on a private LAN. No unattended startup, hidden mode, keylogging, credential capture, or arbitrary shell execution is provided.


## Use the CLI from the controller PC

After opening the SSH tunnel, install the same requirements only on the target
PC (the controller CLI itself uses Python's standard library). Set the token
on the controller and run:

```sh
python client.py status
python client.py screenshot --output screen.jpg
python client.py move 400 300
python client.py click 400 300
python client.py type "Hello from the controller"
python client.py hotkey ctrl s
python client.py open-app notepad
python client.py stop
```

Set `RAMCONNECT_AGENT_URL` only if you intentionally use a different local
tunnel port. Keep the token secret.
