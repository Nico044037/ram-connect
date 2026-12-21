#!/usr/bin/env python3
"""Visible, loopback-only desktop control agent for RAM Connect."""
from __future__ import annotations
import base64, hmac, json, os, platform, subprocess, sys, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from io import BytesIO
from typing import Any
try:
    import pyautogui
except ImportError:
    print("Missing dependency. Run: python -m pip install -r requirements.txt", file=sys.stderr)
    raise

HOST = "127.0.0.1"
PORT = int(os.environ.get("RAMCONNECT_AGENT_PORT", "8765"))
TOKEN = os.environ.get("RAMCONNECT_AGENT_TOKEN", "")
MAX_BODY = 16 * 1024
MAX_TEXT = 2000
pyautogui.FAILSAFE = True
pyautogui.PAUSE = 0.08

ALLOWED_HOTKEY_KEYS = {
    "ctrl", "alt", "shift", "enter", "esc", "tab", "space", "backspace",
    "delete", "home", "end", "pageup", "pagedown", "up", "down", "left",
    "right", "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9",
    "f10", "f11", "f12", "a", "c", "v", "x", "z", "y", "s", "w", "t", "n", "l",
}

def allowed_apps():
    system = platform.system()
    if system == "Windows":
        return {"notepad": ["notepad.exe"], "calculator": ["calc.exe"],
                "paint": ["mspaint.exe"], "file-explorer": ["explorer.exe"]}
    if system == "Darwin":
        return {"textedit": ["open", "-a", "TextEdit"],
                "calculator": ["open", "-a", "Calculator"],
                "finder": ["open", "-a", "Finder"]}
    return {"file-manager": ["xdg-open", os.path.expanduser("~")],
            "terminal": ["x-terminal-emulator"],
            "text-editor": ["gedit"]}

class AgentHandler(BaseHTTPRequestHandler):
    server_version = "RamConnectDesktopAgent/0.1"
    def log_message(self, fmt: str, *args: Any) -> None:
        print("[agent] " + (fmt % args), flush=True)
    def send_json(self, status: int, payload: dict[str, Any]) -> None:
        data = json.dumps(payload, separators=(",", ":")).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)
    def authorized(self) -> bool:
        return hmac.compare_digest(self.headers.get("Authorization", "").encode(),
                                   ("Bearer " + TOKEN).encode())
    def do_GET(self) -> None:
        if self.path != "/health":
            self.send_json(404, {"error": "not_found"}); return
        if not self.authorized():
            self.send_json(401, {"error": "unauthorized"}); return
        self.send_json(200, {"ok": True, "agent": self.server_version,
            "platform": platform.platform(), "screen": list(pyautogui.size()),
            "control_active": True})
    def do_POST(self) -> None:
        if self.path != "/action":
            self.send_json(404, {"error": "not_found"}); return
        if not self.authorized():
            self.send_json(401, {"error": "unauthorized"}); return
        try:
            length = int(self.headers.get("Content-Length", "0"))
        except ValueError:
            self.send_json(400, {"error": "invalid_content_length"}); return
        if length < 2 or length > MAX_BODY:
            self.send_json(413, {"error": "body_size_out_of_range"}); return
        try:
            req = json.loads(self.rfile.read(length))
            if not isinstance(req, dict): raise ValueError("JSON object required")
            self.send_json(200, {"ok": True, "result": self.perform(req)})
        except (ValueError, TypeError, KeyError) as exc:
            self.send_json(400, {"error": str(exc)[:200]})
        except Exception as exc:
            self.send_json(500, {"error": type(exc).__name__, "detail": str(exc)[:200]})
    def perform(self, req: dict[str, Any]) -> Any:
        action = req.get("action")
        if action in ("move", "click"):
            x, y = int(req["x"]), int(req["y"])
            width, height = pyautogui.size()
            if not (0 <= x < width and 0 <= y < height):
                raise ValueError("coordinates_out_of_bounds")
            if action == "move":
                pyautogui.moveTo(x, y, duration=0.15)
                return {"x": x, "y": y}
            button = req.get("button", "left")
            if button not in ("left", "right", "middle"): raise ValueError("invalid_mouse_button")
            pyautogui.click(x, y, button=button)
            return {"clicked": True, "x": x, "y": y, "button": button}
        if action == "type":
            value = req.get("text")
            if not isinstance(value, str) or len(value) > MAX_TEXT:
                raise ValueError("text_must_be_a_string_of_at_most_2000_characters")
            pyautogui.write(value, interval=0.01)
            return {"typed_characters": len(value)}
        if action == "hotkey":
            keys = req.get("keys")
            if not isinstance(keys, list) or not 1 <= len(keys) <= 4:
                raise ValueError("keys_must_be_a_list_of_1_to_4_keys")
            normalized = [str(key).lower() for key in keys]
            if any(key not in ALLOWED_HOTKEY_KEYS for key in normalized):
                raise ValueError("hotkey_contains_disallowed_key")
            pyautogui.hotkey(*normalized)
            return {"keys_sent": normalized}
        if action == "open_app":
            name = req.get("name")
            apps = allowed_apps()
            if name not in apps: raise ValueError("app_not_allowlisted; allowed: " + ", ".join(sorted(apps)))
            subprocess.Popen(apps[name], shell=False, close_fds=True)
            return {"opened": name}
        if action == "screenshot":
            shot = pyautogui.screenshot()
            buffer = BytesIO()
            shot.save(buffer, format="JPEG", quality=70, optimize=True)
            return {"mime_type": "image/jpeg", "width": shot.width, "height": shot.height,
                    "base64": base64.b64encode(buffer.getvalue()).decode("ascii")}
        if action == "stop":
            threading.Thread(target=self.server.shutdown, daemon=True).start()
            return {"stopping": True}
        raise ValueError("unsupported_action")

def main() -> None:
    if len(TOKEN) < 32:
        raise SystemExit("Set RAMCONNECT_AGENT_TOKEN to a random secret of at least 32 characters.")
    server = ThreadingHTTPServer((HOST, PORT), AgentHandler)
    print("RAM Connect desktop agent is running in the visible desktop session.", flush=True)
    print(f"Listening only on http://{HOST}:{PORT} (loopback; not LAN/public).", flush=True)
    print("Use SSH local port forwarding for another PC. Ctrl+C or the mouse-corner fail-safe stops control.", flush=True)
    try: server.serve_forever()
    except KeyboardInterrupt: print("\nStopping desktop agent.", flush=True)
    finally: server.server_close()

if __name__ == "__main__":
    main()
