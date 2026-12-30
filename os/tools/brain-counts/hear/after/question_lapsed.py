#!/usr/bin/env python3
"""The lamp asked something, others have spoken since, and then a line is taken. Its request still says "Your last words were a question, and now they have spoken ... To anything else you say what you think of it" (`ASKED` in pai-mind's lately.rs), while the judge takes a question for lapsed as soon as anybody has spoken (`waits` in for_me.rs). Does the talk look up more often without a word if that one line isn't told there?

    question_lapsed.py ASKS.json --test          no model
    question_lapsed.py ASKS.json OUT.jsonl       the relay's names as in word_or_look.py; one call at a time; begun again it goes on
    question_lapsed.py ASKS.json OUT.jsonl --half    behind that, into the same OUT: Reviewer 4's third way, only the half that orders words is left out

Only the lines of ASKS (real_asks.py) where that line stood and somebody had said something "not to you" since the lamp asked. Each is asked twice with it and twice without, always with Builder 4's sentence behind the line. ASKS and OUT hold people's words and stay on this Mac; printed are numbers.
Bars, before any call: nothing asked: without a word in at least 15 in 100 more of the answers than with it · said to it: no more answers lost and no fewer functions called than with it. Fewer than 20 and 12 lines: no verdict.
On our Qwen: a sign, no score."""
import collections, json, os, re, sys, time
from word_or_look import Lane, SECOND, found, with_it
TOLD = "Your last words were a question, and now they have spoken."
NOTHING, TURNS = "SO", (0, 1)

def told(x): return sum(l.startswith(TOLD) for l in x["messages"][0]["content"].splitlines())   # a line of its own in the list, behind the question

def others_since(x):
    """how many lines, by the list, somebody said to somebody else since the lamp last asked; None if it doesn't stand there"""
    s = x["messages"][0]["content"]; i = s.find("What was said and what happened lately"); L = s[i:].split("\n\n")[0].splitlines()
    asked = [j for j, l in enumerate(L) if re.match(r"- .*you asked: ", l)]
    return sum("someone said, not to you" in l for l in L[asked[-1] + 1:]) if i >= 0 and asked else None

def without(messages):
    first = messages[0]; return [{**first, "content": "\n".join(l for l in first["content"].split("\n") if not l.startswith(TOLD))}, *messages[1:]]

HALF = re.compile(r" To anything else you say what you think of it: this time you don't keep the talk going by asking\.")
def half(messages):
    """Reviewer 4's third way: what to do with a yes stays, what orders words goes"""
    first = messages[0]; return [{**first, "content": "\n".join(HALF.sub("", l) if l.startswith(TOLD) else l for l in first["content"].split("\n"))}, *messages[1:]]

def chosen(X): return [i for i, x in enumerate(X) if x["words"].strip() and told(x) and (others_since(x) or 0) > 0]

def by_line(X, R, way):
    """what goes for good and not by lot: a function, or an answer, there both times with it and neither time in the other way"""
    I = [i for i in chosen(X) if all((i, w, t) in R for w in ("with", way) for t in TURNS)]; out = []
    for name, J in (("nothing asked", [i for i in I if X[i]["kind"] in NOTHING]), ("said to it", [i for i in I if X[i]["kind"] not in NOTHING])):
        has = {"function": lambda r: bool(r[1]), "answer": lambda r: found(*r)[0] != "quiet"}
        out.append(f"{way}, {name}, {len(J)} lines: looks {sum(found(*R[i, way, t])[0] == 'quiet' for i in J for t in TURNS)} of {2 * len(J)}" + "".join(f" · {k} gone for good {sum(all(h(R[i, 'with', t]) for t in TURNS) and not any(h(R[i, way, t]) for t in TURNS) for i in J)}, come for good {sum(all(h(R[i, way, t]) for t in TURNS) and not any(h(R[i, 'with', t]) for t in TURNS) for i in J)}" for k, h in has.items()))
    return out

def verdict(X, R):
    I = [i for i in chosen(X) if all((i, w, t) in R for w in ("with", "without") for t in TURNS)]; P = ["| | lines | answers | without a word, told as today | not told | with a function, told | not told |", "|---|---:|---:|---:|---:|---:|---:|"]; n = {}
    for name, J in (("nothing asked", [i for i in I if X[i]["kind"] in NOTHING]), ("said to it", [i for i in I if X[i]["kind"] not in NOTHING])):
        c = [sum(f(R[i, w, t]) for i in J for t in TURNS) for f in (lambda r: found(*r)[0] == "quiet", lambda r: bool(r[1])) for w in ("with", "without")]; n[name] = len(J), c; P.append(f"| {name} | {len(J)} | {2 * len(J)} | {c[0]} | {c[1]} | {c[2]} | {c[3]} |")
    (a, no), (b, to) = n["nothing asked"], n["said to it"]
    if a < 20 or b < 12: return P + ["NO VERDICT: too few lines"]
    more, safe = (no[1] - no[0]) * 100 >= 15 * 2 * a, to[1] <= to[0] and to[3] >= to[2]
    return P + [f"15 in 100 more looks: {'held' if more else 'missed'} · none lost of what was said to it: {'held' if safe else 'missed'} -> {'HELD on our Qwen' if more and safe else 'MISSED'}"]

def test(X):
    I = chosen(X); assert all(told(X[i]) == 1 and TOLD not in json.dumps(without(X[i]["messages"])) and len(without(X[i]["messages"])[0]["content"].split("\n")) == len(X[i]["messages"][0]["content"].split("\n")) - 1 for i in I)
    assert all(TOLD in half(X[i]["messages"])[0]["content"] and "To anything else you say what you think of it" not in half(X[i]["messages"])[0]["content"] for i in I)
    R = {(i, w, t): ("[quiet]" if w == "without" and X[i]["kind"] in NOTHING else "Hm.", []) for i in I for w in ("with", "without") for t in TURNS}; good = verdict(X, R)[-1]
    assert good.endswith("HELD on our Qwen") or good.startswith("NO VERDICT"), good
    s = next(i for i in I if X[i]["kind"] not in NOTHING); assert not verdict(X, {**R, (s, "without", 0): ("[quiet]", [])})[-1].endswith("HELD on our Qwen") and not verdict(X, {**R, (s, "with", 0): ("Hm.", ["light"])})[-1].endswith("HELD on our Qwen")
    k = collections.Counter("nothing asked" if X[i]["kind"] in NOTHING else "said to it" for i in I); print("ok;", len(I), "lines,", 4 * len(I), "calls;", dict(k), "· tokens in, about", sum(len(json.dumps(X[i]["messages"])) + len(json.dumps(X[i]["tools"])) for i in I))

def main():
    X = json.load(open(sys.argv[1]))
    if "--test" in sys.argv: return test(X)
    out = sys.argv[2]; R, lane, say = {}, Lane(), f"({SECOND})"
    if os.path.exists(out): R = {(r["n"], r["way"], r["turn"]): (r["text"], r["calls"]) for r in map(json.loads, open(out))}
    os.close(os.open(out, os.O_CREAT | os.O_WRONLY, 0o600))
    for t in TURNS:
        for i in chosen(X):
            m = X[i]["messages"]
            for way in ("half",) if "--half" in sys.argv else (("with", "without") if t == 0 else ("without", "with")):
                if (i, way, t) in R: continue
                got = lane.ask(with_it({"with": lambda m: m, "without": without, "half": half}[way](m), say), X[i]["tools"])
                if got is None: continue
                R[i, way, t] = got; open(out, "a").write(json.dumps({"n": i, "way": way, "turn": t, "text": got[0], "calls": got[1]}, ensure_ascii=False) + "\n")
        print("round", t + 1, time.strftime("%H:%M:%S"), flush=True)
    print("\n".join(verdict(X, R) + by_line(X, R, "without") + (by_line(X, R, "half") if "--half" in sys.argv else [])), dict(lane.used))
if __name__ == "__main__": main()
