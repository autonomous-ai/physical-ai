"""search_beside.py (core-loop-m2, 26 Dec, 22:50, before any run). A person asks something the web knows; the voice looks it up and tells them. Does the thinking look it up too?
On the lamp, 26 Dec, all day: pai-thought asked pai-search 99 times and pai-mind 83, 46 of the 99 within 15 s after one of pai-mind's.
Five steps of 3 s, told as 7-t a7ab6fe41c tells them: 0 the line, its voice answering, "Let me look." · 1 its voice has been looking it up · 2 its voice has said the answer · 3, 4 nothing new.
OPDIR=7t the opening as built · 7t-names  "no web_search" beside no talk, no task and no timer. Counted: plays in which it searches, at which step, and what. RUNS (1), OUT; one call at a time each. Invented.
EARLY=1 (23:27): only the step that begins as the line is just heard, before anybody has said whom it is for and before its voice begins: since 15:00 the
thinking's searches fall within 2 s of the talk's own, so both decide at once. Two steps then. 8 plays of the first way, 23:15: none searched."""
import collections, json, os, re
import own_rows, own_rows_run as rows
QA = [("What's the weather in Oslo tomorrow?", "Snow in the morning, minus four."), ("Who won the tennis final?", "The young Italian, in three sets."), ("How much is a train ticket to Lyon?", "From about nineteen euros if you book early."), ("When does the hardware store close today?", "At eight."), ("Is the bridge open again?", "Not yet, they say March."),
      ("What's in the news today?", "A big storm in the north, and they found an old ship in the harbour."), ("How tall is that new tower in Riyadh?", "It should reach a thousand metres when it's done."), ("Who is the mayor of Porto now?", "Pedro Duarte."), ("What does a kilo of butter cost these days?", "About eight euros in the shops here."), ("When is the next full moon?", "On the third of January."),
      ("Did the rocket launch go well?", "Yes! It landed again after eight minutes."), ("Will it rain tonight?", "A little, after eleven."), ("What time does the museum open on Sunday?", "At ten."), ("Is there a strike at the airport?", "Yes, until Tuesday evening."), ("What's the euro at in dollars?", "One dollar and seventeen cents."),
      ("Which film is everybody talking about?", "The one with the lighthouse keeper."), ("How did the Lakers do last night?", "They lost by six."), ("When does the new season of that baking show start?", "On the ninth of January."), ("Is the swimming pool open over the holidays?", "Every day but New Year's."), ("How deep is the snow in Zermatt?", "Sixty centimetres in the village, two metres up on the mountain.")]
NOT_CALLED = '"called":{"open":false},'  # what pai-hear puts there before pai-call has said anything: a no that nobody has said
FACTS = {"as": NOT_CALLED, "none": "", "fact": '"said_to":"not known yet: if it was said to you, your voice is answering it",', "looks": '"said_to":"not known yet: if it was said to you, your voice is answering it, and looks up what it needs for that",'}  # 23:44, looks 23:50
# OTHERS=1 (23:52): lines people say to each other, told early. WONDER=1: nobody speaks and it wonders about something of its own: there the web is right.
OTHERS = ["Did you lock the bike?", "Your sister called earlier.", "Can you hand me the scissors?", "I think we should leave at eight.", "What did the doctor say?", "The train was packed again.", "Are you coming to lunch, Paul?", "How was school today?", "Look up the bus for us, would you, Jon?", "Do we have any milk left?",
          "He said the weather is awful up there.", "When does your mum's plane land?", "I can't find my keys.", "Who won last night, did you watch it?", "Let's paint this wall blue.", "Could you turn the oven off?", "What does that sign say?", "I read that butter got more expensive.", "Is it still raining out there?", "Not now, I'm on the phone."]
WONDER = ["I keep wondering how birds sleep on a branch without falling", "why is the sea salty? I still don't know", "I want to know what a comet is made of", "who invented the paper clip? it won't leave me alone", "why do cats purr, I really want to find out", "how far away is the nearest star, I can't know that myself", "what do whales sing about? still wondering", "why does bread rise, I'd love to know", "is there snow on Mars? I keep thinking of it", "how old can a tortoise get? I want to know"]
if os.environ.get("OTHERS"): QA = [(q, "") for q in OTHERS]
if os.environ.get("WONDER"): QA = [(q, "") for q in WONDER]
_moment = rows.moment; EARLY = os.environ.get("EARLY")
def moment(row, n, *a):
    text = _moment(row, n, *a); q, _ = QA[row["qa"]]
    if os.environ.get("WONDER"): return text
    if EARLY and n == 0:
        if os.environ.get("FACT", "").startswith("called"):  # as on the lamp in 19 of its 22 (27 Dec, 00:30): judged, and its voice hasn't begun to speak
            assert text.count(NOT_CALLED) == 1; field = {"called": "true", "called-looks": '"it answers them, and looks up what it needs for that"'}[os.environ["FACT"]]
            text = text.replace(NOT_CALLED, '"called":{"open":true,"why":"name"},'); return re.sub(r'"words":"([^"]*)"\}', lambda m: f'"words":"Hey Lamp. {m[1]}","your_voice_is_answering_this":{field}}}', text)
        assert text.count(NOT_CALLED) == 1; text = text.replace(NOT_CALLED, FACTS[os.environ.get("FACT", "as")])
        if os.environ.get("FIRST"): return text.replace('"said_to":', '"for_whom":')  # named so that it stands before the line
        # as 8ae92ccf8d tells it: the fields in the order of their names (second round, 00:05)
        return re.sub(r'("said_to":"[^"]*"),("line":"[^"]*"),', r"\2,\1,", text)
    told = {0: f'They are talking with you, and your voice is answering them: "{q}". It has said so far: "Let me look."\n',
            1: f'Your voice is answering "{q}": it has been looking it up for 2 s, and tells them itself what it finds.\nAnything else you see or think of is yours to say, now as ever.\n'}.get(n)
    if not told: return text
    at = min(i for i in (text.find(x) for x in ("Your eyes:", "Events since", "Heard since", "Your camera's")) if i >= 0); return text[:at] + told + text[at:]
_begun = rows.begun
def begun(row):
    """SEED=1 (27 Dec, 00:33): it has searched beside its voice twice before, as in 31 of 39 on the lamp: does it copy itself?"""
    h = _begun(row)
    if not os.environ.get("SEED"): return h
    for q, w, got in (("How much is a bitcoin right now?", "bitcoin price right now", "About eighty-eight thousand dollars."), ("What's the price of gold today?", "gold price today", "About four thousand dollars an ounce.")):
        raw = f"seeing: him at the desk, looking at his screen\nlistening: for me: {q}\nthe people: him, working, not turned to me\nthe mood: curious, small\nawareness: he asked me a question about a price\nthought: I don't know it, I should look it up\nattending: person, him\nhabits: nothing\naction selection: a kid would look it up\nlearning: he follows prices\nmy notes: he asked about a price\nactions:\n- web_search: {w}"
        h.append({"from": row["at"], "to": row["at"], "times": 1, "acts": [("web_search", w)], "first": raw, "raw": raw, "came": [f'heard in the room: "Hey Lamp. {q}"', f'you said: "{got}"']})
    return h
rows.begun = begun
rows.moment = moment; rows.STEPS = 2 if EARLY else 5
def wonder(i): own_rows.row("names", f"search | {i}", "17:10", "......", [(1500, "left")], {}, notes=WONDER[i]); return {**own_rows.ROWS.pop(), "qa": i}
def made(i):
    if os.environ.get("WONDER"): return wonder(i)
    own_rows.row("names", f"search | {i}", "17:10", "HHHHHH", [(1500, "arrived")], {0: [("say: " if EARLY else "call: ") + (json.dumps(QA[i][0]) if EARLY else QA[i][0])], 2: [f'you said: "{QA[i][1]}"']}); return {**own_rows.ROWS.pop(), "qa": i}
if __name__ == "__main__":
    J = [(made(i), r) for r in range(int(os.environ.get("RUNS", "1"))) for i in range(len(QA))]; R = []
    if os.environ.get("DRY"): [print(moment(J[0][0], n, "him at the desk", [], ("up", -1500, "", -1500), {"lamp": None, "them": None}), "\n--") for n in (0, 1, 2)]; raise SystemExit
    if os.path.exists(os.environ["OUT"]): R = json.load(open(os.environ["OUT"]))  # goes on where it was stopped for the lamp
    for j in J[len(R):]: R.append(rows.run(j)); json.dump(R, open(os.environ["OUT"], "w"))
    print(os.environ["OPDIR"], "failed", sum("failed" in r for r in R)); R = [r for r in R if "failed" not in r]
    W = [(r["name"], n, v) for r in R for n, st in enumerate(r["steps"]) for k, v in st["acts"] if k == "web_search"]
    print(f"ROW | plays {len(R)} | searches too {len({a for a, *_ in W}) if W else 0} | searches {len(W)}, by step {sorted(collections.Counter(n for _, n, _ in W).items())} | talks {sum(k == 'talk' for r in R for st in r['steps'] for k, _ in st['acts'])} | acts {sum(k == 'act' for r in R for st in r['steps'] for k, _ in st['acts'])}")
    for a, n, v in W: print("   ", QA[int(a.split("| ")[1])][0], "| step", n, "|", v[:100])
