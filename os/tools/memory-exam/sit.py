"""Feeds the events into an empty S+B memory, in order and at their times, then asks each question by itself at the log's end.
sit.py EVENTS QUESTIONS OUTFOLDER [--most N]   Prints counts alone; the words stay in OUTFOLDER."""
import collections, json, os, re, shutil, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mem
os.umask(0o077)
EVENTS, QUESTIONS, OUT = sys.argv[1:4]
most = int(sys.argv[sys.argv.index("--most") + 1]) if "--most" in sys.argv else None
events = [json.loads(line) for line in open(EVENTS)][:most]
questions = [json.loads(line) for line in open(QUESTIONS)]
END = 1798858475000 if most is None else events[-1]["at"] + 1000  # 2 January 9:54:35, the log's last row
if most is None: assert 0 <= END + 1000 - events[-1]["at"] < 86400000, (END, events[-1]["at"])
folder = os.path.join(OUT, "memory")
if os.path.exists(folder): raise SystemExit(f"{folder} is there already: it must begin empty")
run = tempfile.mkdtemp(prefix="xm", dir="/private/tmp")
m = mem.Memory(folder, run, events[0]["at"] - 1000)
C, rows_of, line_of, notes, began = collections.Counter(), {}, {}, {}, time.time()
def good(op, got):
    ok = not got.get("failed") and got.get("ok", got.get("taken")) is not False
    C[f"{op} {'in' if ok else 'not in: ' + str(got.get('failed') or got.get('error') or got.get('why'))[:60]}"] += 1
    return ok
try:
    for e in events:
        at, op = e["at"], e["op"]
        m.at(at)
        if op == "append":
            got = m.remember({"op": "append", "at_unix_ms": at, "heard": e["heard"], "said": e["said"]})
            if good(op, got): line_of[e["line"]] = (got["id"], at); rows_of[got["id"]] = {"rows": e["rows"], "whose": e["whose"]}
        elif op == "found":
            if e["line"] not in line_of: C["found: its line isn't in"] += 1; continue
            i, then = line_of[e["line"]]
            if good(op, m.remember({"op": "found", "id": i, "at_unix_ms": then, "text": e["text"]})): rows_of[i]["rows"] = rows_of[i]["rows"] + e["rows"]
        elif op == "remember":
            got = m.remember({"op": "remember", "at_unix_ms": at, "text": e["text"]})
            if good(op, got) and got.get("id"): rows_of[f"k{got['id']}"] = {"rows": e["rows"], "whose": None}
        elif op == "wish": good(op, m.remember({"op": "asked", "at_unix_ms": at, "text": e["text"]}))
        elif op == "note":
            if good(op, m.note({"id": e["id"], "cause": e["cause"], "what": e["text"]})): notes[e["text"]] = e["rows"]
    print("fed", dict(C), round(time.time() - began), "s", flush=True)
    # As the log left it, before a question: a clean copy for the lamp; the questions go to the other, by a memory begun anew.
    m.at(END); time.sleep(3); m.end()
    shutil.copytree(folder, os.path.join(OUT, "pai-memory-filled"))
    run = tempfile.mkdtemp(prefix="xm", dir="/private/tmp"); m = mem.Memory(folder, run, END); time.sleep(2)
    with open(os.path.join(OUT, "found.jsonl"), "w") as out:
        for q in questions:
            t = time.monotonic(); got = m.find(q["q"], None, END); ms = round((time.monotonic() - t) * 1000)
            if got.get("failed"): row = {"id": q["id"], "q": q["q"], "failed": got["failed"], "ms": ms}
            else:
                raw = got.pop("raw"); ids = []
                for entry in raw.get("entries") or []:
                    ids += rows_of.get(entry.get("id") if entry.get("kind") == "exchange" else f"k{entry.get('id')}", {}).get("rows", [])
                standing = [r for text, rows in notes.items() if text in got["standing"] for r in rows]
                row = {"id": q["id"], "q": q["q"], "now_ms": END, **got, "rows": ids, "standing_rows": standing, "ms": ms,
                       "whose": {str(e["id"]): rows_of[e["id"]]["whose"] for e in raw.get("entries") or [] if e.get("kind") == "exchange" and e.get("id") in rows_of}}
            out.write(json.dumps(row, ensure_ascii=False) + "\n")
finally: m.end()
rows = [json.loads(line) for line in open(os.path.join(OUT, "found.jsonl"))]
mid = lambda v: sorted(v)[len(v) // 2] if v else None
print("questions", len(rows), "failed", sum("failed" in r for r in rows), "with a find", sum(bool(r.get("thinking_back")) for r in rows), "whole", sum(r.get("whole_ok") is True for r in rows))
print("entries, middle and most", mid([r.get("brought", 0) for r in rows]), max(r.get("brought", 0) for r in rows), "| letters found, middle", mid([len("\n".join(r.get("thinking_back", []))) for r in rows]), "| letters standing", mid([len(r.get("standing", "")) for r in rows]), "| ms", mid([r["ms"] for r in rows]), max(r["ms"] for r in rows))
print("run folder", run)
