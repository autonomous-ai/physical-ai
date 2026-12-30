#!/usr/bin/env python3
"""The talk isn't told whether it was called by its name or only judged to be meant. By hear-m2's marks of 29 December, 33 of 67 lines taken with no name asked nothing of it, and it ends 52 of its 80 needless answers with a question. Told that it only took the line to be its own, does it look up more often, and does anybody lose an answer? (#13196, row 6; PM, 8224687043, 3)

    only_took_it_so.py ASKS.json --test          no model
    only_took_it_so.py ASKS.json OUT.jsonl       the relay's names as in word_or_look.py; one call at a time; begun again it goes on

ASKS is what real_asks.py makes; here only its lines with words that were taken by the judge and not by the name (`why`), and in which its name doesn't stand. Each is asked twice with the look's sentence alone (Builder 4's second, as it's on the lamp) and twice with one sentence more before it. ASKS and OUT hold people's words and stay on this Mac; printed are numbers.
**Bars, set on 30 December before any call.** Nothing asked: a look in at least 15 of 100 answers more than with the sentence alone. Said to it: at most 2 of all answers end in a look, no line in both rounds, and no line that had its function both times without has it neither time with. Fewer than 20 and 25 lines, or fewer than nine in ten answered: no verdict.
On our Qwen: a sign, no score."""
import collections, json, os, re, sys, time
from word_or_look import Lane, SECOND, found, with_it
GUESS = "Nobody said your name in that line. You only took it to be for you, and as often as not such a line was said to somebody else. "
SAYS, NOTHING, TURNS = {"alone": f"({SECOND})", "told": f"({GUESS}{SECOND})"}, "SO", (0, 1)

NAMED = re.compile(r"\blamps?\b", re.I)   # its name stands in the words, though the ear made no call of it: "nobody said your name" would be untrue there, and it isn't told (hear-m2)
TO_IT = {("29 16:40:41", "nothing")}   # marked as asking nothing at first; read again by hear-m2 and Reviewer 4 (8223418656) it was an answer to the lamp

def chosen(X): return [i for i, x in enumerate(X) if x["words"].strip() and x.get("why") == "for_me" and not NAMED.search(x["words"])]

def nothing(x): return x["kind"] in NOTHING and (x.get("t"), "nothing") not in TO_IT

def verdict(X, R):
    I = [i for i in chosen(X) if all((i, w, t) in R for w in SAYS for t in TURNS)]; no, to = ([i for i in I if nothing(X[i]) == n] for n in (True, False))
    looks = lambda J, w: sum(found(*R[i, w, t])[0] == "quiet" for i in J for t in TURNS)  # noqa: E731
    P = ["| | lines | answers | only a look, the sentence alone | told that it took it so |", "|---|---:|---:|---:|---:|"] + [f"| {n} | {len(J)} | {2 * len(J)} | {looks(J, 'alone')} | {looks(J, 'told')} |" for n, J in (("nothing asked", no), ("said to it", to))]
    lost = [i for i in to for t in TURNS if found(*R[i, "told", t])[0] == "quiet"]; twice = [i for i, n in collections.Counter(lost).items() if n == 2]
    deeds = [i for i in to if all(R[i, "alone", t][1] for t in TURNS) and not any(R[i, "told", t][1] for t in TURNS)]
    P.append(f"said to it and only a look, lines {lost or 'none'} · its function gone, lines {deeds or 'none'}")
    # Somebody's answer lost is a miss, however few came back.
    if len(lost) > 2 or twice or deeds: return P + ["**MISSED**: somebody loses theirs"]
    if len(no) < 20 or len(to) < 25 or len(I) < .9 * len(chosen(X)): return P + ["**NO VERDICT**: too few lines"]
    more = (looks(no, "told") - looks(no, "alone")) * 100 >= 15 * 2 * len(no)
    return P + ["**HELD** on our Qwen" if more else "**MISSED**: too few more looks"]

def test(X):
    made = [{"words": "Hm.", "why": "for_me", "kind": k} for k in "S" * 30 + "Q" * 30]
    def ends(more=9, lost=(), gone=()):
        R = {(i, w, t): ("Hm?", ["light"] if made[i]["kind"] == "Q" else []) for i in range(60) for w in SAYS for t in TURNS}
        R.update({(i, "told", 0): ("[quiet]", []) for i in range(more)}); R.update({(i, "told", t): ("[quiet]", []) for i, t in lost}); R.update({(i, "told", t): ("Hm?", []) for i in gone for t in TURNS})
        return verdict(made, R)[-1].split("**")[1]
    assert ends() == ends(lost=((30, 0), (31, 1))) == "HELD" and ends(more=8) == ends(lost=((30, 0), (30, 1))) == ends(lost=((30, 0), (31, 0), (32, 0))) == ends(gone=(40,)) == "MISSED"
    assert verdict(made[:40], {})[-1].startswith("**NO VERDICT") and with_it([{"content": "Yeah."}], SAYS["told"])[-1]["content"].startswith("Yeah.\n\n(Nobody said your name")
    assert chosen([{"words": w, "why": "for_me", "kind": "C"} for w in ("It's okay, Lamp.", "Hm.", "The lamps, too.", "Clamp it.", "")]) == [1, 3] and not nothing({"kind": "O", "t": "29 16:40:41"}) and nothing({"kind": "O", "t": "29 16:40:42"})
    I = chosen(X); print("ok;", len(I), "lines,", len(SAYS) * len(TURNS) * len(I), "calls;", dict(collections.Counter("nothing asked" if nothing(X[i]) else "said to it" for i in I)))

def main():
    X = json.load(open(sys.argv[1]))
    if "--test" in sys.argv: return test(X)
    out = sys.argv[2]; R, lane = {}, Lane()
    if os.path.exists(out): R = {(r["n"], r["way"], r["turn"]): (r["text"], r["calls"]) for r in map(json.loads, open(out))}
    os.close(os.open(out, os.O_CREAT | os.O_WRONLY, 0o600))
    for t in TURNS:
        for i in chosen(X):
            for way in (list(SAYS) if t == 0 else list(SAYS)[::-1]):
                if (i, way, t) in R: continue
                got = lane.ask(with_it(X[i]["messages"], SAYS[way]), X[i]["tools"])
                if got is None: continue
                R[i, way, t] = got
                with open(out, "a") as f: f.write(json.dumps({"n": i, "way": way, "turn": t, "text": got[0], "calls": got[1]}, ensure_ascii=False) + "\n")
        print("round", t + 1, time.strftime("%H:%M:%S"), flush=True)
    print("\n".join(verdict(X, R)), dict(lane.used))
if __name__ == "__main__": main()
