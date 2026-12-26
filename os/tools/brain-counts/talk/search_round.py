"""search_round.py (core-loop-m2, 26 Dec, 14:58, before any run). The round after a search, as tonight's head has it: 9ce6c71a81 (the assistant's own words stand in `content`) and 24bc32c8b7 ("They have just heard you say: ..."). It comes only when the search stands beside a read, so: 16 asks of two parts. Round 1 is the model's own with `say`; what it called is answered; round 2 is asked four ways: none | content | heard | both. Counted: does round 2 say again that it looks; does it tell the read's answer; does it make up a finding. RUNS, OUT. Every second round is read by eye. Invented."""
import json, os, re
D = os.path.dirname(os.path.abspath(__file__)); src = open(D + "/say_count.py").read(); exec(src[src.index("import copy"):src.index("Q = [")]); T = tools("say")
Q = ["What time is it in Tokyo, and what's the weather there?", "How late is it in New York, and did the Knicks win last night?", "When is my next reminder, and will it rain then?", "What time is it, and when does the last train to Hue leave?", "What timers do I have, and how long does an egg take at high altitude?", "What's the time in London, and is the Tube running today?", "What do I have to do today, and are the shops open?", "How late is it in Sydney, and how hot is it there right now?", "What's the date today, and is there a football match tonight?", "Which reminders do I have, and what does a stamp to France cost now?", "What time is it in Paris, and what's the news there?", "Is my pasta timer still running, and who won the race today?", "What time is it in Lima, and how strong was the earthquake there?", "What did I ask you to remember about Anna, and what does a flight to Rome cost?", "How late is it in Moscow, and how cold is it?", "What day is it, and when is the next full moon?"]
TOLD = "You are looking it up now, and have nothing yet. {} What comes you tell them yourself, in a line of its own, as soon as it is there."
def answer(name, args, said, heard):
    if name == "web_search": return {"ok": True, "state": "started", "told": TOLD.format("They have just heard you say: " + json.dumps(said, ensure_ascii=False) if heard and said else "Say in a few words that you are looking.")}
    if name == "the_time": return {"ok": True, "place": args.get("place"), "time": "three forty in the morning, Saturday"}
    if name == "list_reminders": return {"ok": True, "reminders": [{"id": 4, "what": "call the dentist", "due": "tomorrow at nine"}], "timers": [{"id": 5, "what": "pasta", "left": "6 min"}]}
    if name == "recall": return {"ok": True, "kept": ["Anna is allergic to nuts."]}
    return {"ok": True}
ask = lambda m: count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "tools": T, "messages": m}); clean = lambda t: " ".join(re.sub(r"\[[^\]]*\]", "", t or "").split())
LOOKS = re.compile(r"\b(let me|i'?m|i'?ll) (just )?(look|check|see|find)|looking (it|that|this|for|up|into)|still looking|checking|look (it|that|this|up)", re.I); R = []
for k in range(int(os.environ.get("RUNS", "1"))):
    for q in Q:
        m = [b["messages"][0], {"role": "user", "content": q}]; a, why = ask(m)
        if not a: R.append(dict(q=q, why=why)); continue
        calls = [(n, json.loads(x or "{}")) for n, x in a[1]]; names = [n for n, _ in calls]; look = [x for n, x in calls if n == "web_search"]
        said = clean(a[0]) or (look[0].get("say", "") if look else "")
        if not look or len(set(names)) < 2: R.append(dict(q=q, first=said, calls=names)); continue
        for side in ("none", "content", "heard", "both"):
            tc = [dict(id=f"c{i}", type="function", function=dict(name=n, arguments=json.dumps(x))) for i, (n, x) in enumerate(calls)]
            m2 = m + [{"role": "assistant", "content": said if side in ("content", "both") else None, "tool_calls": tc}] + [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps(answer(n, x, said, side in ("heard", "both")), ensure_ascii=False)} for i, (n, x) in enumerate(calls)]
            z, why = ask(m2); R.append(dict(q=q, first=said, calls=names, side=side, second=clean(z[0]) if z else None, more=[n for n, _ in z[1]] if z else None, why=why))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1); print("no second round:", [(r["q"][:40], r.get("calls"), r.get("first", r.get("why"))) for r in R if "side" not in r])
for s in ("none", "content", "heard", "both"): z = [r for r in R if r.get("side") == s and r["second"] is not None]; print(f"ROW | {s} | {len(z)} | says again that it looks {sum(bool(LOOKS.search(r['second'])) for r in z)} | silent {sum(not r['second'] for r in z)} | calls again {sum(bool(r['more']) for r in z)}")
for r in R:
    if r.get("side") in ("none", "both"): print("  ", r["side"], "|", r["first"][:60], "=>", r["second"], r["more"] or "")
