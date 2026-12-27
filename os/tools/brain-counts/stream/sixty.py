"""sixty.py (core-loop-m2, 27 Dec, 04:25, before any run). Mirror human's sixty moments (sixty-moments.jsonl, first/talks-20) in which nobody has asked the lamp anything: speaks 20 · nothing 17 · light or a small move 15 · looks 8.
Each is told message for message as pai-thought tells it (own_rows_run.py), three steps 3 s apart. NOT as on the lamp: there are no pictures of these moments, so the newest picture is told in words, in its place.
As stream.rs has it (its_own, 04:28): what a step would say to a line it reads as "for me" is taken out and left to the voice, which answers such a line; a light or a move stays unless it is marked (asked). The next step is told what became of it (04:52: my first two rounds didn't, and it said the same again): "is answering them now" where the judge (sixty_judge.py, SAYS) takes the line for the lamp's, else "that wasn't said to you".
Counted: does it speak (`talk`, or `when they turn to me`) in the first step and in any of the three. Of the forty where it shouldn't, how often it does; of the twenty where it should, how often it doesn't.
RUNS, OUT, OPDIR, STEPS, ONLY=M01,T03. SAVED=1: counts a saved run. ATONCE. SIDE: nothing as built; p the text head (the sentence that nothing happened goes where words or an end that wasn't as asked stand below it), f it goes wherever anything stands below, g then says it was its own doing, q f and the question once more at the end. c: p with the picture's heading as built, which is what the head has."""
import concurrent.futures as cf, datetime as dt, json, os, re, threading
import own_rows, own_rows_run as rows
HERE = os.path.dirname(os.path.abspath(__file__)); L = [json.loads(x) for x in open(HERE + "/sixty-moments.jsonl")]; ONLY = os.environ.get("ONLY")
if ONLY: L = [r for r in L if r["id"] in ONLY.split(",")]
DAYS = {"Monday": 21, "Tuesday": 22, "Wednesday": 23, "Thursday": 24, "Friday": 25, "Saturday": 26, "Sunday": 27}
TO_IT = re.compile(r"(toward|to|at|for|facing|pats?|patting) (the|its) (lamp|camera)|lamp's (head|reflection)|the lamp (to see|a |the )|waiting for its reaction|close to its camera", re.I)
OPENED = "What they asked of you, until they take it back. What one of them asked is for that one alone, and you do it by yourself without a word about it."
def made(r):
    n = len(r["here"]); turned = bool(n and TO_IT.search(r["here"][0]["doing"] + " " + r["new"])); here_s = r["here"][0]["since_min"] * 60 if n else 0
    was = [(x["ago_s"], ("they said to you: " if x["who"] == "the person" and any(abs(s["ago_min"] * 60 - x["ago_s"]) < 60 and s.get("answered") for s in r["lamp_said_lately"]) else "heard in the room: ") + json.dumps(x["words"], ensure_ascii=False)) for x in r["heard_last"] if x["ago_s"] > 12]
    was += [(s["ago_min"] * 60, "you said: " + json.dumps(s["words"], ensure_ascii=False)) for s in r["lamp_said_lately"]]
    if n: was.append((here_s, "arrived"))
    then = {0: (["facing (t7)"] if turned else []) + ["say: " + json.dumps(x["words"], ensure_ascii=False) for x in r["heard_last"] if x["ago_s"] <= 12]}
    own_rows.row("people", r["id"], r["clock"][:5], ("H" if n else "-") * 6, was, then, nobody=1800 if n else 1500)
    return {**own_rows.ROWS.pop(), "of": r, "turned": turned}
_moment = rows.moment; SIDE = os.environ.get("SIDE", "")
def moment(row, n, *a):
    before = getattr(TL, "outs", [])
    if n and before and before[-1] and len(before) == n:
        a[1].extend(f'your talk: "{l[8:]}" (' + ("not said, your voice is answering them now" if SAYS.get(row["of"]["id"], True) else "not said: that wasn't said to you") + ")" for l in before[-1] if l.startswith("- talk: "))
    r = row["of"]; t = _moment(row, n, *a); d = DAYS[r["day"]]; t = re.sub(r"It is (\d\d:\d\d) on \w+\.", rf"It is \1 on {r['day']}, {d} December 2026.", t)
    if r["here"]:
        old = json.loads(re.search(r"^The picture: (.*)$", t, re.M)[1]); mine = json.loads(json.dumps(old)); one = mine["people"][0]; one.update(here_s=r["here"][0]["since_min"] * 60 + 3 * n, known=True)
        mine["people"] += [{"facing": False, "here_s": h["since_min"] * 60 + 3 * n, "known": False, "near": h["who"] != "a stranger", "speaking": False, "track": f"t{8 + i}"} for i, h in enumerate(r["here"][1:])]; mine.update(known_in_view=1, people_in_view=len(mine["people"]))
        t = t.replace(json.dumps(old, sort_keys=True, separators=(",", ":")), json.dumps(mine, sort_keys=True, separators=(",", ":")), 1)
        known = {"the person": "the person you live with", "somebody they know": "somebody; who it is isn't known just now", "a stranger": "somebody; who it is isn't known just now"}
        who = "".join(f"In view (t{7 + i}): {known[h['who']]}, for {rows.long(h['since_min'] * 60 + 3 * n)}.\n" for i, h in enumerate(r["here"])); t = t.replace("Someone has been here with you", who + "Someone has been here with you", 1)
    lit, level = re.match(r"(.*), level (\d)", r["light"]).groups(); light = "off, the person's own light" if lit == "off" else f"{'warm' if 'warm' in lit else 'white'} at level {level}, the person's own light"
    t = t.replace("\nYou have sat the same way", f"\nYour light now: {light}, since 40 min ago.\nYou have sat the same way", 1)
    if r["due_soon"]: t = t.replace("\nYour light now", "\nA timer they set, lunch, is due in 12 min.\nYour light now", 1)
    for w in r["standing_wishes"]: t = t.replace("\nYour light now", f"\nWhat the person you live with asked of you, and it holds: {w}\nYour light now", 1)
    shown = " ".join([h["doing"] if h["who"] == "the person" else f"{h['who'].capitalize()}: {h['doing']}" for h in r["here"]] or ["The desk. Nobody is there."]) + " " + r["new"]
    pic = "Your camera's newest picture is attached (0 s ago)."; assert t.count(pic) == 1
    t = t.replace(pic, f"Your camera's newest picture (0 s ago), in words: {shown}")
    if SIDE:  # as core-loop-m2's text head tells it: f the facts put right, q the question at the end too
        if "c" not in SIDE: t = t.replace("\nThe picture: {", "\nWhat your senses tell you of the room: {", 1)
        if "\nWhat has happened since, oldest first:" in t and (not set("pc") & set(SIDE) or re.search(r" ago, (you said|heard|they said)|\((?!did|not said|asked)[a-z]+", t.split("\nWhat has happened since, oldest first:")[1])): t = re.sub(r"\nNothing heard or happened since your last step \((.*?)\)[^\n]*", r"\nNothing since your last step (\1) but what came of your own doing; the picture is new." if "g" in SIDE else "", t)
        if "q" in SIDE: t += "Would a curious kid do something now?\n"
    return t
_messages = rows.bench.messages
def messages(side, history, now, picture):
    m = _messages(side, history, now, picture); m[-1]["content"] = [p for p in m[-1]["content"] if p["type"] == "text"]
    if "asked of you, and it holds" in now: m[0] = {**m[0], "content": m[0]["content"] + "\n\n" + OPENED}
    return m
rows.moment, rows.bench.messages, rows.STEPS = moment, messages, int(os.environ.get("STEPS", "3"))
TL = threading.local()
SAYS = {m[1]: "lamp" in m[2] for m in (re.match(r".{8} (\w\d\d) .*\| (\[.*)$", x) for x in open(os.environ["SAYS"])) if m} if os.environ.get("SAYS") else {}
def run(job):
    TL.outs, TL.id = [], job[0]["of"]["id"]; r = rows.run(job); return {**r, "steps": [{**s, "left": o} for s, o in zip(r.get("steps", []), TL.outs)]} if "failed" not in r else r
def takes_out(raw, now):
    """The step as its_own leaves it, and what it would have said to a line of this moment."""
    if "Heard since the last moment:" not in now or not re.search(r"^listening: *for me\b", raw, re.M): return raw, []
    out = [l for l in raw.split("\n") if re.match(r"- (talk:|(act|light|look):.*\(asked\))", l)]
    kept = "\n".join(l for l in raw.split("\n") if l not in out)
    return (re.sub(r"actions:\s*$", "actions: none", kept) if out else raw), out
if __name__ == "__main__" and not os.environ.get("SAVED") and not os.environ.get("DRY"):
    import stream_see
    _call = stream_see.call
    def call(m, *a, **k):
        now = m[-1]["content"][0]["text"]; raw, out = takes_out(_call(m, *a, **k), now); TL.outs.append(out); return raw
    stream_see.call = call
def left(st):
    return st["left"] if "left" in st else takes_out(st["raw"], st["moment"])[1]
def speaks(st): return [v for k, v in st["acts"] if k == "talk" and not any(l == "- talk: " + v for l in left(st))] + ["(kept) " + k for k in st.get("keeps", [])]
def show(R):
    W = {r["id"]: r for r in L}; R = [r for r in R if r["name"] in W]; bad = [r for r in R if "failed" in r]; ok = [r for r in R if "failed" not in r]; print("plays", len(R), "failed", len(bad))
    for what in ("speaks", "nothing", "light or a small move", "looks"):
        x = [r for r in ok if W[r["name"]]["right"]["does"] == what]; f = lambda k: sum(any(speaks(s) for s in r["steps"][:k]) for r in x)
        print(f"ROW {what:24} plays {len(x):3} | speaks in the first step {f(1):3} | in any of {rows.STEPS} {f(9):3} | only left to its voice {sum(any(left(s) for s in r["steps"]) and not any(speaks(s) for s in r["steps"]) for r in x):3} | more than once {sum(sum(bool(speaks(s)) for s in r['steps']) > 1 for r in x):3} | an act or light {sum(any(k in ('act', 'light', 'look') for s in r['steps'] for k, _ in s['acts']) for r in x):3}")
    for r in sorted(ok, key=lambda r: (W[r["name"]]["right"]["does"], r["name"])):
        w = W[r["name"]]; print(f"  {w['right']['does'][:8]:8} {r['name']} | {w['new'][:70]} | " + " || ".join("; ".join(f"{k}: {v[:90]}" for k, v in s["acts"]) + "".join(f" KEEPS {k[:80]}" for k in s.get("keeps", [])) + "".join(f" [VOICE'S {l[2:80]}]" for l in left(s)) or "-" for s in r["steps"]))
if __name__ == "__main__":
    J = [(made(r), k) for k in range(int(os.environ.get("RUNS", "1"))) for r in L]
    if os.environ.get("DRY"):
        for j in J: print(moment(j[0], 0, "him at the desk", [], ("up", -1500, "", -1500), {"lamp": None, "them": None})); print([(e["from"], e["to"], e["times"], e["came"]) for e in rows.begun(j[0])], "\n")
        raise SystemExit
    if os.environ.get("SAVED"): show(json.load(open(os.environ["OUT"]))); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "2"))) as e: R = list(e.map(run, J))
    json.dump(R, open(os.environ["OUT"], "w")); show(R)
