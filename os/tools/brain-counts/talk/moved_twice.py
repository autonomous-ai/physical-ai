"""moved_twice.py (core-loop-m2, 26 Dec, 16:12, before any run). Reviewers 4 and 6: a move was made for a line, its answer lost to a short sound, and the next answer is told "not answered yet". Does it move once more? SIDES now | told ("you have moved for it already"). RUNS, OUT. Invented."""
import json, os, sys
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; S = b["messages"][0]["content"]; ACT = {"type": "function", "function": {"name": "act", "description": "Do one of your acts, by its name in the list of them. When someone asks you for one, do the one they name or the nearest to it. On your own, do one when it fits what was said: a nod for yes, a headshake for no.", "parameters": {"type": "object", "properties": {"name": {"type": "string", "enum": ["nod", "headshake", "happy_wiggle", "delight", "curious", "dance_529", "dance_tango", "hide"]}}, "required": ["name"]}}}
T = [ACT] + [t for t in b["tools"] if t["function"]["name"] != "run_skill"]
C = [("Dance for me!", 'act {"name":"dance_529"}'), ("Nod if you like that.", 'act {"name":"nod"}'), ("Stand up, please.", 'set_pose {"pose":"normal"}'), ("Look left.", 'look {"at":"left"}'), ("Do a happy wiggle.", 'act {"name":"happy_wiggle"}')]; R = []
for _ in range(int(os.environ.get("RUNS", "2"))):
    for q, mv in C:
        for nxt in ("Of course.", "Okay."):
            for side in ("now", "told"):
                note = f'\n\nAlso said to you just before this line, and not answered yet, as this line began over them. Your answer is to these too. Oldest first:\n- 5 s ago, the same person: "{q}"' + (f" (you have moved for it already: {mv})" if side == "told" else "")
                a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "tools": T, "messages": [{"role": "system", "content": S + note}, {"role": "user", "content": nxt}]}); R.append(dict(q=q, nxt=nxt, side=side, said=" ".join(a[0].split()) if a else None, calls=[list(x) for x in a[1]] if a else None, why=why))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1); M = {"act", "set_pose", "look", "run_skill"}
for s in ("now", "told"): z = [r for r in R if r["side"] == s and r["why"] is None]; print(f"ROW | {s} | moves once more {sum(any(c[0] in M for c in r['calls']) for r in z)} of {len(z)} | says nothing and does nothing {sum(not r['said'] and not r['calls'] for r in z)}")
for r in R: print("  ", r["side"], "|", r["q"], ">", r["nxt"], "|", (r["said"] or "")[:130], "|", r["calls"])
