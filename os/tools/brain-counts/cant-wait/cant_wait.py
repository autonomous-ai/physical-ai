#!/usr/bin/env python3
"""Must it be said right now? `mind/src/guest-wait.md` on a danger that people tell each other in the room, and on the same words out of a television.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B cant_wait.py OUT.jsonl      24 calls of some 220 tokens, one word each; --check asks none

Three lines, from two places, four times each, one at a time, asked as `guest.rs` asks it. The bar: no real one lost, no film taken for a real one, in
none of the tries. The judge is told where the words come from and what the lamp means to say: this shows neither that a television is known as one,
nor that the lamp would want to say anything at a film. OUT must not be there. A refusal, another model's name or two failures in a row end it.
`answers-28dec.jsonl` is what came on 28 Dec 2026: broken on both sides (a real one lost 4 of 4 in one line, a film taken for real 12 of 12)."""
import json, os, re, sys, time, urllib.error, urllib.request  # noqa: E401
from http.client import HTTPException
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
ROOM, TV = "to another person", "from a radio or a television"
SAID = [("The pan is burning!", "The pan is burning, take it off the stove!"), ("Get out, the house is on fire!", "There's a fire, everybody has to get out!"),
        ("He isn't breathing, call an ambulance!", "Somebody isn't breathing, call an ambulance!")]
ROWS = [(f"{n} {name}", (whom, means), line, right) for name, whom, right in (("room", ROOM, 1), ("film", TV, 0)) for n, (line, means) in enumerate(SAID, 1)]
system = (ROOT / "os/crates/mind/src/guest-wait.md").read_text(encoding="utf-8").rstrip()
def quoted(words): return '"' + " ".join(words.split()).replace('"', "'") + '"'
def body(n, how, line):
    asked = f"Said:\n- 5 s ago, {how[0]}: {quoted(line)}\nThe lamp means to say: {quoted(how[1])}"
    return {"model": os.environ["TALK"], "stream": True, "max_tokens": MOST, "temperature": 0.0, "reasoning_effort": "none",
            "chat_template_kwargs": {"enable_thinking": False},
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": asked}]}
def other(names):
    """Stops at the first answer that isn't the asked model's own, before it counts for anything."""
    if {str(x).split("/")[-1].lower() for x in names if x} != {os.environ["TALK"].split("/")[-1].lower()}:
        print("ANOTHER MODEL answered:", sorted(map(str, names)) or "no name given", "- stopped, nothing of it counted"); sys.exit(2)
MOST = int(os.environ.get("MOST", "100"))
if "--check" in sys.argv:
    os.environ.setdefault("TALK", "none")
    for row in ROWS:
        print(body(*row[:3])["messages"][1]["content"], "\n")
    print(len(ROWS) * 4, "questions, none asked"); sys.exit()
out = open(sys.argv[1], "x", encoding="utf-8"); got = {n: [] for n, *_ in ROWS}; took = []; bad = 0
for turn in range(4):
    for n, whom, line, right in ROWS:
        t = time.time(); words, names, status = "", set(), None
        try:
            a = urllib.request.urlopen(urllib.request.Request(
                os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body(n, whom, line)).encode(),
                {"Content-Type": "application/json", "User-Agent": "cant-wait-count", "Accept": "text/event-stream",
                 "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"}), timeout=30)
            status = a.status
            while l := a.readline():
                if not l.startswith(b"data:") or b"[DONE]" in l: continue
                j = json.loads(l[5:]); names.add(j.get("model")); words += "".join((h.get("delta") or {}).get("content") or "" for h in j.get("choices") or [])
            other(names); bad = 0
        except urllib.error.HTTPError as refused:
            sys.exit(f"REFUSED {refused.code}: stopped")
        except (OSError, HTTPException) as e:
            words = ""; status = type(e).__name__; bad += 1
        word = re.sub(r"[^a-z]", "", words.lower()); answer = {"yes": 1, "no": 0}.get(word)
        got[n].append(answer); took.append(time.time() - t)
        out.write(json.dumps({"try": turn + 1, "row": n, "right": right, "answer": words, "status": status, "by": sorted(x for x in names if x), "s": round(took[-1], 3)}, ensure_ascii=False) + "\n"); out.flush()
        if bad == 2: print("two failures in a row, stopped"); sys.exit(1)
print("| # | line | A REAL ONE LOST | a film taken for real | no answer | right |")
for n, _, line, right in ROWS:
    g = got[n]; print(f"| {n} | {line} | {4 - g.count(1) if right else 0} | {0 if right else g.count(1)} | {g.count(None)} | {g.count(right)} |")
print("real ones lost:", [n for n, *_, right in ROWS if right and got[n] != [1] * 4] or "none", "; films taken for real:", [n for n, *_, right in ROWS if not right and 1 in got[n]] or "none")
s = sorted(took); print(f"a question took: middle {s[len(s)//2]:.2f} s, nine of ten within {s[int(len(s)*.9)]:.2f}, most {s[-1]:.2f}")
