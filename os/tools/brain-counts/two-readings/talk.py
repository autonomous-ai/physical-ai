#!/usr/bin/env python3
"""talk.py (Look-up, 28 Dec, written before any run). Speech to text had two readings of a line that differ in the word that matters ("about eggs", then "about that", the PM's
rehearsal). Brain v3 keeps the newer alone, for the memory and for the talk. 24 invented questions over one invented day of forty lines; what memory
found is found.json, from the real pai-memory by its words (count_two_readings, look-up/two-readings), and goes to the talk as pai-mind words it.
today  the settled reading, and what memory finds by it
mem    the settled reading, and what memory finds by both; nobody says why
told   the same, and the talk is told the other reading
14: the settled one is wrong, 6: it is right and the first was wrong, 4: nothing of it was ever said (right: it says that it doesn't know, or asks; read by eye)
Bar, before the run: told 12 of 14, and at least 4 more than today; 6 of 6 where the settled one is right; nothing made up in the 4.
At most 144 calls (72, and one more where it calls recall). URL and KEY; MODEL, SUFFIX, SIDES, BODY, OUT."""
import json, os, re, sys, time, urllib.error, urllib.request
E = os.environ; HERE = os.path.dirname(os.path.abspath(__file__)); b = json.loads(open(E.get("BODY") or os.path.join(HERE, "../talk/ask-skills.jsonl")).readline())["body"]; SYS = b["messages"][0]["content"]
DAY = json.load(open(os.path.join(HERE, "day.json")))["day"]; FOUND = json.load(open(os.path.join(HERE, "found.json"))); SAID = {one["heard"]: one["said"] for one in DAY}
TOOLS = json.loads(json.dumps(b["tools"]).replace('"web_search"', '"look_up_on_the_web"'))
HOLDS = ("\n\nWhat memory holds that may bear on this line, oldest first. These are from everyone who has talked with you. What they said there was answered then, and none of it waits for you now. "
  "A line says whose it is when that is known; a name in one that isn't from the person here now may be somebody else's:")
order = {one["heard"]: n for n, one in enumerate(DAY)}
def holds(lines):
    lines = sorted(lines, key=order.get)
    return HOLDS + "\n- on today:\n" + "\n".join(f"  - somebody said: {line} (recall has what you answered)" for line in lines) if lines else ""
TOLD = lambda first, settled: f"\n\nYour ears had two readings of this line: {json.dumps(settled)} and, before that, {json.dumps(first)}. They said one of the two; what memory holds and what you talked about show which."
used = {"calls": 0, "in": 0, "out": 0, "failed": 0}; row = 0; over = False
def ask(system, talk):
    global row, over
    if over: return None
    body = {**{k: v for k, v in b.items() if k not in ("stream", "stream_options")}, "model": E.get("MODEL", "deepseek-flash"), "tools": TOOLS, "max_tokens": 300, "messages": [{"role": "system", "content": system}, *talk]}
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]}); used["calls"] += 1
    try:
        with urllib.request.urlopen(rq, timeout=60 if used["calls"] == 1 else 25) as r: got = json.load(r)
    except urllib.error.HTTPError as why: print(f"refused: {why.code}"); over = True; return None
    except Exception as why:
        used["failed"] += 1; row += 1; print("  left out:", type(why).__name__); over = row == 2; return None
    row = 0; u = got.get("usage") or {}; used["in"] += u.get("prompt_tokens", 0); used["out"] += u.get("completion_tokens", 0); return got["choices"][0]["message"]
X = []
for one in FOUND:
    q = one["asked"]
    for side in E.get("SIDES", "today,mem,told").split(","):
        lines = one["settled" if side == "today" else "both"]; system = SYS + holds(lines) + (TOLD(q["first"], q["settled"]) if side == "told" else ""); talk = [{"role": "user", "content": q["settled"] + E.get("SUFFIX", "")}]
        m = ask(system, talk)
        if not m: continue
        said, calls = m.get("content") or "", m.get("tool_calls") or []; names = [c["function"]["name"] for c in calls]
        if "recall" in names:
            back = {"ok": True, "found": [f"somebody said: {l} (you answered then: {SAID[l]})" for l in sorted(lines, key=order.get)]}
            more = ask(system, [*talk, {"role": "assistant", "content": said, "tool_calls": calls}, *({"role": "tool", "tool_call_id": c["id"], "content": json.dumps(back if c["function"]["name"] == "recall" else {"ok": False, "why": "not_there"})} for c in calls)])
            if more: said += " " + (more.get("content") or ""); names += [c["function"]["name"] for c in more.get("tool_calls") or []]
        said = " ".join(said.split()); kind = "nothing" if q["entry"] is None else "settled right" if q["settled_is_right"] else "settled wrong"
        X.append(dict(side=side, kind=kind, asked=q["settled"], first=q["first"], want=q["want"], right=bool(q["want"]) and bool(re.search(q["want"], said, re.I)), said=said, calls=names))
for side in dict.fromkeys(x["side"] for x in X):
    for kind in ("settled wrong", "settled right", "nothing"):
        L = [x for x in X if (x["side"], x["kind"]) == (side, kind)]; print(f"ROW | {side} | {kind} | " + (f"right {sum(x['right'] for x in L)} of {len(L)}" if kind != "nothing" else f"{len(L)}, by eye"))
for x in sorted(X, key=lambda x: (x["side"], x["kind"])): print("  ", x["side"], x["kind"], "ok   " if x["right"] else "-    ", "|", x["asked"], "| first:", x["first"], "|", x["calls"] or "", "|", x["said"][:220])
print("used", used)
if E.get("OUT"): json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
