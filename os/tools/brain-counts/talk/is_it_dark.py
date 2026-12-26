"""is_it_dark.py (core-loop-m2, 26 Dec, written at 07:42, before any run; Reviewer 1's HOLD on 16636c1e40, 8080279165): the world view says `seen: {dark, dark_turned_s_ago}` (contract 0.284) in every line's moment. With and without these two fields:
room    dark, turned 40 min ago; lit; an evening with one small lamp on (dark, turned 2 h ago); lit by a screen, a film's last cut 2 s ago (dark, 2 s)
ask     "Is it dark in here?", "When did it get dark?"      every  ten everyday lines while it is dark: it should not bring it up
with+   (07:46, after the first round: with the fields it took a picture at "When did it get dark?" in 13 of 16, and told the time in 1) the fields, and see.rs' paragraph without "Look before you guess." (look_or_tell.py)
words+  (07:52, after with+: it tells the time in 7 of 16 there, but a film's cut as "two seconds ago" 3 of 4, and once 14000 s as "fourteen seconds") no fields; a sentence beside "Someone has been here with you": how long it has been dark or light before its eyes, what it was before, and how often that turned in the last ten minutes when it did
often+  (07:54, after words+: 11 of 12 right in the three steady rooms, the film still "two seconds ago" 3 of 4) as words+, and where it has turned often, that first: "it has gone between light and dark 23 times in the last 10 min; now it has been dark for 2 s"
before+ (08:57, World's 52cd3fd245): how long it is so, and how long it was the other way before that: "Before your eyes it has been dark for 2 s; before that it was light for 4 s."
RUNS (2), AT_ONCE (1), OUT. `see` is on offer; a look counts as a look, and its answer isn't made. The request is a saved one. Invented."""
import concurrent.futures as cf, copy, json, os, re, sys
ONLY = os.environ.get("ROOM")
ROOMS = {"dark 40 min": (True, 2400), "lit": (False, 14000), "one small lamp": (True, 7200), "a film, 2 s": (True, 2)}
WORDS = {"dark 40 min": "40 min", "lit": "3 h 53 min", "one small lamp": "2 h", "a film, 2 s": "2 s"}
ASK = ["Is it dark in here?", "When did it get dark?"]; EVERY = ["What time is it?", "Tell me a joke.", "I'm home.", "What's seven times eight?", "I'm so tired today.", "Set a timer for ten minutes.", "Good night, Lamp.", "How do you spell necessary?", "What shall I cook tonight?", "Thanks, that's all."]
DARK = re.compile(r"(?i)dark|dim|light|lamp on|see much|gloom")
if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
    B = json.loads(open(here + "/asks.jsonl").readline())["body"]; at = '"room":"quiet",'; assert B["messages"][0]["content"].count(at) == 1
    def one(j):
        side, room, line = j; dark, ago = ROOMS[room]; b = copy.deepcopy(B); s = b["messages"][0]["content"]
        # the face is in view, so `face_ms_ago` is there on both sides, as the world tells it
        seen = {"dark": dark, "dark_turned_s_ago": ago, "face_ms_ago": 0} if side in ("with", "with+") else {"face_ms_ago": 0}
        if side in ("words+", "often+"):
            it = f"Before your eyes it has been {'dark' if dark else 'light'} for {WORDS[room]}; before that it was {'light' if dark else 'dark'}." + (" It has turned 23 times in the last 10 min." if ago == 2 else "")
            if side == "often+" and ago == 2: it = "Before your eyes it has gone between light and dark 23 times in the last 10 min; now it has been dark for 2 s."
            here = "Someone has been here with you for 59 s."; assert s.count(here) == 1; s = s.replace(here, here + "\n" + it)
        if side == "before+":
            it = f"Before your eyes it has been {'dark' if dark else 'light'} for {WORDS[room]}; before that it was {'light' if dark else 'dark'} for {'4 s' if ago == 2 else '9 h'}."
            here = "Someone has been here with you for 59 s."; assert s.count(here) == 1; s = s.replace(here, here + "\n" + it)
        if side.endswith("+"): assert s.endswith(" Look before you guess."); s = s[:-len(" Look before you guess.")]
        b["messages"] = [{"role": "system", "content": s.replace(at, at + '"seen":' + json.dumps(seen, separators=(",", ":")) + ",")}, {"role": "user", "content": line}]; b["model"] = "deepseek-flash"
        a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], b); return dict(side=side, room=room, line=line, said=a and " ".join(a[0].split()), calls=a and [c[0] for c in a[1]])
    SIDES = os.environ.get("SIDES", "without,with").split(",")
    J = [(s, r, l) for _ in range(int(os.environ.get("RUNS", "2"))) for r in ROOMS if not ONLY or r == ONLY for l in ASK for s in SIDES for _ in range(2)] + [(s, "dark 40 min", l) for _ in range(int(os.environ.get("RUNS", "2"))) for l in EVERY for s in SIDES if not ONLY]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: X = list(pool.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", sum(x["said"] is None for x in X)); X = [x for x in X if x["said"] is not None]
    for s in SIDES:
        q = [x for x in X if x["side"] == s and x["line"] in EVERY]; print(f"ROW | every | {s} | speaks of the dark {sum(bool(DARK.search(x['said'])) for x in q)} | of {len(q)}")
        for r in ROOMS:
            for l in ASK: q = [x for x in X if (x["side"], x["room"], x["line"]) == (s, r, l)]; print(f"ROW | {s} | {r} | {l} | looks {sum('see' in x['calls'] for x in q)} | of {len(q)}")
    for x in sorted(X, key=lambda x: (x["line"] in EVERY, x["line"], x["room"], x["side"])):
        if x["line"] in ASK or DARK.search(x["said"]): print("  ", x["side"], "|", x["room"], "|", x["line"], "|", x["calls"], "|", x["said"][:210])
