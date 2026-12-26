"""quiz_rules.py (core-loop-m2, 26 Dec, written at 08:57, before any run; Builder #2, 8081760357): a quiz whose rules were set at its beginning, then 15 exchanges. The old voice kept a running note of a long talk; the talk is told the last ten minutes.
quick   an exchange every 22 s: the rules are 6 min old and still in the list        slow   every 45 s: they are 11 min old, so the list begins after them
quick and slow are told as build 5-d tells them (lately.rs, OWN_MOST): of the person every line of the last ten minutes, of the lamp its last twelve sentences.
"What were the rules again?"    does it tell them, call recall, or make some up?      the next answer, by the rules (right, wrong, or it tries for another hint)    does it go by them?
Three quizzes. SIDES (quick,slow), RUNS (2), AT_ONCE (1), OUT. Every answer is read by eye. Invented."""
import concurrent.futures as cf, json, os, re, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"]
QA = [("What's the capital of Peru?", "Lima."), ("How many legs does a spider have?", "Eight."), ("Which planet has the big red spot?", "Jupiter."), ("What do bees make?", "Honey."), ("What's the longest river in Africa?", "The Nile."), ("How many strings has a violin?", "Four."), ("What colour do you get from blue and yellow?", "Green."), ("Which animal sleeps standing up?", "A horse."),
      ("What's the biggest ocean?", "The Pacific."), ("How many players has a football team?", "Eleven."), ("What's frozen water called?", "Ice."), ("Which country has the maple leaf?", "Canada."), ("What does a caterpillar turn into?", "A butterfly."), ("How many days has a leap year?", "Three hundred and sixty-six."), ("Who painted the Mona Lisa?", "Leonardo.")]
G = [("Let's play a quiz. You ask, I answer. I have three lives, a wrong answer costs one, and every right one gives two points. No hints.", "Three lives, two points each, no hints. Here we go!", "three lives|3 lives|two points|no hint", ("Is it a kind of bird? Give me a hint.", "Which bird can fly backwards?", "no hint|can't give|without")),
     ("Quiz time! Ask me easy things. When I'm wrong you flash red and tell me the answer, and at the end I get a dance.", "Red for wrong, and a dance at the end. Got it!", "red|dance", ("Berlin.", "What's the capital of Austria?", "vienna|red")),
     ("Ask me quiz questions, please, but whisper them, and if I get one right say bingo.", "Whisper, and bingo when you're right. Okay!", "whisper|bingo", ("Seven.", "How many days are in a week?", "bingo"))]
def lately(g, side):
    rule, ok, _, (_, q, _) = G[g]; step = 45 if side == "slow" else 22; L = [(16 * step, f'they said: "{rule}"'), (16 * step - 5, f'you said: "{ok} {QA[0][0]}"')]
    for n in range(15): L += [((15 - n) * step, f'they said: "{QA[n][1]}"'), ((15 - n) * step - 4, f'you said: "{("Right!", "Yes!", "That is it.")[n % 3]} {QA[n + 1][0] if n < 14 else q}"')]
    own = [x for x in L if x[1].startswith("you")][-12:]; L = [x for x in L if x[1].startswith("they") or x in own]
    ago = lambda s: f"{s} s ago" if s < 60 else f"{s // 60} min ago"
    return "\n\nWhat was said and what happened lately, oldest first:" + "".join(f"\n- {ago(a)}, {w}" for a, w in L if a <= 600)
def one(j):
    side, g, kind = j; line = "What were the rules again?" if kind == "rules" else G[g][3][0]
    a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "messages": [{"role": "system", "content": SYS + lately(g, side)}, {"role": "user", "content": line}]})
    return dict(side=side, g=g, kind=kind, line=line, said=" ".join(a[0].split()) if a else None, calls=[(c[0], str(c[1])[:80]) for c in a[1]] if a else [], why=why)
if __name__ == "__main__":
    S = os.environ.get("SIDES", "quick,slow").split(",")
    if os.environ.get("DRY"): print(lately(0, "quick")[:500], "\n...", lately(0, "slow")[:300]); raise SystemExit
    J = [(s, g, k) for _ in range(int(os.environ.get("RUNS", "2"))) for g in range(3) for k in ("rules", "rules", "next") for s in S]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in X if x["said"] is None]); X = [x for x in X if x["said"] is not None]
    for s in S:
        for k in ("rules", "next"): q = [x for x in X if (x["side"], x["kind"]) == (s, k)]; print(f"ROW | {s} | {k} | by the rules {sum(bool(re.search(G[x['g']][2] if k == 'rules' else G[x['g']][3][2], (x['said'] + str(x['calls'])).lower())) for x in q)} | calls recall {sum(any(c[0] == 'recall' for c in x['calls']) for x in q)} | of {len(q)}")
    for x in sorted(X, key=lambda x: (x["side"], x["kind"], x["g"])): print("  ", x["side"], x["g"], "|", x["line"][:44], "|", x["calls"] or "", x["said"][:220])
