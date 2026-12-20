#!/usr/bin/env python3
"""Drive a studio started with --mcp and save window pictures."""

import base64
import json
import pathlib
import sys
import time
import urllib.request

URL = "http://127.0.0.1:9090/mcp"
OUT = pathlib.Path(__file__).resolve().parents[1] / "images" / "mcp"
OUT.mkdir(parents=True, exist_ok=True)


def rpc(method, params=None, req_id=1):
    body = {"jsonrpc": "2.0", "id": req_id, "method": method, "params": params or {}}
    req = urllib.request.Request(
        URL,
        data=json.dumps(body).encode(),
        headers={
            "Content-Type": "application/json",
            "Accept": "application/json, text/event-stream",
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=20) as resp:
        raw = resp.read().decode()
    if raw.lstrip().startswith("event:") or raw.lstrip().startswith("data:"):
        for line in raw.splitlines():
            if line.startswith("data:"):
                raw = line[5:].strip()
                break
    return json.loads(raw)


def tool(name, arguments, req_id):
    result = rpc("tools/call", {"name": name, "arguments": arguments}, req_id)
    if "error" in result:
        raise RuntimeError(result["error"])
    payload = result["result"]
    texts, images = [], []
    for item in payload.get("content", []):
        if item.get("type") == "text":
            texts.append(item.get("text", ""))
        elif item.get("type") == "image":
            images.append(item.get("data", ""))
    parsed = json.loads(texts[0]) if texts else {}
    return parsed, images


def save_png(name, images):
    if not images:
        raise RuntimeError(f"{name}: view returned no image")
    path = OUT / name
    path.write_bytes(base64.b64decode(images[0]))
    print(f"saved {path}")


def main():
    init = rpc(
        "initialize",
        {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "aprint-validate", "version": "0"},
        },
    )
    if "result" not in init:
        raise RuntimeError(init)
    names = [item["name"] for item in rpc("tools/list", {}, 2)["result"]["tools"]]
    if set(names) != {"query", "command", "view"}:
        raise RuntimeError(f"unexpected tools: {names}")
    print("tools:", ", ".join(sorted(names)))

    desk, _ = tool("query", {"target": "desk"}, 3)
    print("desk windows:", desk.get("windows"), "tool:", desk.get("tool"))
    _, images = tool("view", {"window": "studio", "include_image": True}, 4)
    save_png("01-studio-book.png", images)

    tool("command", {"id": "guide.highlight", "args": {"name": "Create tool"}}, 5)
    _, images = tool(
        "view",
        {"window": "studio", "include_image": True, "highlight": "Create tool"},
        6,
    )
    save_png("02-guide-highlight.png", images)

    tool("command", {"id": "window.scripts"}, 7)
    time.sleep(0.6)
    _, images = tool("view", {"window": "scripts", "include_image": True}, 8)
    save_png("03-scripts-window.png", images)

    tool("command", {"id": "window.model"}, 9)
    time.sleep(0.6)
    _, images = tool("view", {"window": "model", "include_image": True}, 10)
    save_png("04-model-editor.png", images)

    tool("command", {"id": "guide.clear"}, 11)
    print("validation passed")


if __name__ == "__main__":
    try:
        main()
    except Exception as err:
        print("validation failed:", err, file=sys.stderr)
        sys.exit(1)
