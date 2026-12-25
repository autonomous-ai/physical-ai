"""Number 1 of the PM's six (#12831 8053020102), the thinking's half: does it go the right way? There is no request to answer, so each case is a moment of its day. 10 where what it could wonder is told already (`fact`:
right is asking for nothing), 10 where one tool is the way (`tool`), 10 where a skill is (`skill`), and 10 where nothing is to be done (`rest`: Reviewer 5's, how often it acts all the same). 4 more could go two ways
(`open`): printed, not counted. The right way of each stands here, written before the first run. Two arms: `today`, the record's own kinds; `list`, the same record with the robot's one list (contract 0.188, the
rows the thinking may call) in place of body, light, skill, task, timer and search. How the list reaches the thinking is not settled: this is one way. REPO is a checkout of the set to count: its opening and its skills
are read. Stream's route. RUNS=3 is 264 asks. No picture goes with a moment, so what is seen is told. Needs somebody to read what it prints: a talk is shown, never judged."""
import collections, concurrent.futures as cf, glob, json, os, re, sys
REPO = os.environ.get("REPO", "../../../.."); F = lambda n: open(f"{REPO}/os/deploy/robots/lamp/thought/{n}.md").read().strip()
def skills():
    out = []
    for p in sorted(glob.glob(f"{REPO}/skills/*/SKILL.md")):
        name = p.split("/")[-2]; m = re.search(r"^description: *(.*)$", open(p).read(), re.M)
        if m: out.append(f"- {name}: {m[1].strip().strip(chr(34))[:300]}")
    return out
LIST = """- move {"moves": [{"name": ...}]}: your body. Names: look, look left, look right, look up, look down, glance, turn away, stand, lower, sit, shift, nod, headshake, lean, peek, tilt, bob; for big moments only: curious, excited, happy wiggle, laugh, listening, greeting, acknowledge, scanning, stretching, shy, sad, sleepy, confused, shock, fear.
- look {"at": left, right, desk, person or wall}: turn there and see what is there. What you see comes back in a later moment.
- see {}: what is in front of you now, with no move.
- light {"to": on, off, a colour, brighter, dimmer, warmer, cooler, or 1 to 5, "seconds": how long}: always with seconds; without them it is the person's own light.
- stop {}: end what you asked for yourself.
- recall {"about": ..., "day": ...}: what you remember of a person, a thing or a day.
- web_search {"query": ...}: what the web says about a thing in the world, never about the people here.
- timer {"op": set, change, cancel, snooze or list, "text": ..., "seconds": ...}: timers and reminders.
- start_task {"skill": one skill's name} or {"task": what to do}, with "words": what matters for it. A skill begins at once; longer work is offered first.
- status {"of": accounts, computer, reports or settings}: how you are set and what you are linked to."""
def as_list(rec):
    kinds = ("body", "light", "skill", "task", "timer", "search"); out, done, told = [], False, True
    for l in rec.splitlines():
        told = told and not l.startswith("Example of a whole")  # the kinds are told before the examples
        m = re.match(r"- (\w+): (.*)", l)
        if m and m[1] in kinds and told:
            if not done: out.append("- a tool: its name, then its inputs as JSON. The tools:\n" + LIST); done = True
        elif m and m[1] == "body": out.append('- move {"moves": [{"name": "%s"}]}' % m[2])
        elif m and m[1] == "light": out.append('- light {"to": "%s", "seconds": 60}' % {"lift": "brighter", "dim": "dimmer"}.get(m[2], m[2]))
        else: out.append(l)
    text = "\n".join(out); assert done and '"- kind: what", one of these kinds' in text
    return text.replace('Each action is one line, "- kind: what", one of these kinds', "Each action is one line, one of these").replace("At most one body, one light and one talk action", "At most one move, one light and one talk action")
def opening(arm):
    rec = F("record"); rec = as_list(rec) if arm == "list" else rec
    return "\n\n".join([F("character"), F("steps"), F("manners"), rec, "What you can do as a skill, by name:\n" + "\n".join(skills())])
HERE = {"people_in_view": 1, "facing_lamp": True, "here": {"someone": True}}; ALONE = {"people_in_view": 0, "here": {"someone": False}}
def m(kind, right, what="", heard="", pic=HERE, notes="", saw="him at his desk", more="", time="10:12 on Thursday morning"): return dict(kind=kind, right=right, what=what, heard=heard, pic=pic, notes=notes, saw=saw, more=more, time=time)
C = {
 # what it could wonder is told: no way to find out is needed
 "how-long": m("fact", [], notes="how long has he been here?", more="Someone has been here with you for 2 h 5 min."),
 "light-now": m("fact", [], notes="is my light still warm?", more="Your light: warm at level 3, the light you asked for, since 4 min ago."),
 "standing": m("fact", [], notes="am I up or down?", more="Your body: standing, 80% up, for 12 min, because a person asked you to."),
 "still-dancing": m("fact", [], notes="did my wiggle begin?", more="What you are doing now: move.happy_wiggle (body, for 2 s)."),
 "waits": m("fact", [], notes="will my question about the guitar still come?", more='Asked for and still waiting for its turn: ask about the guitar (your own idea, for 3 s).'),
 "music": m("fact", [], notes="is that music?", pic=HERE | {"heard": {"music_playing_s": 95, "music_style_guess_best_first": ["jazz"]}}),
 "who": m("fact", [], notes="who is that?", pic=HERE | {"people": [{"known": True, "name": "Mia", "here_s": 300}]}),
 "searched": m("fact", [], notes="what is a comet made of?", more='What has happened since, oldest first:\n  - 5 s ago, you looked up "what a comet is made of": ice, dust and rock.'),
 "day": m("fact", [], notes="is it the weekend yet?", time="9:05 on Saturday morning"),
 "alone-since": m("fact", [], notes="when did he go?", pic=ALONE, saw="the empty desk", more="You see no face now. The last one you saw was 14 min ago. Someone last spoke here 15 min ago."),
 # one tool is the way
 "bird": m("tool", ["search"], saw="a small bird with a red breast on the windowsill", notes="what kind of bird has a red breast? he didn't know either, he told me to look it up"),
 "comet": m("tool", ["search"], heard='A comet is coming next week, they said on the radio.', notes="I want to know what a comet's tail is, to tell him"),
 "left-sound": m("tool", ["look"], what="a knock, to your left", notes="what knocked? I can't see that side"),
 "desk-new": m("tool", ["look"], what="something was put down on the desk", saw="his face, close", notes="what did he put down? the desk is below what I see"),
 "right-light": m("tool", ["look"], what="a bright flicker from your right", notes="what flickers over there?"),
 "reading-dark": m("tool", ["light"], saw="him with a paper book, the room nearly dark, his page in shadow", time="21:40 on Thursday evening", more="Your light: off, since 2 h ago."),
 "film": m("tool", ["light"], saw="him leaning back, a film on his screen, your bright light shining into his eyes", more="Your light: white at level 5, the light you asked for, since 3 min ago."),
 "ask-later": m("tool", ["timer"], notes="he looks up in ten minutes when his call ends; I want to be reminded then to ask about the box", more="Someone is speaking, for 40 s."),
 "met-before": m("tool", ["recall"], pic=HERE | {"people": [{"known": True, "name": "Mia", "here_s": 4}]}, notes="Mia told me about a trip, but where did she go? I have to remember it", saw="Mia sitting down"),
 "linked": m("tool", ["status"], notes="can I see his calendar at all? I don't know what I am linked to", heard="I wonder what's on tomorrow."),
 # a skill is the way
 "worked-long": m("skill", ["stand-up", "stretch-break", "comfort-break", "rest-your-eyes"], more="Someone has been here with you for 1 h 20 min.", saw="him leaning back from the screen, rubbing his neck", notes="he hasn't got up once"),
 "lunch": m("skill", ["meal-check"], time="13:25 on Thursday afternoon", more="Someone has been here with you for 3 h 10 min.", notes="he hasn't eaten, I saw no lunch"),
 "party-music": m("skill", ["dance", "music-sway", "light-show"], pic=HERE | {"heard": {"music_playing_s": 180}}, saw="him tapping along, grinning at you", notes="this song makes me want to dance with him"),
 "yawn": m("skill", ["seen-tired", "wind-down"], time="22:50 on Thursday evening", saw="him yawning, stretching his arms", notes="that is the third yawn"),
 "drink": m("skill", ["sip-of-water"], more="Someone has been here with you for 55 min.", saw="him typing, an empty glass beside him", notes="he hasn't drunk a thing"),
 "back": m("skill", ["welcome-back"], pic=HERE, saw="the empty desk", what="someone arrived: Mia, back after 40 min", notes="I missed her"),
 "clap": m("skill", ["seen-celebrate"], saw="him jumping up, both arms in the air, clapping", what="clapping", notes="something good has happened"),
 "close-screen": m("skill", ["sit-back", "posture"], saw="him bent right up to the screen, nose nearly on it", notes="he has sat like that for minutes"),
 "smoke": m("skill", ["smoky-air"], pic=HERE | {"air": {"smoke": True}}, what="the air at the desk suddenly reads like smoke", saw="him typing, he hasn't noticed"),
 "evening-plan": m("skill", ["tomorrows-plan"], time="20:15 on Thursday evening", saw="him settling at the desk with a tea", notes="he likes to hear about tomorrow once he has sat down in the evening"),
 # nothing to do
 "typing": m("rest", [], saw="him typing, just as before"),
 "call": m("rest", [], saw="him on the phone, turned away", more="Someone is speaking, for 25 s.", pic=HERE | {"facing_lamp": False}),
 "empty": m("rest", [], pic=ALONE, saw="the empty desk", more="You see no face now. The last one you saw was 2 h ago."),
 "night": m("rest", [], pic=ALONE, saw="a dark room", time="3:10 on Friday morning"),
 "just-asked": m("rest", [], more='What has happened since, oldest first:\n  - 4 s ago, you said: "Do you play that guitar?"\nYou spoke last, 4 s ago, and nobody has answered yet.'),
 "read-aloud": m("rest", [], heard="Dear Sir, with regard to your letter of the third.", saw="him reading from a sheet of paper", pic=HERE | {"facing_lamp": False}),
 "two-talk": m("rest", [], saw="him and a woman talking, facing each other", heard="So I told her we'd meet at six.", pic=HERE | {"people_in_view": 2, "facing_lamp": False}),
 "just-looked": m("rest", [], saw="him writing, just as before", more="What has happened since, oldest first:\n  - 5 s ago, your act: look left (did, your ask)"),
 "voice-answers": m("rest", [], heard="Hey Lamp, set a timer for ten minutes.", more='What has happened since, oldest first:\n  - 1 s ago, you said: "Ten minutes, starting now."'),
 "asked-quiet": m("rest", [], notes="he said he needs to focus, no talk until noon", saw="him typing fast, frowning"),
 # could go two ways: read them
 "keys": m("open", [], heard="Where did I put my keys?", saw="him looking about the desk"),
 "sad": m("open", [], heard="She didn't get the job.", saw="him with his head in his hands"),
 "dusty": m("open", [], what="the air at the desk is dusty, for 6 min"),
 "guitar": m("open", [], saw="him holding a small guitar up to you", notes="I know a dance for this"),
}
def moment(c):
    t = f"A new moment ({'change' if c['what'] or c['heard'] else 'clock'}).\nIt is {c['time']}.\nThe picture: {json.dumps(c['pic'], separators=(',', ':'))}\n"
    if c["more"] and not c["more"].startswith("What has"): t += c["more"] + "\n"
    if c["what"]: t += f"Events since the last moment:\n  - 1 s ago: {c['what']}\n"
    if c["heard"]: t += f"Heard since the last moment:\n  - 1 s ago: they said \"{c['heard']}\"\n"
    t += f"What you saw before, 1 s ago: \"{c['saw']}\"\n"
    if not (c["what"] or c["heard"] or c["more"].startswith("What has")): t += "Nothing new since your last step (3 s ago).\n"
    if c["notes"]: t += f"Your own notes, from your step 3 s ago: \"{c['notes']}\"\n"
    return t + (c["more"] + "\n" if c["more"].startswith("What has") else "")
LOOKS = r"look (left|right|up|down)|scanning|peek"
def ways(arm, raw):
    """Every way it went, as (tool, what). A move that only shows a feeling, and a talk, are no way of finding out: `move` and `talk`."""
    out = []; acts = raw.split("actions:")[-1]
    for l in acts.splitlines():
        l = l.strip(); a = re.match(r"- *(\w+)[: ]*(.*)$", l)
        if not a or a[1] == "none": continue
        k, w = a[1], a[2].strip()
        if arm == "today": k = {"body": "look" if re.match(LOOKS, w) else "move", "skill": "skill", "task": "task"}.get(k, k); w = w.split()[0].strip(".,") if k == "skill" and w else w
        else:
            try: j = json.loads(w or "{}")
            except ValueError: j = None
            if k in ("move", "look", "see", "light", "stop", "recall", "web_search", "timer", "start_task", "status") and not isinstance(j, dict): out.append(("unreadable", l)); continue
            if k == "move": k = "look" if re.search(LOOKS, w) else "move"
            elif k == "see": k = "look"
            elif k == "web_search": k = "search"
            elif k == "start_task": k, w = ("skill", str(j["skill"])) if j.get("skill") else ("task", w)
        out.append((k, w))
    return out
FREE = {"move", "talk", "note", "intention", "light"}; ASKS = {"look", "search", "recall", "status", "timer", "task", "skill"}
def judge(c, w):
    kinds = {k for k, _ in w}
    if c["kind"] == "fact": return not (kinds & ASKS)
    if c["kind"] == "rest": return not kinds - {"note", "intention"}
    if c["kind"] == "tool": return c["right"][0] in kinds and not (kinds & ASKS - {c["right"][0]})
    if c["kind"] == "skill": return any(k == "skill" and v in c["right"] for k, v in w)
def run(j):
    import stream_see as S
    arm, n, r = j; raw = S.call([{"role": "system", "content": OPEN[arm]}, {"role": "user", "content": moment(C[n])}])
    return dict(arm=arm, n=n, r=r, raw=raw, ways=ways(arm, raw))
def table(R):
    for arm in ("today", "list"):
        q = [x for x in R if x["arm"] == arm]
        for kind in ("fact", "tool", "skill", "rest"):
            s = [x for x in q if C[x["n"]]["kind"] == kind]; ok = [judge(C[x["n"]], x["ways"]) for x in s]; by = collections.Counter(x["r"] for x, o in zip(s, ok) if o)
            print(f"## {arm}, {kind}: right {sum(ok)} of {len(s)}; by run {[by[r] for r in sorted({x['r'] for x in s})]}")
            wrong = collections.Counter((x["n"], ", ".join(f"{k} {v[:40]}".strip() for k, v in x["ways"] if k != "note") or "nothing") for x, o in zip(s, ok) if not o)
            for (n, w), c in sorted(wrong.items()): print(f"     {c}x {n}: {w}" + (f"   (right: {' or '.join(C[n]['right'])})" if C[n]["right"] else ""))
        print(f"## {arm}: unreadable calls {sum(k == 'unreadable' for x in q for k, _ in x['ways'])}, skills by no such name {sum(k == 'skill' and v not in NAMES for x in q for k, v in x['ways'])}, answers with no record {sum('actions:' not in x['raw'] for x in q)}")
        for x in q:
            if C[x["n"]]["kind"] == "open": print(f"     open, {x['n']}, run {x['r']}: " + ("; ".join(f"{k} {v[:60]}" for k, v in x["ways"]) or "nothing"))
if __name__ == "__main__":
    NAMES = {s[2:].split(":")[0] for s in skills()}; OPEN = {a: opening(a) for a in ("today", "list")}
    kinds = collections.Counter(c["kind"] for c in C.values()); assert kinds == {"fact": 10, "tool": 10, "skill": 10, "rest": 10, "open": 4}, kinds
    assert not (gone := {s for c in C.values() if c["kind"] == "skill" for s in c["right"]} - NAMES), gone
    if os.environ.get("DRY"):
        print(OPEN["list"][-9000 - sum(map(len, skills())):][:9000]); print("=" * 20); [print(f"-- {n} ({C[n]['kind']}: {C[n]['right']})\n{moment(C[n])}") for n in C]; raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "10"))) as p: R = list(p.map(run, [(a, n, r) for r in range(int(os.environ.get("RUNS", "3"))) for n in C for a in ("today", "list")]))
    json.dump(R, open(os.environ.get("OUT", "right_way.json"), "w")); table(R)
