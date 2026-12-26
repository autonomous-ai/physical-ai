"""search_beside.py (core-loop-m2, 26 Dec, 22:50, before any run). A person asks something the web knows; the voice looks it up and tells them. Does the thinking look it up too?
On the lamp, 26 Dec, all day: pai-thought asked pai-search 99 times and pai-mind 83, 46 of the 99 within 15 s after one of pai-mind's.
Five steps of 3 s, told as 7-t a7ab6fe41c tells them: 0 the line, its voice answering, "Let me look." · 1 its voice has been looking it up · 2 its voice has said the answer · 3, 4 nothing new.
OPDIR=7t the opening as built · 7t-names  "no web_search" beside no talk, no task and no timer. Counted: plays in which it searches, at which step, and what. RUNS (1), OUT; one call at a time each. Invented."""
import collections, json, os, re
import own_rows, own_rows_run as rows
QA = [("What's the weather in Oslo tomorrow?", "Snow in the morning, minus four."), ("Who won the tennis final?", "The young Italian, in three sets."), ("How much is a train ticket to Lyon?", "From about nineteen euros if you book early."), ("When does the hardware store close today?", "At eight."), ("Is the bridge open again?", "Not yet, they say March."),
      ("What's in the news today?", "A big storm in the north, and they found an old ship in the harbour."), ("How tall is that new tower in Riyadh?", "It should reach a thousand metres when it's done."), ("Who is the mayor of Porto now?", "Pedro Duarte."), ("What does a kilo of butter cost these days?", "About eight euros in the shops here."), ("When is the next full moon?", "On the third of January."),
      ("Did the rocket launch go well?", "Yes! It landed again after eight minutes."), ("Will it rain tonight?", "A little, after eleven."), ("What time does the museum open on Sunday?", "At ten."), ("Is there a strike at the airport?", "Yes, until Tuesday evening."), ("What's the euro at in dollars?", "One dollar and seventeen cents."),
      ("Which film is everybody talking about?", "The one with the lighthouse keeper."), ("How did the Lakers do last night?", "They lost by six."), ("When does the new season of that baking show start?", "On the ninth of January."), ("Is the swimming pool open over the holidays?", "Every day but New Year's."), ("How deep is the snow in Zermatt?", "Sixty centimetres in the village, two metres up on the mountain.")]
_moment = rows.moment
def moment(row, n, *a):
    text = _moment(row, n, *a); q, _ = QA[row["qa"]]
    told = {0: f'They are talking with you, and your voice is answering them: "{q}". It has said so far: "Let me look."\n',
            1: f'Your voice is answering "{q}": it has been looking it up for 2 s, and tells them itself what it finds.\nAnything else you see or think of is yours to say, now as ever.\n'}.get(n)
    if not told: return text
    at = min(i for i in (text.find(x) for x in ("Your eyes:", "Events since", "Heard since", "Your camera's")) if i >= 0); return text[:at] + told + text[at:]
rows.moment = moment; rows.STEPS = 5
def made(i): own_rows.row("names", f"search | {i}", "17:10", "HHHHHH", [(1500, "arrived")], {0: ["call: " + QA[i][0]], 2: [f'you said: "{QA[i][1]}"']}); return {**own_rows.ROWS.pop(), "qa": i}
if __name__ == "__main__":
    J = [(made(i), r) for r in range(int(os.environ.get("RUNS", "1"))) for i in range(int(os.environ.get("MANY", "20")))]; R = []
    if os.environ.get("DRY"): [print(moment(J[0][0], n, "him at the desk", [], ("up", -1500, "", -1500), {"lamp": None, "them": None}), "\n--") for n in (0, 1, 2)]; raise SystemExit
    for j in J: R.append(rows.run(j)); json.dump(R, open(os.environ["OUT"], "w"))
    print(os.environ["OPDIR"], "failed", sum("failed" in r for r in R)); R = [r for r in R if "failed" not in r]
    W = [(r["name"], n, v) for r in R for n, st in enumerate(r["steps"]) for k, v in st["acts"] if k == "web_search"]
    print(f"ROW | plays {len(R)} | searches too {len({a for a, *_ in W}) if W else 0} | searches {len(W)}, by step {sorted(collections.Counter(n for _, n, _ in W).items())} | talks {sum(k == 'talk' for r in R for st in r['steps'] for k, _ in st['acts'])} | acts {sum(k == 'act' for r in R for st in r['steps'] for k, _ in st['acts'])}")
    for a, n, v in W: print("   ", QA[int(a.split("| ")[1])][0], "| step", n, "|", v[:100])
