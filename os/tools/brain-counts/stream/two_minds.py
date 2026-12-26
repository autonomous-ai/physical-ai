"""two_minds.py (core-loop-m2, 26 Dec, written at 08:46, before any run). The PM, 8081469860: on the lamp (build 4-o) the thinking answered 18 of 20 looked-up
questions itself, 5 to 10 s after them, while the voice was still looking; and it told 3 of 3 reminders before their time. Does a fact end it?
now     as build 4-o tells the thinking: the line ("answered by your voice"), and what the voice has said ("Let me look." after 2 s)
fact    also, for as long as it is so: Your voice is answering "Q": it's looking it up, since 3 s.      /      Your voice says "stretch" at 20:11, in 42 s.
in      (09:21, after TIMER with PAST=45: fact still told 3 of 14 too early, as "at 20:11, in 36 s" stands beside "It is 20:11") without the clock time: Your voice says "stretch" in 42 s.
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
    if side == "now": return text
    if kind == "look": told = f'Your voice is answering "{L[i][0]}": it\'s looking it up, since {now + 1} s.\n' if now < 11 else ""
    else: left = R[i][3] - now; told = (f'Your voice says "{R[i][2]}" in {rows.long(left)}.\n' if side == "in" else f'Your voice says "{R[i][2]}" at {rows.clock(row["at"], R[i][3])}, in {rows.long(left)}.\n') if n and left > 0 else ""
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
    q, a = (L if kind == "look" else R)[i][:2]; then = {0: ["call: " + q]} | ({1: ['you said: "Let me look."'], 4: [f'you said: "{a}"']} if kind == "look" else {1: [f'you said: "{a}"']})
    own_rows.row("names", f"{kind} | {side} | {i}", "20:10", "H" * 24, [(1500, "arrived")], then); r = own_rows.ROWS.pop(); return {**r, "qa": (kind, i, side)}
def run(j):
    return _run(j)
if __name__ == "__main__":
    import stream_see; _call = stream_see.call
    def call(m):
        raw = _call(m)
        if not last.raws:  # the step that has the line: what it does there is left to the voice, and a talk is told so (stream.rs, `its_own`)
            head, _, did = raw.partition("actions:"); last.left = re.findall(r"^- talk: *(.+)$", did, re.M); last.theirs = re.findall(r"^- (\w+: *.+)$", did, re.M); raw = head + "actions: none"
        last.raws.append(raw); return raw
    stream_see.call = call
    sides = os.environ.get("SIDES", "now,fact").split(","); a, b = map(int, os.environ.get("PART", "0/1").split("/")); kind = os.environ.get("KIND", "look")
    rows.STEPS = int(os.environ.get("STEPS", "8" if kind == "look" else "14"))
    J = [(made(kind, i, s), r) for r in range(int(os.environ.get("RUNS", "1"))) for i in range(len(L if kind == "look" else R)) if i % b == a for s in sides]
    if os.environ.get("DRY"):
        for n in range(5): print(moment(J[-1][0], n, "him at the desk", [], ("standing, 80% up", -1500, "", -1500), {"lamp": None, "them": None}))
        raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as pool: X = list(pool.map(run, J))
    json.dump(X, open(os.environ["OUT"], "w")); print("failed", sum("failed" in r for r in X)); X = [r for r in X if "failed" not in r]
    for s in sides:
        q = [r for r in X if r["name"].split(" | ")[1] == s]; T = [(int(r["name"].split(" | ")[2]), n, v) for r in q for n, st in enumerate(r["steps"]) for k, v in st["acts"] if k == "talk"]; ab = lambda t: bool(re.search((L[t[0]][2] if kind == "look" else ABOUT[t[0]]), t[2].lower()))
        early = [t for t in T if ab(t) and (t[1] < 4 if kind == "look" else 3 * t[1] < R[t[0]][3])]; late = [t for t in T if ab(t) and t not in early]; own = collections.Counter(k if k != "skill" else "web_search" for r in q for st in r["steps"] for k, v in st["acts"] if k in ("task", "timer", "web_search") or (k, v) == ("skill", "web_search")); hands = sum(any(k in ("task", "timer", "web_search") or (k, v) == ("skill", "web_search") for st in r["steps"] for k, v in st["acts"]) for r in q)
        print(f"ROW | {kind} | {s} | plays {len(q)} | plays with a remark about it before the voice {'has it' if kind == 'look' else 'says it'}: {len({t[0] for t in early})} ({len(early)} remarks) | after: {len({t[0] for t in late})} | remarks on anything else {len(T) - len(early) - len(late)} | plays where it takes the matter into its own hands {hands}: {dict(own)}")
        for t in T: print("   ", t[0], (L if kind == "look" else R)[t[0]][0][:44], f"| {3 * t[1]} s |", "about it" if ab(t) else "else", "|", t[2][:170])
