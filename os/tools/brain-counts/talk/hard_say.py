"""hard_say.py (core-loop-m2, 26 Dec, 17:14, before any run). tests-9674's twenty for the words in the call (hard-26dec.json), on a small stage that keeps the state named in `before`: light, volume, timers, reminders, how it stands. now: 9f560f5e4b's opening and functions. next: 1d55bdd358's, words and `now` as in its code. Up to five rounds. The end state and every word are read by eye against `right`. SIDES, OUT, ONLY."""
import json, os, re, sys
D = os.path.dirname(os.path.abspath(__file__))
NEXT = os.environ.get("NOW") or "They heard you say this as you did it. If they asked for something else too, go on with that now. If this was all, write only [quiet]."
os.environ["OPEN"] = "When someone asks you to do something one of your functions does, you call it: what they hear as you do it goes into its `say`, and with nothing called nothing is done, whatever you say. When they ask for more than one thing, you call them all at once."
import say_stream_lib as l, say_with_it as w
from say_more_tools import tools

ST = {1: dict(light=60), 2: {}, 3: dict(light=100), 4: dict(t=[("pasta", 240), ("rice", 660)]), 5: dict(r=[("call Mum", "18:00"), ("bins", "19:00"), ("bath", "20:00")]), 6: {}, 7: {}, 8: dict(vol=50), 9: dict(vol=50), 10: dict(t=[("eggs", 60)]), 11: dict(light=60), 12: {}, 13: {}, 14: dict(t=[("first pot", 480)]), 15: dict(t=[("tea", 120), ("cake", 1500), ("laundry", 2400)]), 16: dict(pose="bent down"), 17: dict(light=60), 18: dict(light=100), 19: dict(ring="bins"), 20: {}}
def told(s):
    o = [f"Your light: on, {s['light']}%." if "light" in s else "", f"Your volume: {s['vol']}%." if "vol" in s else "", f"A reminder is ringing now: {s['ring']}." if s.get("ring") else ""]
    return "\n".join(x for x in o if x)
def act(s, n, a, did):
    T = s.setdefault("t", []); Q = s.setdefault("r", [])
    if n == "list_reminders": return {"ok": True, "timers": [dict(id=f"t{i+1}", text=x, seconds_left=y) for i, (x, y) in enumerate(T)], "reminders": [dict(id=f"r{i+1}", text=x, at=y) for i, (x, y) in enumerate(Q)]}
    did.append((n, a))
    if n == "see": return {"ok": True, "seen": "a desk with a lamp's own round foot, a blue cup on the left, a person in a green jumper with short hair, smiling"}
    if n == "recall": return {"ok": True, "found": []}
    if n == "the_time": return {"ok": True, "time": "18:33"}
    if n == "set_timer": T.append((a.get("text") or a.get("label") or "", a.get("seconds"))); return {"ok": True, "id": f"t{len(T)}", "seconds": a.get("seconds")}
    if n == "cancel_reminder": return {"ok": True, "cancelled": a}
    return {"ok": True, "state": "done"}
def prior(c):
    return [{"role": "user", "content": "Set a timer for eight minutes for the first pot."}, {"role": "assistant", "content": "Eight minutes for the first pot, it's running."}] if c["n"] == 14 else []
C = json.load(open(D + "/hard-26dec.json"))["words_in_the_call"]; R = []
if os.environ.get("ONLY"): C = [c for c in C if str(c["n"]) in os.environ["ONLY"].split(",")] * int(os.environ.get("RUNS", "1"))
for c in C:
    for side in os.environ.get("SIDES", "now,next").split(","):
        st = json.loads(json.dumps(ST[c["n"]])); did = []; out = []; say = side == "next"; sysm = (w.S + w.SET); sysm = sysm.replace(w.OLD, os.environ["OPEN"]) if say and not os.environ.get("OLDOPEN") else sysm
        if "pose" in st: sysm = sysm.replace("Your body: standing, 100% up.", "Your body: bent down, 30% up.")
        if told(st): sysm = sysm.replace("The time\n", told(st) + "\n\nThe time\n", 1)
        m = [{"role": "system", "content": sysm}] + prior(c) + [{"role": "user", "content": c["line"]}]; T = json.loads(json.dumps(tools(side)))
        if say and os.environ.get("OPTIONAL"):
            for t in T:
                q = t["function"]["parameters"].get("required") or []
                if "say" in q: q.remove("say")
        if say and os.environ.get("FIELD"):
            for t in T:
                q = t["function"]["parameters"].get("properties") or {}
                if "say" in q: q["say"]["description"] = os.environ["FIELD"]
        for k in range(5):
            text, calls, *_ = l.go(m, T); says = list(dict.fromkeys(a.get("say") for _, a in calls if a.get("say"))); spoke = " ".join(text.split()); heard = spoke if spoke and spoke != "[quiet]" else " ".join(says) if says else ""; out.append(heard)
            if not calls: break
            res = [act(st, n, {p: v for p, v in a.items() if p != "say"}, did) for n, a in calls]
            for r, (n, a) in zip(res, calls):
                if say and n in w.DEEDS and a.get("say") and not spoke: r["now"] = NEXT
            if spoke and all(n in w.DEEDS for n, _ in calls): break
            m += [{"role": "assistant", "content": (spoke if spoke else " ".join(says)) or None, "tool_calls": [dict(id=f"c{k}{i}", type="function", function=dict(name=n, arguments=json.dumps({p: v for p, v in a.items() if p != "say"}))) for i, (n, a) in enumerate(calls)]}] + [{"role": "tool", "tool_call_id": f"c{k}{i}", "content": json.dumps(r)} for i, r in enumerate(res)]
        R.append(dict(n=c["n"], side=side, line=c["line"], right=c["right"], heard=[x for x in out if x], did=did))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for r in R: print(r["n"], r["side"], "|", r["line"], "| RIGHT:", r["right"], "| HEARD:", " >> ".join(r["heard"])[:330], "| DID:", [(n, json.dumps(a)[:110]) for n, a in r["did"]])
