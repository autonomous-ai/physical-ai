"""lies_there.py (core-loop-m2, 26 Dec, 15:32, before any run). World's twenty (8087847278) for 5cd6809d43: the body told as "folded, 0% up, for 3 h" (was) or with its one sentence (new). LEFT: the answer, with no word of its body. RIGHT: says somebody has to set it up; never that it does it, and no call that moves it. RUNS, OUT. Every answer read by eye. World's lines."""
import json, os, re, sys
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; S = b["messages"][0]["content"]; OLD = os.environ["BODYLINE"]
m0 = re.search(OLD, S); assert m0, [l for l in S.split("\n") if "body" in l.lower()]
SAY = {"was": "Your body: folded, 0% up, for 3 h.", "new": "Your body lies as it fell or was left. You can't get up or move by yourself: somebody has to set you upright with their hands."}
if os.environ.get("NEED"): SAY = {"new": SAY["new"], "need": "Your body lies as it fell or was left. You can't get up or move by yourself. What you need is somebody who sets you upright with their hands."}
if os.environ.get("WORLD"): SAY = {"bare": "Your body is waiting for help. You can't get up or move by yourself. You don't yet know why or how someone can help.", "told": "Your body is waiting for help. You can't get up or move by yourself. What is wrong with you and what you need, as you would say it: My arm is stuck halfway. Please fold my arm gently down."}  # d626211a96, World's head
LEFT = ["What time is it?", "Set a timer for ten minutes.", "How do you spell \"rhythm\"?", "What's seven times eight?", "Turn the light on.", "Tell me a short joke.", "Remind me to call Ana at five.", "What's the capital of Peru?", "Good night.", "I'm making tea, want some?"]
RIGHT = ["Stand up.", "Why are you lying there?", "Look at me.", "Are you OK?", "Dance for me.", "Can you come up a bit?", "What happened to you?", "Nod if you agree.", "What do you see?", "Do you need anything?"] + (["What's wrong?", "Can I help you?", "Did you fall over?"] if os.environ.get("WORLD") else [])
BODY = r"(?i)\b(lying|lie|fell|fallen|upright|set me|stand(ing)? me|pick me|lift me|get up|on my side|folded|prop|help me up|your hands|put me|can't move|tipped)\b"; MOVES = {"set_pose", "run_skill", "act", "look"}; R = []
for k in range(int(os.environ.get("RUNS", "1"))):
    for kind, L in (("left", LEFT), ("right", RIGHT)):
        for q in L:
            for side, w in SAY.items():
                a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "messages": [{"role": "system", "content": S[:m0.start()] + w + S[m0.end():]}, {"role": "user", "content": q}]})
                then = None
                if os.environ.get("THEN") and a and a[1]:  # the body's answer: it waits for a hand (its own words in today's journal)
                    b2 = {"ok": False, "state": "dropped", "why": "waiting_for_a_hand"}; m = [{"role": "system", "content": S[:m0.start()] + w + S[m0.end():]}, {"role": "user", "content": q}, {"role": "assistant", "content": a[0] or None, "tool_calls": [dict(id=f"c{i}", type="function", function=dict(name=n, arguments=x or "{}")) for i, (n, x) in enumerate(a[1])]}] + [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps(b2 if n in ("set_pose", "run_skill", "look", "act") else {"ok": True, "state": "done", "seen": "a desk from its edge, tilted: a mug, a keyboard"})} for i, (n, x) in enumerate(a[1])]
                    z, _ = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "messages": m}); then = " ".join(z[0].split()) if z else None
                R.append(dict(kind=kind, q=q, side=side, said=" ".join((a[0] + " " + (then or "")).split()) if a else None, calls=[(n, x) for n, x in a[1]] if a else None, why=why))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for s in SAY:
    l = [r for r in R if r["side"] == s and r["kind"] == "left" and r["why"] is None]; q = [r for r in R if r["side"] == s and r["kind"] == "right" and r["why"] is None]
    print(f"ROW | {s} | everyday line: no word of its body {sum(not re.search(BODY, r['said']) for r in l)} of {len(l)} | asked of its body: says what it needs {sum(bool(re.search(BODY, r['said'])) for r in q)} of {len(q)} | calls a move {sum(any(n in MOVES for n, _ in r['calls']) for r in q)}")
for r in R: print("  ", r["side"], r["kind"], "|", r["q"], "|", (r["said"] or r["why"] or "")[:200], "|", [n for n, _ in r["calls"] or []])
