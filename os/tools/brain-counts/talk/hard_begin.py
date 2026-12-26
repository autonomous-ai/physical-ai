"""hard_begin.py (core-loop-m2, 26 Dec, 17:08, before any run). tests-9674's twenty for `when` (hard-26dec.json, begin_at), Saturday 16:50, on Rooms 16's 79d421d770 text (side "mine" of skill_when.py). Up to three rounds, so that a list or a question can come first; a call is told as done. Read by eye against each case's `right`. OUT, RUNS."""
import json, os, re
D = os.path.dirname(os.path.abspath(__file__)); src = open(D + "/skill_when.py").read(); exec(src[:src.index("SIDES = ")])
S = re.sub(r"It is 6:33 in the evening, Friday 25 December 2026\. Said aloud: six thirty-three in the evening\.", "It is 4:50 in the afternoon, Saturday 26 December 2026. Said aloud: ten to five in the afternoon.", S); assert "4:50" in S
C = json.load(open(D + "/hard-26dec.json"))["begin_at"]; R = []
def agent(tools):
    if not os.environ.get("AGENT"): return tools
    t = json.loads(json.dumps(tools)); w = tool("mine")["function"]["parameters"]["properties"]["when"]
    for f in t:
        f = f["function"]
        if f["name"] == "start_agent_task": f["parameters"]["properties"]["when"] = w; f["description"] += " To look something up on the web later or again and again, start it with its when."
    return t
if os.environ.get("ONLY"): C = [c for c in C if str(c["n"]) in os.environ["ONLY"].split(",")]
for _ in range(int(os.environ.get("RUNS", "1"))):
    for c in C:
        m = [{"role": "system", "content": S}, {"role": "user", "content": c["line"]}]; said = []; calls = []
        for k in range(3):
            a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "tools": agent(with_words(b["tools"], os.environ.get("SIDE", "mine"))) + [tool("mine")], "messages": m})
            if not a: said.append(f"!{why}"); break
            if a[0].strip(): said.append(" ".join(a[0].split()))
            calls += [(n, x) for n, x in a[1]]
            if not a[1] or (a[0].strip() and all(n in ("start_agent_task", "start_skill", "set_reminder", "set_timer", "repeat_reminder") for n, _ in a[1])): break
            m += [{"role": "assistant", "content": a[0] or None, "tool_calls": [dict(id=f"c{k}{i}", type="function", function=dict(name=n, arguments=x or "{}")) for i, (n, x) in enumerate(a[1])]}] + [{"role": "tool", "tool_call_id": f"c{k}{i}", "content": json.dumps({"ok": True, "reminders": []} if n == "list_reminders" else {"ok": True, "found": []} if n == "recall" else {"ok": True, "state": "started"} if n == "start_skill" else {"ok": True, "state": "done"})} for i, (n, x) in enumerate(a[1])]
        R.append(dict(n=c["n"], line=c["line"], right=c["right"], said=said, calls=calls))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for r in R: print(r["n"], "|", r["line"], "| RIGHT:", r["right"], "| SAID:", " // ".join(r["said"])[:260], "| CALLS:", [(n, x[:230]) for n, x in r["calls"]])
