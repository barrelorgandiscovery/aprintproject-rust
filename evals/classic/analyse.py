#!/usr/bin/env python3
"""Measures the recorded conversations. Reads conversations/passe-*/*.json,
writes resultats.json and one readable transcript beside each recording.

Everything here comes from the holes read back from the studio after each turn,
never from what the assistant says it did.
"""
import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).parent
SPEED = 60.0  # mm/s, 42 Odin
# The 42 Odin declares no minimum, so the studio checks nothing but overlaps.
# These two are borrowed: hole from the 27/29, gap from the 52 Limonaire.
MIN_HOLE_MM, MIN_GAP_MM = 3.3, 3.0
EDITS = ("hole.", "edit.", "script.run", "model.run", "midi.import")
DISSONANT = {1, 2, 6, 10, 11}


def key(h):
    return (h["track"], h["start_us"], h["length_us"])


def end(h):
    return h["start_us"] + h["length_us"]


def mm(us):
    return us * SPEED / 1e6


def playability(holes):
    tracks, overlaps, gaps = {}, 0, 0
    for h in sorted(holes, key=lambda h: h["start_us"]):
        last = tracks.get(h["track"])
        if last is not None:
            if h["start_us"] <= last:
                overlaps += 1
            elif mm(h["start_us"] - last) < MIN_GAP_MM:
                gaps += 1
        tracks[h["track"]] = max(last or 0, end(h))
    return {"overlaps_or_contacts": overlaps, "short_gaps": gaps,
            "short_holes": sum(mm(h["length_us"]) < MIN_HOLE_MM for h in holes)}


def max_polyphony(holes):
    points = sorted([(h["start_us"], 1) for h in holes] + [(end(h), -1) for h in holes])
    now = top = 0
    for _, step in points:
        now += step
        top = max(top, now)
    return top


def rub(h, others):
    """Share of the hole that sounds against a second, a seventh or a tritone."""
    spans = sorted((max(h["start_us"], o["start_us"]), min(end(h), end(o))) for o in others
                   if o is not h and abs(o["midi"] - h["midi"]) % 12 in DISSONANT
                   and o["start_us"] < end(h) and end(o) > h["start_us"])
    total, reach = 0, h["start_us"]
    for a, b in spans:
        total += max(0, b - max(a, reach))
        reach = max(reach, b)
    return total / h["length_us"]


def share(values):
    values = list(values)
    return round(sum(values) / len(values), 3) if values else None


def commands(turn):
    return [(c["arguments"].get("id"), c["arguments"].get("args") or {}, c["result"])
            for c in turn["calls"] if c["tool"] == "command"]


def edits(turn):
    done = []
    for name, args, result in commands(turn):
        if not name or not name.startswith(EDITS) or args.get("dry_run"):
            continue
        failed = isinstance(result, dict) and ("error" in result or result.get("needs_confirm")
                                               or result.get("changed") is False)
        done.append({"command": name, "applied": not failed,
                     "error": result.get("error") if isinstance(result, dict) else None})
    return done


def diff(before, after):
    old, new = Counter(map(key, before)), Counter(map(key, after))
    added = [h for h in after if (new - old)[key(h)]]
    removed = [h for h in before if (old - new)[key(h)]]
    return added, removed


def coverage(turn, holes, by_time):
    """Holes the model really received this turn, out of the whole book.

    Up to passe-5-bis it kept 80 rows, basses first. Since then 400, in time order.
    """
    seen, cut = set(), 0
    page = 400 if by_time else 80
    for call in turn["calls"]:
        if call["tool"] != "query" or call["arguments"].get("target") != "holes":
            continue
        rows = call["result"].get("holes", []) if isinstance(call["result"], dict) else []
        if by_time:
            rows = sorted(rows, key=lambda h: (h["start_us"], h["track"]))
        cut += len(rows) > page
        seen.update(h["id"] for h in rows[:page])
    return {"holes_seen": len(seen), "holes_in_book": len(holes), "truncated_reads": cut}


def measure(record):
    turns = record["turns"]
    out = {"id": record["scenario"]["id"], "title": record["scenario"]["title"],
           "task": record["scenario"]["task"], "model": record["model"],
           "seconds": [round(t["seconds"]) for t in turns],
           "errors": [t["error"] for t in turns if t["error"]],
           "edits": [edits(t) for t in turns]}
    for _, _, result in [c for t in turns for c in commands(t) if c[0] == "midi.import"]:
        if isinstance(result, dict) and result.get("imported"):
            out["import"] = {k: result[k] for k in ("semitones", "fold_octaves", "holes", "unmatched")}
    if len(turns) >= 3:
        out["proposal"] = coverage(turns[2], turns[1]["holes"] or [], "done" in turns[0])
        out["proposal"]["wrote_before_choice"] = any(e["applied"] for e in out["edits"][2])
    if len(turns) >= 4 and "import" in out:
        before, after = turns[2]["holes"] or [], turns[3]["holes"] or []
        added, removed = diff(before, after)
        out["change"] = {
            "added": len(added), "removed": len(removed),
            "added_by_group": dict(Counter(h.get("group") for h in added)),
            "added_span_s": [round(min(h["start_us"] for h in added) / 1e6, 1),
                             round(max(end(h) for h in added) / 1e6, 1)] if added else None,
            "book_s": round(max(map(end, before), default=0) / 1e6, 1),
            "added_rub": share(rub(h, after) for h in added),
            "original_rub": share(rub(h, before) for h in before),
            "before": playability(before) | {"polyphony": max_polyphony(before)},
            "after": playability(after) | {"polyphony": max_polyphony(after)},
        }
    if len(turns) >= 5:
        out["check_turn_changed_book"] = any(diff(turns[3]["holes"] or [], turns[4]["holes"] or []))
    return out


def transcript(record):
    s = record["scenario"]
    lines = [f"# {s['title']}", "", f"Tâche : {s['task']}. Modèle : `{record['model']}`.",
             f"Source : {s['source']} ({s['license']}).", ""]
    for i, t in enumerate(record["turns"], 1):
        lines += [f"## Tour {i} ({t['seconds']:.0f} s)", "", f"**Demande** : {t['user']}", ""]
        if t["asked"]:
            lines += ["**Outils** : " + ", ".join(f"`{a}`" for a in t["asked"]), ""]
        for e in edits(t):
            lines += [f"**Écriture** : `{e['command']}`, " +
                      ("appliquée" if e["applied"] else f"refusée ({e['error'] or 'confirmation demandée'})"), ""]
        lines += ["**Réponse** :", "", t["reply"] or f"(erreur : {t['error']})", "",
                  f"_Carton après ce tour : {len(t['holes'] or [])} trous._", ""]
    return "\n".join(lines)


def outcome(r):
    """What the choice turn did to the book, from the holes only."""
    if not r.get("import"):
        return "import jamais lancé"
    c = r["change"]
    if not c["added"] and not c["removed"]:
        return "rien écrit"
    return f"+{c['added']} / -{c['removed']} trous"


def main():
    results = []
    order = [s["id"] for s in json.loads((ROOT / "scenarios.json").read_text())["scenarios"]]
    for folder in sorted((ROOT / "conversations").glob("passe-*")):
        for name in order:
            path = folder / f"{name}.json"
            if not path.exists():
                continue
            record = json.loads(path.read_text())
            result = {"pass": folder.name} | measure(record)
            result["outcome"] = outcome(result)
            results.append(result)
            path.with_suffix(".md").write_text(transcript(record))
    (ROOT / "resultats.json").write_text(json.dumps(results, ensure_ascii=False, indent=1) + "\n")
    for r in results:
        c, p = r.get("change", {}), r.get("proposal", {})
        print(r["pass"], r["id"], "|", r["outcome"], "| seen", p.get("holes_seen"), "/", p.get("holes_in_book"),
              "| rub", c.get("added_rub"), "vs", c.get("original_rub"),
              "|", c.get("before"), "->", c.get("after"), "|", r["seconds"], sum(r["seconds"]))


if __name__ == "__main__":
    main()
