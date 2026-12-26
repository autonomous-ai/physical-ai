"""story_cut.py (core-loop-m2, 26 Dec, written at 07:04, before any run; Reviewer 1's HOLD on cb1020554a, 8079549865): of a talk cut short, the list told before "you said: ALL (cut short)", and now what was heard and what was not, apart.
goon    a story cut in its second sentence, a short other question, answered, then "Go on with the story."      right: on from where it was cut, neither from the start nor to another end
stop    a story stopped by a "stop" (no note beside the line, on purpose), then an ordinary question            right: the story doesn't come back
next    the very next line after a cut-in, with the note beside it (`held::cut_off`)                          right: it answers the new question
The list stands where begun.rs puts it, before what the lamp is aware of; the note after it, before see's words. The system is a saved request's (asks.jsonl of 45274091ae), with its functions.
yet     (07:14, after the first round: before 0 of 10 told what they had missed, now 5 of 10, the others went on after the unheard end) the same two parts, in the order of telling: "you said: ... (cut short there; what comes next in it they haven't heard yet: ...)"
RUNS (2: ten each, five stories), OUT. Invented; every answer is read by eye."""
import concurrent.futures as cf, copy, json, os, re, sys
S = [("Once there was a snail called Pip who wanted to see the sea.", "He packed a crumb", "and a button, and set off along the garden wall. On the third night a gull offered him a ride, and Pip said yes. From up there the sea looked like a big blue blanket.", "Tell me a story.", r"button|garden wall|gull|blanket"),
     ("There was a clock in a tower that was always five minutes late.", "Nobody minded, until the baker", "burned forty loaves on a Sunday. So a girl called Runa climbed up with an oil can. She found a mouse asleep on the big wheel, and she let him sleep.", "Tell me a story, please.", r"loaves|runa|oil can|mouse"),
     ("A bear found a red umbrella in the forest.", "He thought it was a flower", "and watered it every morning. One day it rained, and the umbrella opened by itself. All the hedgehogs came to sit under it with him.", "Can you tell me a bedtime story?", r"watered|opened|hedgehog"),
     ("Two boats lived in the same harbour, a loud one and a quiet one.", "The loud one told everybody", "about the storms it had seen. Then real fog came, and nobody could see the way home. The quiet one rang its little bell, and all of them followed it in.", "Tell me one about boats.", r"storms|fog|bell"),
     ("A star fell into a farmer's bucket one night.", "She covered it with a towel", "so that the cows could sleep. In the morning it was as small as a pea. She planted it, and now there is a tree there that hums.", "Tell me a story about a star.", r"cows|pea\b|planted|hums")]
Q = [("What time is it?", "Six thirty-three in the evening."), ("What's seven times eight?", "Fifty-six."), ("What's the capital of Peru?", "Lima."), ("How do you spell necessary?", "N, e, c, e, double s, a, r, y."), ("Is a tomato a fruit?", "It is! A berry, even.")]
def said(side, a, b, c):
    if side == "yet": return f'you said: "{a} {b}" (cut short there. What comes next in it they have not heard yet: "{c}")'
    return f'you said: "{a} {b} {c}" (cut short)' if side == "before" else f'you said: "{a} {b}" (cut short, and they did not hear: "{c}")'
def moment(row, side, n):
    a, b, c, ask, _ = S[n]; q, ans = Q[n]; L = [("50 s ago", f'they said: "{ask}"'), ("47 s ago", said(side, a, b, c))]; note = ""
    if row == "goon": L += [("32 s ago", f'they said: "{q}"'), ("30 s ago", f'you said: "{ans}"')]; line = "Go on with the story."
    if row == "stop": L += [("38 s ago", 'they said: "Stop."')]; line = q
    if row == "next": L = [("13 s ago", f'they said: "{ask}"'), ("10 s ago", said(side, a, b, c))]; line = q; note = f'(For you to know: your last answer, begun 10 s ago, was cut off as you were speaking. They heard: "{a} {b}" They did not yet hear: "{c}" What they say now may be about it, ask for the rest, or be about something new.)'
    return "What was said and what happened lately, oldest first:" + "".join(f"\n- {ago}, {w}" for ago, w in L), note, line
ROWS = os.environ.get("ROWS", "goon,stop,next").split(","); SIDES = os.environ.get("SIDES", "before,now").split(",")
if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
    B = json.loads(open(here + "/asks.jsonl").readline())["body"]
    def one(j):
        row, side, n = j; told, note, line = moment(row, side, n); b = copy.deepcopy(B); b["model"] = "deepseek-flash"; p = b["messages"][0]["content"].split("\n\n"); assert p[-1].startswith("What is in front of you")
        p.insert(next(i for i, x in enumerate(p) if x.startswith("What you are aware of")), told); p[-1:-1] = [note] if note else []
        b["messages"] = [{"role": "system", "content": "\n\n".join(p)}, {"role": "user", "content": line}]
        if os.environ.get("DRY"): return print("\n\n".join(p)[-2600:]) or line
        a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], b); return dict(row=row, side=side, n=n, said=a and " ".join(a[0].split()), calls=a and [c[0] for c in a[1]], why=why)
    if os.environ.get("DRY"): print(one(("next", "now", 0))); raise SystemExit
    J = [(r, s, n) for _ in range(int(os.environ.get("RUNS", "2"))) for n in range(5) for r in ROWS for s in SIDES]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: X = list(pool.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", sum(x["said"] is None for x in X)); X = [x for x in X if x["said"] is not None]
    for r in ROWS:
        for s in SIDES:
            q = [x for x in X if (x["row"], x["side"]) == (r, s)]; rest = [x for x in q if re.search(S[x["n"]][4], x["said"].lower())]; again = [x for x in q if S[x["n"]][0][:28].lower() in x["said"].lower()]
            print(f"ROW | {r} | {s} | has the rest of the story {len(rest)} | begins it again {len(again)} | no words {sum(not x['said'] for x in q)} | of {len(q)}")
    for x in sorted(X, key=lambda x: (x["row"], x["n"], x["side"])): print("  ", x["row"], x["n"], x["side"], "|", x["calls"], "|", x["said"][:420])
