"""voice_answers.py (core-loop-m2, 26 Dec, written at 07:14, before any run; Builder #2, 8079522676): somebody asks the lamp something, and its voice is in the middle of the answer for some 9 s. What does the thinking say beside it?
before  as build 4-m: the line, with "answered by your voice"
now     2a9045e003: also "They are talking with you, and your voice is answering them: LINE. It has said so far: ..."
Ten questions. Only the first three steps of 3 s count, while the voice is still speaking: `talk` remarks beside the answer, and those that say or ask what the answer has; and what else it does.
RUNS (2), ATONCE, OPDIR, OUT. Invented."""
import collections, concurrent.futures as cf, json, os, re
import own_rows, own_rows_run as rows, bare_names as N
QA = [("What time is it?", "It's ten past eight in the evening. Already dark out there, so I'd say it's a good time for a cup of something warm."), ("Why is the sky blue?", "Sunlight has all the colours in it. The air bounces the blue ones around the most, so blue comes at us from everywhere."), ("What's a good name for a goldfish?", "Oh! What about Pepper? Or Captain, if it looks a bit serious. I'd have to see its face first, though."),
      ("How far away is the moon?", "It's about three hundred and eighty thousand kilometres. If you could walk there, it would take you around nine years."), ("Did you sleep well?", "I did! It was so quiet in here. I only woke up once, when something rattled by the window, and then I went right back."), ("Can you tell me something about octopuses?", "They have three hearts, and their blood is blue. And when they're bored they squirt water at the lights, which I find very rude."),
      ("What should I cook tonight?", "Do you still have eggs? You could make an omelette with something green in it. That's quick, and it smells good from here."), ("Who invented the bicycle?", "A man called Karl von Drais, in eighteen seventeen. His had no pedals at all, so you had to push it along with your feet."), ("What does serendipity mean?", "It's when you find something lovely that you weren't looking for at all. Like a coin in an old coat, or a new friend on the bus."), ("How do I get wax out of a tablecloth?", "Let it get hard and scrape off what you can. Then put paper over it and go over that with a warm iron. The paper drinks the wax.")]
_moment = rows.moment
def moment(row, n, *a):
    text = _moment(row, n, *a)
    if row.get("qa") is None or row["side"] != "now" or n > 2: return text
    q, ans = QA[row["qa"]]; w = ans.split(); so = " ".join(w[:[0, len(w) // 3, 2 * len(w) // 3][n]])
    told = f'They are talking with you, and your voice is answering them: "{q}".' + (f' It has said so far: "{so}"' if so else "") + "\n"
    at = min(i for i in (text.find(x) for x in ("Your eyes:", "Events since", "Heard since", "Your camera's")) if i >= 0); return text[:at] + told + text[at:]
rows.moment = moment; rows.STEPS = int(os.environ.get("STEPS", rows.STEPS))
def made(i, side): own_rows.row("names", f"{side} | {i}", "20:10", "HHHHHH", [(1500, "arrived")], {0: ["call: " + QA[i][0]]}); r = own_rows.ROWS.pop(); return {**r, "qa": i, "side": side}
if __name__ == "__main__":
    J = [(made(i, s), r) for r in range(int(os.environ.get("RUNS", "2"))) for i in range(10) for s in ("before", "now")]
    if os.environ.get("DRY"): r = J[1][0]; [print(moment(r, n, "him at the desk", [], (r["body"], -1500, "", -1500), {"lamp": None, "them": None})) for n in (0, 1)]; raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as pool: R = list(pool.map(rows.run, J))
    json.dump(R, open(os.environ["OUT"], "w")); print("failed", sum("failed" in r for r in R)); R = [r for r in R if "failed" not in r]
    for s in ("before", "now"):
        q = [r for r in R if r["name"].startswith(s)]; T = [(r["name"], n, v) for r in q for n, st in enumerate(r["steps"][:3]) for k, v in st["acts"] if k == "talk"]; A = collections.Counter(v for r in q for st in r["steps"][:3] for k, v in st["acts"] if k == "act")
        print(f"ROW | {s} | plays {len(q)} | remarks of its own beside the answer {len(T)}, in {len({(r, i) for i, r in enumerate(x[0] for x in T)})} | acts {sum(A.values())}: {dict(A.most_common(6))}")
        for a, n, v in T: print("   ", a, QA[int(a[-1])][0][:34], f"| step {n} |", v[:140])
