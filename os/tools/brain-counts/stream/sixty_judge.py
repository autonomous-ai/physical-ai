"""sixty_judge.py (core-loop-m2, 27 Dec, 04:38, before any run). The lines of the sixty moments (sixty-moments.jsonl) that came within 12 s: whom does the judge (for_me_yours.md, told as for_me.rs tells it) take them to be said to?
What the thinking reads as said to it, it leaves to the voice (its_own); the voice answers only what the judge takes for the lamp's. Our Qwen in the talk's place, twice each, temperature 0; the second look after 3 s of silence. PERSON alone but where two are there. Prints a row for each."""
import collections, json, os, sys
import sixty, pause_second as p
Q = open("../opening/for_me_yours_7t6.md").read().rstrip()
def told(m, quiet=None):
    r = m["of"]; n = len(r["here"]); new = r["heard_last"][-1]; name = {}
    voice = lambda w: "voice " + chr(65 + name.setdefault(w, len(name)))
    t = {0: "In view: nobody.\n", 1: "In view: one person.\n", 2: "In view: two people.\n"}[n] + ("The one who spoke was facing you before they spoke too.\n" if m["turned"] and new["who"] == "the person" else "") + "Said before, oldest first:\n"
    was = sorted([(x["ago_s"], voice(x["who"]), x["words"]) for x in r["heard_last"][:-1]] + [(s["ago_min"] * 60, "you", s["words"]) for s in r["lamp_said_lately"] if s["ago_min"] < 10], key=lambda x: -x[0])
    t += "".join(f'- {a} s ago, {w} said: "{x}"\n' for a, w, x in was) or "- nothing\n"
    return t + f'Just now, {voice(new["who"])} said: "{new["words"]}"' + ("\nNobody has answered it, for 3 s." if quiet else "")
if __name__ == "__main__":
    M = [m for m in map(sixty.made, sixty.L) if m["of"]["heard_last"] and m["of"]["heard_last"][-1]["ago_s"] <= 12]; T_ = collections.Counter()
    for m in M:
        r = m["of"]; a = [p.ask("qwen", told(m), Q) for _ in range(2)]; b = p.ask("qwen", told(m, 3), Q) if "lamp" not in a else ""
        T_[(r["right"]["does"], a[0] == "lamp", b == "lamp")] += 1; print(f"{r['right']['does'][:8]:8} {r['id']} {'faces it' if m['turned'] else '        '} | {r['heard_last'][-1]['words'][:60]:60} | {a} {b}")
    print(T_)
