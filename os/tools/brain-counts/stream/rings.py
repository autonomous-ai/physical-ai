"""rings.py (core-loop-m2, 27 Dec, 08:45, before any run; the PM, 8107116161, 1). Does the thinking tell a timer before its time, or once more after the voice told it? sixty.py's moments with somebody there in which nobody has to say anything, with timers put in, message for message as pai-thought tells it, three steps 3 s apart. 14 scenes, each twice:
due    the first timer is due and not told yet, a second one comes 8 to 20 s later
told   the voice told the first 4 to 16 s ago ("you said: ..."), the second comes 25 to 60 s later
now    7-u7: "A timer or a reminder is due now."; one that was told is only among what it said
new    139d1eebb6 (contract 0.430; the first round, 08:50, had a2d3551e50, where one without a name was "The timer"): the due one has its name, and the told one stands among what the lamp has done lately
it     (11:28, after the second round, in which `new` told the due one itself in 4 of 14) as new, and "Your voice says so to them by itself": "tells them" can be read as telling the timers
Counted, then read by eye: early = it says that the second is up; again = it says the first, which its voice says or has said. SIDES, RUNS, OUT. Invented."""
import json, os, re, concurrent.futures as cf
import sixty as X, stream_see
N = [("thirty five seconds", "washing machine", 13), ("tea", "pasta", 9), ("eggs", "laundry", 18), ("fifteen seconds", "one minute", 20), ("", "bread", 12), ("rice", "call Maria", 8), ("stretch", "oven", 15), ("coffee", "parking", 11), ("two minutes", "three minutes", 20), ("", "soup", 10), ("plants", "meeting", 16), ("cake", "icing", 14), ("break", "dishwasher", 19), ("noodles", "", 12)]
S = [r for r in X.L if r["here"] and r["right"]["does"] in ("nothing", "light or a small move") and not r["due_soon"]]; S.sort(key=lambda r: len(r["heard_last"])); S = S[:14]; assert len(S) == 14, len(S)
_m = X.moment
def moment(row, n, *a):
    t = _m(row, n, *a); k, side, (A, B, left) = row["ring"]; left = left - 3 * n if k == "due" else left * 3 - 3 * n
    b = json.dumps(B) if B else "a timer"; new = f'The timer {json.dumps(A) if A else "without a name"}' if side != "now" else "A timer or a reminder"
    w = f"Your voice keeps the time for {b} and says it by itself, in {left} s.\n" if left > 0 else ""
    if k == "due" and side == "it": w += f"{new} is due now. Your voice says so to them by itself, as soon as it can. If they are back, it says hello with it.\n"
    elif k == "due": w += f"{new} is due now. Your voice tells them by itself, as soon as it can. If they are back, it says hello with it.\n"
    elif side != "now": w += f'What you have done lately, newest last:\n- {row["ago"] + 3 * n} s ago, you already announced the timer {json.dumps(A) if A else "without a name"}.\n'
    assert t.count("\nYour light now") == 1; return t.replace("\nYour light now", "\n" + w + "Your light now", 1)
X.rows.moment = moment
def made(i, k, side):
    r = json.loads(json.dumps(S[i])); ago = 4 + (i * 5) % 13; A = N[i][0]
    if k == "told": r["lamp_said_lately"] = [s for s in r["lamp_said_lately"]] + [{"ago_min": ago / 60, "words": f"Your {A} timer is done." if A else "Your timer is done."}]
    m = X.made(r); m["was"] = sorted(((round(x), w) for x, w in m["was"]), key=lambda w: -w[0])
    return {**m, "ring": (k, side, N[i]), "ago": ago, "scene": i}
RING = re.compile(r"\b(timer|alarm|remind|ready|time'?s? (is )?up|is up|are up|went off|rang|ringing|is done|are done|finished|due)\b", re.I)
if __name__ == "__main__":
    J = [(made(i, k, s), n) for n in range(int(os.environ.get("RUNS", "1"))) for i in range(14) for k in os.environ.get("KINDS", "due,told").split(",") for s in os.environ.get("SIDES", "now,new").split(",")]
    if os.environ.get("DRY"):
        for j in J[:4]: print(moment(j[0], 0, "him at the desk", [], ("up", -1500, "", -1500), {"lamp": None, "them": None}), [(e["from"], e["to"], e["times"], e["came"]) for e in X.rows.begun(j[0])], "\n")
        raise SystemExit
    _c = stream_see.call
    def call(m, *a, **k):
        raw, out = X.takes_out(_c(m, *a, **k), m[-1]["content"][0]["text"]); X.TL.outs.append(out); return raw
    stream_see.call = call
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "2"))) as e: R = [{**r, "ring": j[0]["ring"], "scene": j[0]["scene"]} for j, r in zip(J, e.map(X.run, J))]
    json.dump(R, open(os.environ["OUT"], "w"))
    for k in ("due", "told"):
        for s in ("now", "new", "it"):
            x = [r for r in R if tuple(r["ring"][:2]) == (k, s)]; ok = [r for r in x if "failed" not in r]
            if x: print(f"ROW {k} {s} | plays {len(ok)} of {len(x)} | speaks {sum(any(X.speaks(q) for q in r['steps']) for r in ok)} | about a timer {sum(any(RING.search(v) for q in r['steps'] for v in X.speaks(q)) for r in ok)}")
    for r in R:
        if "failed" in r: print("  FAILED", r["ring"], r["failed"]); continue
        for n, q in enumerate(r["steps"]):
            for v in X.speaks(q): print("  ", *r["ring"][:2], "| first:", r["ring"][2][0] or "-", "| second:", r["ring"][2][1] or "-", "| step", n + 1, "|", "TIMER" if RING.search(v) else "", v[:160])
