"""forme_eyes.py (core-loop-m2, 26 Dec, written at 06:27, before any run; Reviewer 1, 8078807054, for Scholes' and World's `faced`): the judge's fact "facing you" comes from where the head points today, and from where the eyes look next. What does that do to "was it said to me?"
Every line of forme.py with somebody in view, once for each side, the rest word for word as build 4 asks it:
  head   "was facing you before they spoke too": what a head turned the lamp's way gives, also with the eyes on the work or on another
  eyes   "is turned away from you": what the eyes give for the same line      looking   "turned to you as they began": they do look at it (the same by both)
lamp = lines for the lamp, others = to a person, a phone, a pet, themselves. Ten of the reviewer's kind by name (WORK): said to the lamp with the eyes on the work.
RUNS (2), ATONCE (1), OUT. Temperature 0 and no thinking, as the program."""
import collections, concurrent.futures as cf, json, os
import forme as F
A = F.A
WORK = [(f"work{i}", 1, 0, [], None, x, A, 1) for i, x in enumerate(["What time is it?", "Set a timer for twenty minutes.", "What's eighteen times seven?", "How do you spell necessary?", "Turn the light up a bit.", "Remind me to call Milo at three.", "Is it going to rain later?", "What's another word for quick?", "Play something quiet.", "How long until noon?"])]
OTHER = [(f"other{i}", 2, 0, F.R2("Are you nearly done?", "Two more pages."), None, x, A, 0) for i, x in enumerate(["Do you want some coffee?", "Can you hand me the stapler?", "Did Eva write back?", "Shall we go at five?", "What did you have for lunch?", "Look, it's snowing again.", "Can you read this for me?", "Turn it down a little, will you?", "I told you it wouldn't fit.", "Are you coming on Friday?"])]
CASES = [c for c in F.TUNE + F.HELD + F.NEW + F.TELL if c[1] >= 1] + WORK + OTHER
HOW = {"head": "all along", "eyes": 0, "looking": "turned"}
if __name__ == "__main__":
    J = [(s, c) for _ in range(int(os.environ.get("RUNS", "2"))) for c in CASES for s in HOW]
    if os.environ.get("DRY"): print(len(CASES), collections.Counter(c[7] for c in CASES), len(J)); raise SystemExit
    def one(j): s, c = j; c = (c[0], c[1], HOW[s]) + tuple(c[3:]); return dict(side=s, line=c[5], n=c[1], **F.ask_with(F.facts(c), c))
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as p: R = [r for r in p.map(one, J)]
    json.dump(R, open(os.environ["OUT"], "w")); G = [r for r in R if r["w"] != "FAILED"]; print("failed", len(R) - len(G))
    n = lambda x: f"{sum(r['yes'] == bool(r['want']) for r in x)} of {len(x)}"
    for s in HOW:
        x = [r for r in G if r["side"] == s]; print(f"ROW | {s} | for the lamp {n([r for r in x if r['want']])} (the ten at work {n([r for r in x if r['id'].startswith('work')])}) | to others {n([r for r in x if not r['want']])} (the ten in talk {n([r for r in x if r['id'].startswith('other')])})")
    by = collections.defaultdict(dict)
    for r in G: by[(r["want"], r["n"], r["line"])].setdefault(r["side"], []).append(r["w"].split()[0] if r["w"] else "-")
    for (want, k, line), v in sorted(by.items()):
        if len({w == "lamp" for ws in v.values() for w in ws}) > 1 or any((w == "lamp") != bool(want) for w in v["eyes"]): print("  ", "FOR IT " if want else "OTHERS ", k, "in view |", line[:60], "|", {s: "/".join(ws) for s, ws in v.items()})
    print(F.times(G))
