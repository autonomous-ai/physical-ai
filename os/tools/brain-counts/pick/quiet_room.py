"""quiet_room.py (core-loop-m2, 25 Dec): does the thinking still copy its last thought when the history doesn't show it?
The laptop team's saved requests from one quiet room (ROOM=requests.jsonl.gz, branch v3-tester/quiet-room-requests, 81fbd129d8), asked again.
Sides, all about the thinking's own EARLIER records, nothing else in the request changes:
  asked     as it was sent
  thought   the `thought:` lines left out (the laptop team's own second body)
  words     `thought:`, `awareness:` and `my notes:` left out
  norecord  a record whose `actions:` was none left out whole (near to what Mood 2's 9169417629 builds, without its line about the quiet)
LINES=36 of the long row (38 to 239), evenly spread. One call at a time, each answer saved at once. SCORE=file counts again. FAKE=1 asks nobody.
Counted: the thought word for word the one of the step before, the same `awareness`, an act chosen, something said, a whole record."""
import collections, gzip, json, os, re, sys, time, urllib.request
SHOW = os.environ.get("SHOW", "asked,thought,words,norecord").split(","); OUT = os.environ.get("OUT", "quiet_room.json")
field = lambda t, k: (re.search(rf"^{k}:[ \t]*(.*)$", t, re.M) or [0, ""])[1].strip()

def body(line, side):
    b = json.loads(line["asked_without_thoughts" if side == "thought" else "asked"]); b["stream"] = False
    if side in ("words", "norecord"):
        out = []
        for m in b["messages"]:
            m = dict(m)
            if m["role"] == "assistant":
                if side == "norecord" and field(m["content"], "actions") in ("none", ""): continue
                if side == "words": m["content"] = "\n".join(l for l in m["content"].split("\n") if not l.startswith(("thought:", "awareness:", "my notes:")))
            if out and out[-1]["role"] == m["role"] == "user" and isinstance(m["content"], str): out[-1]["content"] += "\n\n" + m["content"]
            else: out.append(m)
        b["messages"] = out
    return b

def ask(b):
    if os.environ.get("FAKE"): return [m["content"] for m in b["messages"] if m["role"] == "assistant"][-1:] and "thought: x\nactions: none" or "thought: y\nactions: none"
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(b).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    return json.load(urllib.request.urlopen(q, timeout=40))["choices"][0]["message"]["content"] or ""

def table(R):
    print("| Side | Asked | Thought word for word the last one | Same awareness | Different thoughts | An act or a word | Not a whole record |\n|---|---:|---:|---:|---:|---:|---:|")
    for s in SHOW:
        q = [r for r in R if r["side"] == s]
        if q: print(f"| {s} | {len(q)} | {sum(field(r['got'], 'thought') == field(r['before'], 'thought') for r in q)} | {sum(field(r['got'], 'awareness') == field(r['before'], 'awareness') for r in q)} | {len({field(r['got'], 'thought') for r in q})} | {sum(field(r['got'], 'actions') not in ('none', '') for r in q)} | {sum(not field(r['got'], 'thought') or not re.search('^actions:', r['got'], re.M) for r in q)} |")

if os.environ.get("SCORE"): table(json.load(open(os.environ["SCORE"]))); sys.exit()
L = [json.loads(l) for l in gzip.open(os.environ["ROOM"], "rt")]; n = int(os.environ.get("LINES", 36)); at = [38 + round(i * 200 / max(1, n - 1)) for i in range(n)]
R, failed = [], collections.Counter()
for i in at:
    for s in SHOW:
        t = time.time()
        try: got = ask(body(L[i], s))
        except Exception as e:
            failed[type(e).__name__] += 1
            if sum(failed.values()) >= 3: print("three failed, I stop:", dict(failed)); table(R); sys.exit(1)
            continue
        R.append({"line": i + 1, "side": s, "got": got, "before": L[i - 1]["answered"], "s": round(time.time() - t, 2)}); json.dump(R, open(OUT, "w"))
print(len(R), "answers, failed", dict(failed)); table(R)
for s in SHOW:
    print("--", s); [print("  ", c, t[:150]) for t, c in collections.Counter(field(r["got"], "thought") for r in R if r["side"] == s).most_common(5)]
