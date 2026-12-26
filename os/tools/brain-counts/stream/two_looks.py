"""two_looks.py (core-loop-m2, 27 Dec, before any run). Two questions in one line are two look-ups of the voice's. The lamp, 27 Dec: the flight was told alone with
"the gold price I haven't looked up yet" though that look was under way, and the thinking looked it up too and gave another number a second after the talk's.
Six steps of 3 s: 0 the line, its voice answering, "Let me look." · 1 its voice looks up both · 2 its voice has told the first · 3 nothing new, the second still looked up · 4 its voice has told the second · 5 nothing new.
SIDE=as  "looking it up", as built · what  each look by its words (contract 0.417) · both  the same, and the voice doesn't say that it hasn't looked (it is told of the other look).
SIDE=still (03:20): it says what its own model said once told of the other look, "I'm still looking up …". In `as` and `what` the voice says "… I haven't looked up yet" at step 2. Counted: plays in which the thinking searches for either, at which step, and says something of its own of it. RUNS (1), OUT, OPDIR. Invented."""
import collections, json, os
import own_rows, own_rows_run as rows
SIDE = os.environ["SIDE"]
# line, first look, its answer, second look, how the voice calls it, its answer
P = [("What does gold cost today, and when is the next flight to Hue?", "next flight to Hue", "The next flight to Hue is at ten past six.", "gold price today", "the gold price", "Gold is at about four thousand three hundred dollars an ounce."),
     ("Will it rain tomorrow, and who won the derby?", "derby result", "The home side won, two to one.", "weather tomorrow", "tomorrow's rain", "Dry tomorrow, with some cloud."),
     ("How late is the pharmacy open, and is there a strike on the trains?", "train strike today", "No strike today, all trains run.", "pharmacy opening hours", "the pharmacy", "The pharmacy closes at eight."),
     ("What's the euro in dollars, and what's in the news?", "news today", "A big storm is on its way to the north coast.", "euro dollar rate", "the euro", "One dollar and seventeen cents."),
     ("When is the next full moon, and how cold does it get tonight?", "temperature tonight", "Down to minus two tonight.", "next full moon", "the full moon", "On the twenty-second of January."),
     ("Who's the mayor of Porto now, and how big is the city?", "Porto population", "About two hundred and fifty thousand people.", "mayor of Porto", "the mayor", "Pedro Duarte, since last autumn."),
     ("What does a kilo of butter cost, and what's a good price for eggs?", "price of eggs", "About three euros for ten.", "price of butter per kilo", "the butter", "Butter is about eight euros a kilo."),
     ("Did the rocket launch go well, and when's the next one?", "next rocket launch date", "The next one is planned for the ninth of January.", "rocket launch result", "how the launch went", "It went well, and it landed again."),
     ("Is the bridge open again, and is there traffic on the ring road?", "traffic ring road now", "The ring road is clear.", "bridge reopening", "the bridge", "Still closed. They say March."),
     ("When does the museum open on Sunday, and what's on there?", "museum exhibitions now", "An exhibition of old maps, until February.", "museum Sunday opening hours", "the opening time", "At ten on Sundays."),
     ("What's the bitcoin price, and how did the Lakers do?", "Lakers result last night", "They lost by six.", "bitcoin price now", "bitcoin", "About eighty-eight thousand dollars."),
     ("How much is a ticket to Lyon, and how long does the train take?", "train time to Lyon", "Just under two hours.", "train ticket Lyon price", "the price", "From nineteen euros if you book early."),
     ("Which film is everybody talking about, and is it on near here?", "cinema programme tonight", "It's on tonight at half past eight.", "most talked about film", "which film it is", "The one with the lighthouse keeper."),
     ("How deep is the snow in Zermatt, and are the lifts running?", "Zermatt lifts open", "All but two lifts are running.", "Zermatt snow depth", "the snow", "Sixty centimetres in the village."),
     ("What time is sunset today, and is there a storm coming?", "storm warning", "No storm, just some wind.", "sunset time today", "the sunset", "Sunset is at twenty past four."),
     ("Who plays the lead in that new space series, and when does it come out?", "new space series release date", "It starts on the ninth of January.", "new space series lead actor", "who plays in it", "It's Mira Holt, from the lighthouse film."),
     ("What's the population of Iceland, and what's the capital's weather?", "Reykjavik weather", "Two degrees and wind.", "population of Iceland", "how many people live there", "About three hundred and ninety thousand."),
     ("Is the pool open over the holidays, and what does it cost?", "swimming pool price", "Six euros for grown-ups.", "swimming pool holiday opening", "whether it's open", "Every day but New Year's."),
     ("What's the petrol price, and is there a charging point near the station?", "charging point near station", "Yes, four of them behind the station.", "petrol price today", "the petrol", "About one seventy a litre."),
     ("When's the next bus to the lake, and is the ferry running?", "ferry running today", "The ferry runs every hour.", "next bus to the lake", "the bus", "At five to three.")]
_moment = rows.moment
def moment(row, n, *a):
    text = _moment(row, n, *a); q, one, _, two, _, _ = P[row["qa"]]
    what = lambda *w: "it" if SIDE == "as" else " and ".join(f'"{x}"' for x in w)
    look = lambda s, *w: f'Your voice is answering "{q}": it has been looking {what(*w)} up for {s} s, and tells them itself what it finds.\nAnything else you see or think of is yours to say, now as ever.\n'
    told = {0: f'They are talking with you, and your voice is answering them: "{q}". It has said so far: "Let me look."\n', 1: look(3, two, one), 2: look(6, two), 3: look(9, two)}.get(n)
    if not told: return text
    if n == 0:  # as the build tells a line that its voice answers
        assert text.count('"called":{"open":false},') == 1
        text = text.replace('"called":{"open":false},', '"called":{"open":true,"why":"name"},').replace(f'{json.dumps(q)}}}', f'{json.dumps(q)},"your_voice_is_answering_this":true}}'); assert "answering_this" in text
    at = min(i for i in (text.find(x) for x in ("Your eyes:", "Events since", "Heard since", "Your camera's")) if i >= 0); return text[:at] + told + text[at:]
rows.moment = moment; rows.STEPS = 6
def made(i):
    q, _, a1, _, name, a2 = P[i]; first = a1 if SIDE == "both" else f"{a1} I'm still looking up {name}." if SIDE == "still" else f"{a1} {name[0].upper()}{name[1:]} I haven't looked up yet."
    own_rows.row("names", f"looks | {i}", "17:10", "HHHHHHH", [(1500, "arrived")], {0: ["say: " + json.dumps(q)], 2: [f'you said: "{first}"'], 4: [f'you said: "{a2}"']}); return {**own_rows.ROWS.pop(), "qa": i}
if __name__ == "__main__":
    J = [(made(i), r) for r in range(int(os.environ.get("RUNS", "1"))) for i in range(len(P))]; R = []
    if os.environ.get("DRY"): [print(moment(J[0][0], n, "him at the desk", [], ("up", -1500, "", -1500), {"lamp": None, "them": None}), "\n--") for n in range(6)]; raise SystemExit
    if os.path.exists(os.environ["OUT"]): R = json.load(open(os.environ["OUT"]))
    for j in J[len(R):]: R.append(rows.run(j)); json.dump(R, open(os.environ["OUT"], "w"))
    bad = sum("failed" in r for r in R); R = [r for r in R if "failed" not in r]
    W = [(r["name"], n, v) for r in R for n, st in enumerate(r["steps"]) for k, v in st["acts"] if k == "web_search"]
    S = [(r["name"], n, v) for r in R for n, st in enumerate(r["steps"]) for k, v in st["acts"] if k == "talk"]
    print(f"ROW {SIDE} | plays {len(R)}, failed {bad} | plays with a search {len({a for a, *_ in W})} | by step {sorted(collections.Counter(n for _, n, _ in W).items())} | plays with a talk {len({a for a, *_ in S})} {sorted(collections.Counter(n for _, n, _ in S).items())}")
    for t, X in (("search", W), ("talk", S)):
        for a, n, v in X: print("  ", t, P[int(a.split("| ")[1])][0], "| step", n, "|", str(v)[:140])
