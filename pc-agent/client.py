#!/usr/bin/env python3
"""Command-line client for the RAM Connect desktop agent (use through SSH tunnel)."""
import argparse
import json
import os
import sys
import urllib.error
import urllib.request

BASE = os.environ.get("RAMCONNECT_AGENT_URL", "http://127.0.0.1:8765")
TOKEN = os.environ.get("RAMCONNECT_AGENT_TOKEN", "")

def call(path, payload=None):
    if len(TOKEN) < 32:
        raise SystemExit("Set RAMCONNECT_AGENT_TOKEN to the same 32+ character token as the target agent.")
    data = None if payload is None else json.dumps(payload).encode()
    req = urllib.request.Request(BASE + path, data=data, method="GET" if payload is None else "POST",
        headers={"Authorization": "Bearer " + TOKEN, "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=20) as response:
            return json.loads(response.read())
    except urllib.error.HTTPError as exc:
        detail = exc.read().decode("utf-8", "replace")
        raise SystemExit(f"Agent returned HTTP {exc.code}: {detail}")
    except urllib.error.URLError as exc:
        raise SystemExit(f"Cannot reach agent at {BASE}: {exc}")

def main():
    parser = argparse.ArgumentParser(description="Control your paired desktop through an SSH tunnel.")
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("status")
    move = sub.add_parser("move"); move.add_argument("x", type=int); move.add_argument("y", type=int)
    click = sub.add_parser("click"); click.add_argument("x", type=int); click.add_argument("y", type=int); click.add_argument("--button", choices=["left","right","middle"], default="left")
    typing = sub.add_parser("type"); typing.add_argument("text")
    hotkey = sub.add_parser("hotkey"); hotkey.add_argument("keys", nargs="+")
    app = sub.add_parser("open-app"); app.add_argument("name")
    shot = sub.add_parser("screenshot"); shot.add_argument("--output", default="ramconnect-screen.jpg")
    sub.add_parser("stop")
    args = parser.parse_args()
    if args.command == "status":
        result = call("/health")
    elif args.command == "move":
        result = call("/action", {"action":"move","x":args.x,"y":args.y})
    elif args.command == "click":
        result = call("/action", {"action":"click","x":args.x,"y":args.y,"button":args.button})
    elif args.command == "type":
        result = call("/action", {"action":"type","text":args.text})
    elif args.command == "hotkey":
        result = call("/action", {"action":"hotkey","keys":args.keys})
    elif args.command == "open-app":
        result = call("/action", {"action":"open_app","name":args.name})
    elif args.command == "stop":
        result = call("/action", {"action":"stop"})
    else:
        result = call("/action", {"action":"screenshot"})
        import base64
        with open(args.output, "wb") as file:
            file.write(base64.b64decode(result["result"]["base64"], validate=True))
        result = {"saved": os.path.abspath(args.output), "width": result["result"]["width"], "height": result["result"]["height"]}
    print(json.dumps(result, indent=2))

if __name__ == "__main__":
    main()
