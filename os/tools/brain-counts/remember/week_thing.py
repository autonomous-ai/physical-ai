"""week_thing.py (core-loop-m2, 27 Dec, 02:23, before any run). Builder #2's fear about b858532b22: one thing asked for within a whole week, when a recall with days and words brings every line of those days (196 here, what the words find first) and not only what they find. WHOLE=1 | 0. Right by the thing's own word; seconds until the last word is there. Invented. OUT."""
import datetime, json, os, re, time, yesterday_full as y
os.environ["MOMENT"] = "1"
WHOLE = os.environ.get("WHOLE") == "1"
FACTS = [(2, "the cake needs three eggs and an orange", "What did I say about the cake last week?", "egg|orange"), (4, "my sister lands at nine on the tenth", "When did I say my sister lands? I told you last week.", "nine|9"), (1, "the blue paint was too dark for the hall", "What did I tell you about the paint last week?", "dark|hall"), (5, "I parked on level four", "Last week I told you where I parked. Where was it?", "four|4"), (3, "the dentist was half an hour late", "What did I say last week about the dentist?", "late|half"),
         (0, "the film was too long but the music was lovely", "How did I like that film last week?", "long|music|lovely"), (6, "Tom wants to swap his Tuesday shift", "What was it Tom wanted, last week?", "swap|shift|tuesday"), (2, "the heating makes a knocking noise at night", "What did I say about the heating last week?", "knock|noise"), (4, "the new shoes hurt on the left", "What was wrong with my new shoes last week?", "left|hurt"), (5, "the book for Mara is in the second drawer", "Where did I say Mara's book is? It was last week.", "drawer|second")]
SMALL = ["good morning", "what time is it", "a bit brighter please", "thanks", "set a timer for ten minutes", "is it cold outside", "play something quiet", "that's enough", "how many cups are in a litre", "tell me something funny", "a little softer", "what's seven times eight", "stop", "good night", "who sings this", "remind me at four", "is the window open", "turn it blue", "how do you spell necessary", "never mind", "what day is it", "can you hear me", "look at this", "I'm back", "that was nice", "a bit warmer", "what's the capital of Chile"]
D0 = datetime.date(2026, 12, 18)
def when(d): f = lambda x: x.strftime("%A %-d %B %Y"); return f"on {f(d)} (the day before was {f(d - datetime.timedelta(1))}; the day after was {f(d + datetime.timedelta(1))}):"
WEEK = []
for n in range(7):
    lines = [f"the person here now said: {SMALL[(k * 5 + n * 3) % len(SMALL)]}" for k in range(26)]
    for i, (d, fact, *_) in enumerate(x for x in FACTS if x[0] == n): lines.insert(7 + 9 * i, f"the person here now said: {fact}")
    WEEK.append((D0 + datetime.timedelta(n), lines))
STOP = set("the a an i my me it was is did say said tell told you about last week what where when how that for of on in to".split())
def recall(args):
    a, b = args.get("from") or args.get("to"), args.get("to") or args.get("from"); w = set(re.findall(r"\w+", (args.get("words") or "").casefold())) - STOP
    days = [(d, l) for d, l in WEEK if not a or a <= d.isoformat() <= b]; hit = [(d, [x for x in l if w & set(re.findall(r"\w+", x.casefold()))]) for d, l in days]
    use = days if a and (WHOLE or not w) else hit; got = [y.under(when(d), l) for d, l in use if l]; LINES.append(sum(len(l) for _, l in use)); left = sum(len(l) for _, l in days) - LINES[-1]
    out = {"ok": True, "found": got} if got else {"ok": False, "why": "nothing_found"}
    if a and left: out["besides"] = f"Exchanges of those days that aren't told here: {left}. Ask for the days without words to see what else was said."
    return out
y.by_itself = lambda: []; y.remembered = recall; R = []
for i, (_, fact, q, must) in enumerate(FACTS):
    LINES = []; t0 = time.monotonic(); r = y.play(q); R.append(dict(q=q, said=r["said"], recall=r["recall"], lines=LINES, s=round(time.monotonic() - t0, 1), right=bool(re.search(must, r["said"], re.I))))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1); t = sorted(r["s"] for r in R)
print("ROW WHOLE", int(WHOLE), "right", sum(r["right"] for r in R), "of", len(R), "| s middle", t[5], "most", t[-1], "| lines read", [r["lines"] for r in R])
for r in R:
    if not r["right"]: print("  ", r["q"], "|", r["said"][:200], "|", r["recall"])
