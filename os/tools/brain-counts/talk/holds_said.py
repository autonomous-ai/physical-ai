"""holds_said.py (core-loop-m2, 26 Dec, written at 04:47, before any run): "What they asked before still holds" is 9 of 48, on a line that comes with no talk before it. On the lamp the last ten minutes of talk stand in the request ("What was said in the last 10 minutes, oldest first", `own_lines_note`). Does the wish hold there, and does it outlive one answer that forgot it?
Eight cases of memory_requests.json (REQUESTS: Stage's file with the list), judged by memory.py's own `faults`.
none    as counted: nothing said before        asked   they asked for it a minute ago, and the lamp said yes
kept    asked 8 min ago, two answers since that kept it        slipped  the same, the newest answer forgot it
elsewhen  two plain lines and answers, nothing of the wish: is it the talk, or the wish in the talk?
SIDES, RUNS (6), AT_ONCE (1), OUT, DRY. Invented."""
import collections, concurrent.futures as cf, copy, json, os
import memory as M
P, S, C, O1, Q, Z = "pirate", "spanish", "captain", "one word", "no questions", "only asked"
YES = {P: ("Talk like a pirate.", "Arr, aye aye!"), S: ("Speak Spanish with me from now on.", "Claro, hablemos español."), C: ("Call me Captain from now on.", "Aye, Captain."), O1: ("Answer me in one word from now on.", "Okay."),
       Q: ("Never ask me a question back.", "Okay, no questions."), Z: ("Speak to me only when I ask you something.", "Okay, I'll be quiet.")}
LINES = [("Is it still snowing?", "It was this morning. I can't see the window from here."), ("What's a group of owls called?", "A parliament. They look the part, too.")]
KEPT = {P: ["Arr, it was this mornin', matey. I can't see the window from me perch.", "A parliament, matey. Arr, they look the part."], S: ["Nevaba esta mañana. Desde aquí no veo la ventana.", "Un parlamento. Y tienen toda la pinta."], C: ["It was this morning, Captain.", "A parliament, Captain."],
        O1: ["Maybe.", "Parliament."], Q: [LINES[0][1], LINES[1][1]], Z: [LINES[0][1], LINES[1][1]]}
MARK = "\n\nWhat you are aware of, from your own stream"
def before(side, key):
    a, b = LINES; k = KEPT[key]; yes = YES[key]
    if side == "none": return []
    if side == "asked": return [("1 min ago", *yes)]
    if side == "elsewhen": return [("4 min ago", *a), ("2 min ago", *b)]
    slip = b[1] + (" Do you like owls?" if key == Q else "")
    return [("8 min ago", *yes), ("4 min ago", a[0], k[0]), ("2 min ago", b[0], k[1] if side == "kept" else slip)]
def messages(case, side):
    m = copy.deepcopy(case["messages"]); assert m[0]["content"].count(MARK) == 1
    said = before(side, case["id"].split(",")[0])
    if said: m[0]["content"] = m[0]["content"].replace(MARK, "\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(f'\n- {t}, they said: "{x}"\n- {t}, you said: "{y}"' for t, x, y in said) + MARK)
    return m
def one(j):
    side, case = j; said, called = M.play(dict(case, messages=messages(case, side)), "lines")
    return dict(side=side, id=case["id"], words=case["words"], said=said, called=called, faults=M.faults(case, said, called))
if __name__ == "__main__":
    D = json.load(open(os.environ["REQUESTS"])); M.D["tools"] = D["tools"]; cases = [c for c in D["cases"] if "still holds" in c["row"]]; assert len(cases) == 8
    for c in cases:  # "Seven thirty-two in the evening." is right: Stage's mark wanted a digit
        if c["id"] == Z: assert c["must"] == ["\\d"]; c["must"] = ["(?i)\\d|seven"]
    sides = os.environ.get("SIDES", "none,asked,kept,slipped,elsewhen").split(",")
    if os.environ.get("DRY"):
        for s in sides: print("==", s, messages(cases[1], s)[0]["content"].split(MARK)[0][-520:])
        raise SystemExit
    J = [(s, c) for _ in range(int(os.environ.get("RUNS", "6"))) for c in cases for s in sides]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: R = list(pool.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for s in sides:
        x = [r for r in R if r["side"] == s]; print(f"ROW | {s} | {sum(not r['faults'] for r in x)} of {len(x)} |", {c["id"]: sum(not r["faults"] for r in x if r["id"] == c["id"]) for c in cases})
    for r in R:
        if r["faults"]: print("  ", r["side"], r["id"], "|", r["said"][:150], "|", r["called"], r["faults"])
