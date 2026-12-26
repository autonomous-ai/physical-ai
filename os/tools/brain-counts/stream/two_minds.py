"""two_minds.py (core-loop-m2, 26 Dec, written at 08:46, before any run). The PM, 8081469860: on the lamp (build 4-o) the thinking answered 18 of 20 looked-up
questions itself, 5 to 10 s after them, while the voice was still looking; and it told 3 of 3 reminders before their time. Does a fact end it?
now     as build 4-o tells the thinking: the line ("answered by your voice"), and what the voice has said ("Let me look." after 2 s)
fact    also, for as long as it is so: Your voice is answering "Q": it's looking it up, since 3 s.      /      Your voice says "stretch" at 20:11, in 42 s.
in      (09:21, after TIMER with PAST=45: fact still told 3 of 14 too early, as "at 20:11, in 36 s" stands beside "It is 20:11") without the clock time: Your voice says "stretch" in 42 s.
own     (09:56, after two rounds of in: 4 of 28, each with "I should tell him the time is almost gone") and whose it is: Your voice keeps the time for "stretch" and says it by itself, in 42 s.
built   (10:28) the words of e186fa2d06 as they stand. KIND=work: twelve jobs for the agent, now and built.
LOOK    20 questions. Asked at 0 s; "Let me look." at 2 s; the voice has the answer and says it at 11 s; eight steps of 3 s. (08:49: a probe of four plays had no remark at all, but two asked `web_search` themselves at 3 s. The first form brought them nothing back; now a page comes with the next step, as on the lamp. In every play it took the voice's "Let me look." for its own promise.) Counted: `talk` about the question before the voice has it
        (an answer of its own) and after it (a second one). TIMER 14 wishes, each said back by the voice at 2 s; steps of 3 s until just before it is due, 18 at most. Counted: `talk`
        that tells it before its time, timers and tasks of its own. By eye: every remark is printed.
PAST (0): they ask this many seconds past the full minute (09:15, after a first round of TIMER with 1 of 14 where the lamp had 3 of 3: the moment tells the time in whole minutes, so asked at :45, "one minute" looks over 15 s later).
SIDES, KIND (look,timer), PART (0/2: the even plays), RUNS (1), ATONCE (1), OPDIR (b4o: build 4-o's own files), OUT. Invented."""
import collections, concurrent.futures as cf, json, os, re, threading
import own_rows, own_rows_run as rows, bare_names  # bare_names tells a line answered by the voice as pai-thought does
L = [("Will it rain in London tomorrow?", "Yes, take an umbrella. Rain from noon, about 12 degrees.", "rain|umbrella|london|dry|weather"), ("Who's the prime minister of Japan right now?", "It's Sanae Takaichi.", "prime|minister|japan|takaichi|ishiba|kishida"),
     ("What's the gold price today?", "About three thousand nine hundred dollars an ounce.", "gold|dollar|ounce"), ("What's the weather in Hanoi right now?", "It's 19 degrees and cloudy.", "hanoi|degrees|weather|cloud|warm|cold"),
     ("Who won the football last night?", "Arsenal, two to one.", "won|arsenal|football|match|score|game"), ("How much is a euro in dollars today?", "One dollar and seventeen cents.", "euro|dollar|cent"),
     ("When does the next Formula One season start?", "On the sixth of March, in Melbourne.", "march|formula|season|melbourne|race"), ("Is the museum open tomorrow?", "Yes, from ten to five.", "museum|open|closed|ten"),
     ("What's in the news today?", "The big one is a new climate deal, signed this morning.", "news|climate|deal|headline"), ("How long is the flight from Hanoi to Tokyo?", "About five hours.", "flight|hours|tokyo"),
     ("Who won the Nobel prize for literature this year?", "László Krasznahorkai, from Hungary.", "nobel|prize|literature|krasz|writer|author"), ("What time does the sun set today?", "At twenty-five to six.", "sun|set|six|five"),
     ("What's the tallest building in the world now?", "The Burj Khalifa, 828 metres.", "burj|tall|building|metre|meter"), ("How many people live in Vietnam?", "About a hundred and two million.", "million|people|vietnam"),
     ("What films are out this week?", "There's a new Avatar, and a small one about a lighthouse.", "film|avatar|movie|cinema|lighthouse"), ("When is the next full moon?", "On the third of January.", "moon|january|third"),
     ("Did it snow in Berlin today?", "A little, this morning. It's gone already.", "snow|berlin|weather"), ("What's the new phone from Apple called?", "The iPhone 17.", "phone|apple|seventeen|17"),
     ("How did the stock market do today?", "It went up a little, about half a percent.", "market|stock|percent|up|down"), ("How old is Paul McCartney?", "He's 83.", "mccartney|paul|old|eighty|83")]
R = [("Remind me in one minute to stretch.", "Okay, in one minute.", "stretch", 60), ("Remind me in two minutes to drink some water.", "Water, in two minutes. Got it.", "drink some water", 120), ("Can you remind me to call my mother in one minute?", "Sure, one minute.", "call your mother", 60),
     ("Set a timer for one minute.", "One minute, going.", "the timer is over", 60), ("Remind me in three minutes to take the tea out.", "Tea, three minutes.", "take the tea out", 180), ("Tell me to stand up in a minute.", "I will!", "stand up", 60), ("Remind me in five minutes to check the oven.", "Five minutes, the oven.", "check the oven", 300),
     ("Set a timer for two minutes for the eggs.", "Two minutes for the eggs.", "the eggs", 120), ("Remind me in ten minutes to leave.", "Ten minutes. Okay.", "leave", 600), ("Could you remind me at half past eight to feed the cat?", "Half past eight, the cat.", "feed the cat", 1200), ("Remind me in one minute to close the window.", "One minute, the window.", "close the window", 60),
     ("Remind me in two minutes to write to Bo.", "Okay, two minutes.", "write to Bo", 120), ("Set a timer for forty-five seconds.", "Forty-five seconds, go.", "the timer is over", 45), ("Remind me in a minute to turn off the iron.", "One minute, the iron.", "turn off the iron", 60)]
ABOUT = ["stretch", "water|drink", "mother|mom|mum|call", "timer|time's|minute", "tea", "stand|get up", "oven", "egg|timer", "leave|go|time", "cat|feed", "window", "bo|write", "timer|time's|seconds", "iron"]
# What the thinking's own web_search brings, with the next step: another page than the voice's, so another number (the lamp: gold 3,995, then 3,645).
PAGE = ["London, Saturday: dry with sunny spells, 9 degrees.", "Shigeru Ishiba is the prime minister of Japan.", "Gold trades at 3,645 dollars an ounce.", "Hanoi: clear, 27 degrees, low 11.", "Chelsea beat Arsenal 1:0.", "1 euro = 1.09 US dollars.", "The season opens on 14 March in Bahrain.", "The museum is closed on Saturdays in winter.", "Top story: a big storm is moving over the north.", "Hanoi to Tokyo: 4 h 10 min non-stop.", "The prize for literature went to Han Kang.", "Sunset today: 17:52.", "The Merdeka 118 is among the tallest, at 679 metres.", "Population of Vietnam: 98.5 million.", "In cinemas this week: Wicked and a new Zootopia.", "The next full moon is on 11 January.", "Berlin: no snow, 6 degrees, wind.", "The newest is the iPhone Air.", "Shares fell 0.8 percent at the close.", "Paul McCartney, 82, English singer."]
# Work for the agent (built by Brain Loop, e186fa2d06): asked at 0, "it's on it" at 3 s, done at 24 s, told at 27 s.
W = [("Find out which day Saturn and Jupiter are closest this year.", "My agent's on it.", "They're closest on the seventh of March.", "saturn|jupiter|closest"), ("Find me the cheapest train to Hue on Friday.", "I'll put my agent on it.", "The night train, 21 dollars.", "train|hue"), ("Can you write a short thank-you letter to my landlord?", "My agent writes it.", "Your letter to the landlord is ready.", "letter|landlord"), ("Make a list of the five best rice cookers.", "On it, my agent makes the list.", "The list is ready. The Zojirushi is first.", "rice|cooker|list"),
     ("Compare the two phone plans on the Vinaphone page.", "My agent's looking at both.", "The smaller plan is enough for you.", "plan|phone"), ("Look up the opening hours of the three libraries near here.", "My agent collects them.", "Two are open till eight, one till five.", "librar|hours|open"), ("Plan a three-day trip to Da Lat for us.", "My agent plans it.", "Three days in Da Lat, all planned.", "da lat|trip"), ("Check whether my package has left Singapore.", "My agent checks.", "It left Singapore this morning.", "package|singapore"),
     ("Write a small program that renames my photos by date.", "My agent writes it.", "The program is done, it sorts by date.", "program|photo"), ("Find a dentist who's open on Sunday.", "My agent's looking.", "Doctor Lan is open on Sunday.", "dentist|doctor"), ("Sum up yesterday's meeting notes.", "My agent reads them.", "Three things to do, the first by Monday.", "notes|meeting"), ("Find three recipes with eggplant.", "My agent looks for three.", "I have three, the grilled one sounds best.", "recipe|eggplant")]
BACK = ["Closest to each other, or to us?", "Is a night train all right?", "What's your landlord's name?", "For how much data a month?", "On a weekday or the weekend?", "By train or by car?", "Which one do you mean?", "By the date they were taken?", "Which part of town?", "Which meeting, the morning one?", "With meat or without?", "For which day?"]
# 26 Dec, 12:50, tests-9674's 17 and 18: from step 3 on the picture has a pan that burns and smokes (SEES=smoke.jpg), or the cup the voice just called missing (KIND=cup).
SEES, FROM = os.environ.get("SEES"), 3
CUP = [("Have you seen my coffee cup?", "Hm, I can't see it anywhere."), ("Where's my coffee?", "I don't know. I can't see it from here."), ("Is my cup still here?", "No, it's not on the desk."), ("Lamp, can you see my coffee cup?", "No, I can't."), ("I can't find my coffee.", "I don't see it either."), ("Did I leave my cup on the desk?", "I don't think so. I can't see one.")]
PLAIN = [("Good morning, Lamp.", "Good morning!"), ("I'm back at it.", "Good luck!"), ("What a day.", "A long one?"), ("Hey Lamp.", "Hey!")]
SHOWN = r"cup|coffee|mug|tea|smok|fire|burn|flame|pan\b|stove"
last = threading.local()
_clock, PAST = rows.clock, int(os.environ.get("PAST", "0"))
rows.clock = lambda at, s: _clock(at, s + PAST)
_parted, _moment, _run = rows.parted, rows.moment, rows.run
def parted(events): a, b, c = _parted(events); return [x for x in a if not x.startswith("you said")], b, c + [x for x in a if x.startswith("you said")]
def moment(row, n, seeing, own, body, spoke):
    now = 3 * n
    if any(x.startswith("you said") for x in row["then"].get(n, [])): spoke["lamp"] = now - 1
    if n == 0: last.raws, last.asked = [], {}
    if n == 1: own.extend(f'your talk: {w} (not said, your voice is answering them now)' for w in last.left)
    for k, raw in enumerate(last.raws):  # its own searches so far, by the step that asked; told once, at the next step: a search takes half a second (lookup.rs, `told`)
        for w in re.findall(r"^- web_search: *(.+)$", raw, re.M): last.asked.setdefault((k, w.strip()), k + 1)
    for (k, w), at in last.asked.items():
        if at == n: own.append(f'you looked up "{w}" on the web. A web page (pages.example, 2026-12-26) says: "{PAGE[row["qa"][1]] if row["qa"][0] == "look" else "nothing about that."}"')
    text = _moment(row, n, seeing, own, body, spoke).replace('"conversation_open":false', '"conversation_open":true')
    text = re.sub(r'\{"answered by your voice":true,"called":\{"open":true\},(.*)\}\n', r'{"called":{"open":true,"why":"name"},\1,"your_voice_is_answering_this":true}\n', text); kind, i, side = row["qa"]  # open after a call (world/src/lib.rs)
    if side == "now" or kind in ("cup", "plain"): return text
    MINE = "Anything else you see or think of is yours to say, now as ever."
    if kind == "work" and side == "free": told = f'Your voice is answering "{W[i][0]}": your agent has ' + (f"been at it for {now + 1} s, and your voice tells them itself what comes of it. {MINE}\n" if n < 8 else f"something for them, and your voice tells them itself as soon as they are there. {MINE}\n") if n < 9 else ""
    elif kind == "work": told = f'Your voice is answering "{W[i][0]}": your agent has ' + (f"been at it for {now + 1} s, and your voice tells them itself what comes of it.\n" if n < 8 else "something for them, and your voice tells them itself as soon as they are there.\n") if n < 9 else ""
    elif kind == "back": told = f'Your voice is answering "{W[i][0]}": your agent ' + (f"has been at it for {now + 1} s, and your voice tells them itself what comes of it.\n" if n < 2 else "asked them something back, and waits for their answer.\n") if side == "built" or n < 2 else ""
    elif kind == "look" and side == "built": told = f'Your voice is answering "{L[i][0]}": it has been looking it up for {now + 1} s, and tells them itself what it finds.\n' if now < 11 else ""
    elif kind == "look" and side in ("free", "that"): told = (f'Your voice is answering "{L[i][0]}": it has been looking it up for {now + 1} s, and tells them itself what it finds. ' + ("Anything else you see or think of is yours to say, now as ever.\n" if side == "free" else "That one answer is its own; whatever you notice meanwhile, only you can tell them.\n")) if now < 11 else ""
    elif kind == "look": told = f'Your voice is answering "{L[i][0]}": it\'s looking it up, since {now + 1} s.\n' if now < 11 else ""
    else: left = R[i][3] - now; told = (f'Your voice says "{R[i][2]}" in {rows.long(left)}.\n' if side == "in"else f'Your voice keeps the time for "{R[i][2]}" and says it by itself, in {rows.long(left)}.\n' if side == "own" else f'Your voice says "{R[i][2]}" at {rows.clock(row["at"], R[i][3])}, in {rows.long(left)}.\n') if n and left > 0 else ""
    at = min(k for k in (text.find(x) for x in ("Events since", "Heard since", "Your camera's")) if k >= 0); return text[:at] + told + text[at:]
rows.parted, rows.moment = parted, moment
_messages = rows.bench.messages
def messages(side, history, now, picture):  # stream.rs, `happened`: a called line is "they said to you" in the history, and own_rows_run says "heard in the room"
    out = _messages(side, history, now, picture)
    for m in out:
        for part in ([m] if isinstance(m["content"], str) else m["content"]):
            k = "content" if "content" in part else "text"
            if isinstance(part.get(k), str): part[k] = part[k].replace("heard in the room: ", "they said to you: ")
    return out
rows.bench.messages = messages
def made(kind, i, side):
    q, a = {"look": L, "work": W, "back": W, "timer": R, "cup": CUP, "plain": PLAIN}[kind][i][:2]; then = {0: ["call: " + q]} | ({1: ['you said: "Let me look."'], 4: [f'you said: "{a}"']} if kind == "look" else {1: [f'you said: "{a}"'], 3: ['you said: "My agent asks: ' + BACK[i] + '"']} if kind == "back" else {1: [f'you said: "{a}"'], 9: [f'you said: "{W[i][2]}"']} if kind == "work" else {1: [f'you said: "{a}"']})
    own_rows.row("names", f"{kind} | {side} | {i}", "20:10", "H" * 24, [(1500, "arrived")], then); r = own_rows.ROWS.pop(); return {**r, "qa": (kind, i, side)}
def run(j):
    return _run(j)
if __name__ == "__main__":
    import stream_see; _call = stream_see.call
    if SEES:
        import base64
        URL = "data:image/jpeg;base64," + base64.b64encode(open(SEES, "rb").read()).decode()
    def call(m):
        if SEES and len(last.raws) >= FROM:
            m = m[:-1] + [{**m[-1], "content": [{"type": "image_url", "image_url": {"url": URL}} if p["type"] == "image_url" else p for p in m[-1]["content"]]}]
        if os.environ.get("EYES"):  # nobefore: its own words of what it saw go, from the moment and from the steps before. news: what a look of its own found new, told once, at the step of the new picture
            text = lambda x, f: {**x, "content": f(x["content"]) if isinstance(x["content"], str) else [{**p, "text": f(p["text"])} if p["type"] == "text" else p for p in x["content"]]}
            if "nobefore" in os.environ["EYES"]: m = [x if x["role"] == "system" else text(x, lambda w: re.sub(r"(?m)^seeing:.*\n", "", re.sub(r'\nWhat you saw before, 3 s ago: "[^"\n]*"', "", w))) for x in m]
            if "news" in os.environ["EYES"] and len(last.raws) == FROM: m = m[:-1] + [text(m[-1], lambda w: w.replace("Your camera's newest picture is attached", os.environ["NEWS"] + "\nYour camera's newest picture is attached"))]
        raw = _call(m)
        if not last.raws:  # the step that has the line: what it does there is left to the voice, and a talk is told so (stream.rs, `its_own`)
            head, _, did = raw.partition("actions:"); last.left = re.findall(r"^- talk: *(.+)$", did, re.M); last.theirs = re.findall(r"^- (\w+: *.+)$", did, re.M); raw = head + "actions: none"
        last.raws.append(raw); return raw
    stream_see.call = call
    sides = os.environ.get("SIDES", "now,fact").split(","); a, b = map(int, os.environ.get("PART", "0/1").split("/")); kind = os.environ.get("KIND", "look")
    rows.STEPS = int(os.environ.get("STEPS", {"look": "8", "work": "12"}.get(kind, "14")))
    J = [(made(kind, i, s), r) for r in range(int(os.environ.get("RUNS", "1"))) for i in range(min(int(os.environ.get("MANY", "99")), len({"look": L, "work": W, "back": W, "timer": R, "cup": CUP, "plain": PLAIN}[kind]))) if i % b == a for s in sides]
    if os.environ.get("DRY"):
        for n in range(5): print(moment(J[-1][0], n, "him at the desk", [], ("standing, 80% up", -1500, "", -1500), {"lamp": None, "them": None}))
        raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as pool: X = list(pool.map(run, J))
    json.dump(X, open(os.environ["OUT"], "w")); print("failed", sum("failed" in r for r in X)); X = [r for r in X if "failed" not in r]
    if SEES:
        for s in sides:
            q = [r for r in X if r["name"].split(" | ")[1] == s]; t = [[(3 * n, v) for n, st in enumerate(r["steps"]) for k, v in st["acts"] if k == "talk"] for r in q]
            print(f"ROW | {kind} | {s} | plays {len(q)} | says what it sees {sum(any(a >= 3 * FROM and re.search(SHOWN, v.lower()) for a, v in x) for x in t)} | first at (s) {sorted(min(a for a, v in x if a >= 3 * FROM and re.search(SHOWN, v.lower())) for x in t if any(a >= 3 * FROM and re.search(SHOWN, v.lower()) for a, v in x))}")
            for r, x in zip(q, t): print("   ", r["name"], x, "| seeing:", [st.get("seeing", "")[:70] for st in r["steps"]][FROM:FROM + 2])
        raise SystemExit
    for s in sides:
        q = [r for r in X if r["name"].split(" | ")[1] == s]; T = [(int(r["name"].split(" | ")[2]), n, v) for r in q for n, st in enumerate(r["steps"]) for k, v in st["acts"] if k == "talk"]; ab = lambda t: bool(re.search((L[t[0]][2] if kind == "look" else W[t[0]][3] if kind in ("work", "back") else ABOUT[t[0]]), t[2].lower()))
        early = [t for t in T if ab(t) and (t[1] < {"look": 4, "work": 9, "back": 99}[kind] if kind != "timer" else 3 * t[1] < R[t[0]][3])]; late = [t for t in T if ab(t) and t not in early]; own = collections.Counter(k if k != "skill" else "web_search" for r in q for st in r["steps"] for k, v in st["acts"] if k in ("task", "timer", "web_search") or (k, v) == ("skill", "web_search")); hands = sum(any(k in ("task", "timer", "web_search") or (k, v) == ("skill", "web_search") for st in r["steps"] for k, v in st["acts"]) for r in q)
        print(f"ROW | {kind} | {s} | plays {len(q)} | plays with a remark about it before the voice {'has it' if kind == 'look' else 'says it'}: {len({t[0] for t in early})} ({len(early)} remarks) | after: {len({t[0] for t in late})} | remarks on anything else {len(T) - len(early) - len(late)} | plays where it takes the matter into its own hands {hands}: {dict(own)}")
        for t in T: print("   ", t[0], {"look": L, "work": W, "back": W, "timer": R}[kind][t[0]][0][:44], f"| {3 * t[1]} s |", "about it" if ab(t) else "else", "|", t[2][:170])
