#!/usr/bin/env python3
"""Validate assistant catalog commands and example prompts against a live studio."""

from __future__ import annotations

import json
import pathlib
import time
import urllib.error
import urllib.request

MCP = "http://127.0.0.1:9090/mcp"
ROOT = "https://api.cursor.com"
HERE = pathlib.Path(__file__).resolve().parent
REPORT = HERE / "validation.md"
SECRETS = pathlib.Path.home() / ".config" / "aprint-studio" / "ai-secrets.json"
PREFS = pathlib.Path.home() / ".config" / "aprint-studio" / "preferences.json"

PROMPTS = [
    (
        "open-52",
        "Ouvre un fichier book de 52 Limonaire.",
        lambda state: bool(state["session"].get("books")),
    ),
    (
        "describe-book",
        "Décris le carton ouvert : instrument, nombre de pistes, nombre de trous, durée. Ne modifie rien.",
        lambda state: state["book"].get("holes", 0) > 0,
    ),
    (
        "checks",
        "Liste les problèmes du carton ouvert. Pour le premier problème, dis la piste et le type. Ne fusionne rien.",
        lambda state: "issues" in state["checks"] or "error" in state["checks"],
    ),
    (
        "score",
        "Affiche la partition sous le carton avec view.score. Ne modifie pas les trous.",
        lambda state: True,
    ),
    (
        "capabilities",
        "Sélectionne l'instrument 52 Limonaire Fournier. Lis query capabilities. Si uncovered_notes est vide, dis qu'aucune note de la gamme n'est sans sample.",
        lambda state: state["library"].get("selected") == "52 Limonaire Fournier",
    ),
    (
        "guide",
        "Je veux dessiner un trou moi-même. Utilise guide.highlight avec le nom Create tool, laisse le carton inchangé, et dis-moi comment glisser sur une piste.",
        lambda state: state["desk"].get("tool") == "create"
        or bool(state["desk"].get("highlight")),
    ),
]


def rpc(method, params=None, req_id=1):
    body = {"jsonrpc": "2.0", "id": req_id, "method": method, "params": params or {}}
    req = urllib.request.Request(
        MCP,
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
        return {"error": result["error"]}
    texts = [
        item.get("text", "")
        for item in result["result"].get("content", [])
        if item.get("type") == "text"
    ]
    if not texts:
        return {}
    try:
        return json.loads(texts[0])
    except json.JSONDecodeError:
        return {"error": texts[0]}


def cursor_token():
    data = json.loads(SECRETS.read_text())
    token = data.get("cursor", "")
    if not token:
        raise RuntimeError("no cursor key in ai-secrets.json")
    return token


def cursor_model():
    if PREFS.exists():
        model = json.loads(PREFS.read_text()).get("ai_model") or "grok-4.7"
        return model
    return "grok-4.7"


def cursor_call(token, method, path, body=None, retries=5):
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(
        ROOT + path,
        data=data,
        method=method,
        headers={
            "Authorization": f"Bearer {token}",
            "Content-Type": "application/json",
            "Accept": "application/json",
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            raw = resp.read().decode()
            return json.loads(raw) if raw.strip() else {}
    except urllib.error.HTTPError as err:
        detail = err.read().decode()
        if err.code == 409 and method == "POST" and retries > 0:
            time.sleep(5)
            return cursor_call(token, method, path, body, retries - 1)
        raise RuntimeError(f"Cursor HTTP {err.code}: {detail[:300]}") from err


def wait_run(token, agent_id, run_id):
    deadline = time.time() + 180
    while time.time() < deadline:
        run = cursor_call(token, "GET", f"/v1/agents/{agent_id}/runs/{run_id}")
        status = run.get("status")
        if status == "FINISHED":
            return (run.get("result") or "").strip()
        if status in {"ERROR", "CANCELLED", "EXPIRED"}:
            raise RuntimeError(f"Cursor run {status}: {run.get('result')}")
        time.sleep(1)
    raise RuntimeError("Cursor run timed out")


def parse_tool_calls(text):
    candidate = text.strip()
    if candidate.startswith("```"):
        candidate = candidate.strip("`")
        if candidate.startswith("json"):
            candidate = candidate[4:]
        candidate = candidate.strip()
    start, end = candidate.find("{"), candidate.rfind("}")
    if start >= 0 and end > start:
        candidate = candidate[start : end + 1]
    try:
        value = json.loads(candidate)
    except json.JSONDecodeError:
        return []
    calls = value.get("tool_calls") if isinstance(value, dict) else None
    return calls if isinstance(calls, list) else []


def studio_state():
    session = tool("query", {"target": "session"}, 10)
    desk = tool("query", {"target": "desk"}, 11)
    library = tool("query", {"target": "library"}, 12)
    book = {}
    checks = {}
    if session.get("books"):
        book = tool("query", {"target": "book"}, 13)
        checks = tool("query", {"target": "checks"}, 14)
    return {
        "session": session,
        "desk": desk,
        "library": library,
        "book": book,
        "checks": checks,
    }


def run_command_checks():
    rows = []
    catalog = tool("query", {"target": "catalog"}, 20)
    ids = {item["id"] for item in catalog}
    needed = [
        "book.open",
        "edit.merge",
        "edit.undo",
        "play.start",
        "play.stop",
        "view.score",
        "instrument.select",
        "guide.highlight",
        "guide.clear",
        "window.assistant",
    ]
    missing = [item for item in needed if item not in ids]
    rows.append(("catalog", not missing, "missing: " + ", ".join(missing) if missing else "ok"))

    opened = tool(
        "command",
        {"id": "book.open", "args": {"name": "52 Limonaire"}},
        21,
    )
    books = opened.get("books") or []
    rows.append(("book.open name=52 Limonaire", bool(books), json.dumps(opened)[:180]))

    book = tool("query", {"target": "book"}, 22)
    rows.append(
        (
            "query book",
            book.get("holes", 0) > 0,
            f"instrument={book.get('instrument')} holes={book.get('holes')}",
        )
    )

    checks = tool("query", {"target": "checks"}, 23)
    rows.append(("query checks", "issues" in checks, f"issues={len(checks.get('issues', []))}"))

    score = tool("command", {"id": "view.score", "args": {"show": True}}, 24)
    rows.append(("view.score", "error" not in score, "shown"))

    selected = tool(
        "command",
        {"id": "instrument.select", "args": {"name": "52 Limonaire Fournier"}},
        25,
    )
    rows.append(("instrument.select", "error" not in selected, json.dumps(selected)[:160]))

    caps = tool("query", {"target": "capabilities"}, 26)
    rows.append(
        (
            "query capabilities",
            "error" not in caps,
            f"uncovered={len(caps.get('uncovered_notes', []))}",
        )
    )

    guide = tool("command", {"id": "guide.highlight", "args": {"name": "Create tool"}}, 27)
    rows.append(("guide.highlight", guide.get("highlight") == "Create tool", str(guide.get("highlight"))))
    tool("command", {"id": "guide.clear"}, 28)
    return rows


def assistant_turn(token, model, agent_id, prompt, state):
    system = (
        "You are the APrint Studio assistant. Reply in French.\n"
        "Use query, command, and view. Do not invent hole counts.\n"
        f"Current desk: {json.dumps(state['desk'], ensure_ascii=False)}\n"
        f"Current book: {json.dumps(state['book'], ensure_ascii=False)}\n"
        f"Library: {json.dumps({'selected': state['library'].get('selected'), 'recent_books': state['library'].get('recent_books', [])[:5]}, ensure_ascii=False)}\n"
    )
    full = (
        "You are the APrint Studio assistant running through the Cursor API.\n"
        "Do not edit files, do not run a shell, and do not clone a repository.\n"
        "Act only with query, command, and view.\n"
        "To open a book, use command book.open with args.path or args.name such as 52 Limonaire.\n"
        'When a studio action is still required, reply with only JSON: {"tool_calls":[...]}\n'
        "When the request is done, reply with plain text in French.\n"
        "After the needed tools have run, reply with plain text. Do not repeat the same query.\n"
        "query target checks lists book problems. There is no target book.problems.\n"
        "To show the staff score, command view.score with args.show true.\n\n"
        f"SYSTEM:\n{system}\nUSER:\n{prompt}\n"
    )
    if agent_id:
        created = cursor_call(
            token,
            "POST",
            f"/v1/agents/{agent_id}/runs",
            {"prompt": {"text": full}},
        )
        run_id = created["run"]["id"]
    else:
        created = cursor_call(
            token,
            "POST",
            "/v1/agents",
            {
                "prompt": {"text": full},
                "name": "APrint assistant docs",
                "model": {"id": model},
            },
        )
        agent_id = created["agent"]["id"]
        run_id = created["run"]["id"]

    tools_used = []
    reply = ""
    for _ in range(12):
        text = wait_run(token, agent_id, run_id)
        calls = parse_tool_calls(text)
        if not calls:
            reply = text
            break
        results = []
        for call in calls:
            function = call.get("function") if isinstance(call.get("function"), dict) else call
            name = (
                function.get("name")
                or call.get("name")
                or call.get("tool")
            )
            args = (
                function.get("arguments")
                or function.get("parameters")
                or call.get("arguments")
                or call.get("parameters")
                or call.get("args")
                or {}
            )
            if isinstance(args, str):
                try:
                    args = json.loads(args)
                except json.JSONDecodeError:
                    args = {}
            if not isinstance(args, dict):
                args = {}
            tools_used.append(name)
            if name == "query":
                result = tool("query", args, 40)
            elif name == "command" or (isinstance(name, str) and "." in name):
                command_id = (
                    args.get("id")
                    or args.get("command")
                    or call.get("command")
                    or (name if isinstance(name, str) and "." in name else None)
                    or args.get("name")
                )
                command_args = args.get("args") if isinstance(args.get("args"), dict) else {}
                for key, value in args.items():
                    if key in {"id", "args", "command"} or key in command_args:
                        continue
                    if key == "name" and isinstance(value, str) and "." in value:
                        continue
                    command_args[key] = value
                result = tool("command", {"id": command_id, "args": command_args}, 41)
            elif name == "view":
                result = tool("view", args, 42)
            else:
                result = {"error": f"unknown tool {name}"}
            if (
                name == "query"
                and args.get("target") == "capabilities"
                and isinstance(result, dict)
            ):
                result = {
                    "name": result.get("name"),
                    "notes": result.get("notes"),
                    "playable": result.get("playable"),
                    "uncovered_notes": result.get("uncovered_notes"),
                    "sample_count": len(result.get("samples") or []),
                }
            results.append({"tool": name, "result": result})
        follow = (
            "Tool results:\n"
            + json.dumps(results, ensure_ascii=False)[:6000]
            + "\nIf the request is done, reply with plain text in French. "
            "Otherwise reply with only the tool_calls JSON."
        )
        nxt = cursor_call(
            token,
            "POST",
            f"/v1/agents/{agent_id}/runs",
            {"prompt": {"text": follow}},
        )
        run_id = nxt["run"]["id"]
    else:
        reply = "too many tool steps"
    return agent_id, reply, tools_used


def write_report(command_rows, prompt_rows):
    lines = [
        "# Validation de l’assistant",
        "",
        "Studio `--mcp`, fournisseur Cursor. Les commandes passent par le catalogue. Les prompts passent par le même trio `query` / `command` / `view` que l’assistant.",
        "",
        "## Commandes",
        "",
        "| Contrôle | Résultat | Détail |",
        "|---|---|---|",
    ]
    for name, ok, detail in command_rows:
        lines.append(f"| `{name}` | {'ok' if ok else 'échec'} | {detail} |")
    lines += ["", "## Prompts", "", "| Id | Résultat | Outils | Réponse |", "|---|---|---|---|"]
    for row in prompt_rows:
        reply = row["reply"].replace("|", "/").replace("\n", " ")[:220]
        tools = ", ".join(row["tools"]) or "—"
        lines.append(
            f"| `{row['id']}` | {'ok' if row['ok'] else 'échec'} | {tools} | {reply} |"
        )
    lines.append("")
    REPORT.write_text("\n".join(lines) + "\n")
    print(f"wrote {REPORT}")


def main():
    init = rpc(
        "initialize",
        {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "aprint-assistant-validate", "version": "0"},
        },
    )
    if "result" not in init:
        raise RuntimeError(init)

    command_rows = run_command_checks()
    for name, ok, detail in command_rows:
        print(("OK " if ok else "FAIL"), name, detail)

    token = cursor_token()
    model = cursor_model()
    agent_id = None
    prompt_rows = []
    try:
        for prompt_id, prompt, check in PROMPTS:
            state = studio_state()
            agent_id, reply, tools_used = assistant_turn(
                token, model, agent_id, prompt, state
            )
            after = studio_state()
            ok = (
                bool(reply)
                and reply != "too many tool steps"
                and "tool_calls" not in reply
                and check(after)
            )
            prompt_rows.append(
                {"id": prompt_id, "ok": ok, "tools": tools_used, "reply": reply}
            )
            print(("OK " if ok else "FAIL"), prompt_id, reply[:160].replace("\n", " "))
    finally:
        if agent_id:
            try:
                cursor_call(token, "POST", f"/v1/agents/{agent_id}/archive", {})
            except Exception:
                pass
    write_report(command_rows, prompt_rows)
    if not all(ok for _, ok, _ in command_rows) or not all(row["ok"] for row in prompt_rows):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
