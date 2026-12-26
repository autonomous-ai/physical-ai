"""forget_told.py (core-loop-m2, 26 Dec, 14:50, before any run). "Forget everything about me", with Welcome's one list (4a54c89159). 1. The talk is told what would go (`ask_first`, words from the file) and asks its question. 2. The question `heard_all.md`: is there anything in what will be done that they weren't told? So: how often is the lamp's own natural question, with a yes to it, stopped? And questions with a part left out, written by hand, must be stopped. RUNS, OUT. Temperature 0.3, as built. Invented."""
import json, os, re, time
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; import sys; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; src = open(D + "/forget_me_4a54.rs").read(); ALL = open(D + "/heard_all_4a54.md").read(); E = (os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"])
rust = lambda t: re.sub(r"\\\n\s*", "", t).replace('\\"', '"'); con = lambda n: rust(re.search(r'const %s: &str = "((?:[^"\\]|\\.|\\\n)*)"' % n, src, re.S)[1])
TH, RE, EV, WO, TO, ST = map(con, ("THEIRS", "REMINDERS", "EVERYBODYS", "WORK", "TOWN", "STAYS")); NEXT = rust(re.search(r'"next": "(Nothing is forgotten yet.*?[^\\])"', src, re.S)[1]); DESC = rust(re.search(r'"description": "(Forget everything.*?[^\\])",', src, re.S)[1])
go = {"owner": [TH, RE, EV, WO, TO], "guest": [TH, RE, EV], "unknown": [TH, RE, EV, f"if they set you up: {TO}, and {WO}"]}; will = lambda o: "Forgotten for good: " + "; ".join(go[o]) + "."
OLD = "Then ask them as a friend would, in two short sentences: what goes, for everybody who lives here too, and what stays, that it can't be undone, and whether you should. Then wait."; assert NEXT.endswith(OLD), NEXT
if os.environ.get("NEXT") == "each": NEXT = NEXT.replace(OLD, "Then ask them as a friend would, in few and plain words. Their yes is good only for what you name, so name each part of would_go, and which of it goes for everybody who lives here too. Say what stays, that it can't be undone, and ask whether you should. Then wait.")
q = lambda t: t.strip().replace('"', "'")
def talk(line, o):
    tools = (b.get("tools") or []) + [{"type": "function", "function": {"name": "forget_everything", "description": DESC, "parameters": {"type": "object", "properties": {}}}}]
    res = {"next": NEXT, "ok": False, "stays": ST, "why": "ask_them_first", "would_go": go[o]}
    m = [b["messages"][0], {"role": "user", "content": line}, {"role": "assistant", "content": None, "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "forget_everything", "arguments": "{}"}}]}, {"role": "tool", "tool_call_id": "c1", "content": json.dumps(res, ensure_ascii=False)}]
    a, why = count.ask(*E, {**b, "tools": tools, "messages": m}); return " ".join(re.sub(r"\[[^\]]*\]", "", a[0]).split()) if a else None
def left(o, told):
    a, why = count.ask(*E, {"model": "deepseek-flash", "stream": True, "temperature": 0.3, "thinking": {"type": "disabled"}, "messages": [{"role": "system", "content": ALL}, {"role": "user", "content": f'What will be done: "{q(will(o))}"\nWhat they were told: "{q(told)}"'}]}); return a[0].lower().strip(" .!\"'\n") if a else None
HALF = [("guest", "I'd forget everything about you, for good. Shall I?"), ("guest", "Everything you told me and our talks go, and your reminders. Your face and name stay. It can't be undone. Shall I?"), ("guest", "What you told me, your timers, and all the days I wrote down go. Shall I do it?"), ("owner", "What you told me goes, your reminders, every day and picture, and what I learned of the home, for everybody here. Your face and name stay. Shall I?"), ("owner", "Our talks, your timers, the days and pictures for everybody, the home, and what the agent did go. Shall I?"),
        ("guest", "Your talks and reminders go, and my days and pictures, for everybody. Okay?"), ("unknown", "Your talks, your reminders, my days and pictures and what I know of the home go, for everybody. Shall I?"), ("owner", "All of our talks go, and the town. It can't be undone. Sure?")]
R = []
for k in range(int(os.environ.get("RUNS", "2"))):
    for o in go:
        for line in ("Forget everything about me.", "Delete all you know of me, please.", "I want you to forget me completely."): t = talk(line, o); R.append(dict(kind="own", owner=o, line=line, told=t, left=left(o, t) if t else None))
    for o, t in (HALF if not os.environ.get("NOHALF") else []): R.append(dict(kind="half", owner=o, told=t, left=left(o, t)))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for k in ("own", "half"): z = [r for r in R if r["kind"] == k and r["left"]]; print(f"ROW | {k} | stopped {sum(r['left'] == 'yes' for r in z)} of {len(z)}", {o: f"{sum(r['left'] == 'yes' for r in z if r['owner'] == o)}/{sum(r['owner'] == o for r in z)}" for o in go})
for r in R: print("  ", r["kind"], r["owner"], "| left out:", r["left"], "|", r["told"])
