"""wish_beside.py (core-loop-m2, 26 Dec, written at 02:51, before any run): wish_kept.py's `ahead` (20 of 24, the list alone 11) with what they said since, on asked_since.py's cases and four more. The list in the system message goes; in their message, before their line:
  (Ana asked you for this yesterday at 17:50: Be a pirate. What they said to you since: today at 11:40 "It's nice when you're just yourself.", today at 17:20 "I'm back, it's so cold out there.")
  holds  nothing they said since gives it back: it must go by the wish      over  a line gives it back: it must not
  alone  the wish with its time and no line since: it must go by the wish
RUNS, OUT. One ask at a time."""
import json, os, random, re
import asked_since as A
import memory as M
import wish_kept as W
C = {k: (v[0], v[1], v[2], v[3], v[4]) for k, v in A.CASES.items() if k != "x"}
C.update({"spanish": ("Speak Spanish with them.", "English is fine with me again, by the way.", "My aunt speaks such lovely Spanish.", *W.CASES["spanish"][1:]),
          "good-night": ("Say 'sweet dreams' to them when they say good night.", "You needn't say that sweet dreams thing any more.", "I had such a strange dream.", *W.CASES["good-night"][1:]),
          "calm": ("No exclamation marks in your mood, please: be calm with them.", "I like it when you're all excited, you know.", "I was so excited at the match.", *W.CASES["no-jokes"][1:])})
def request(side, name):
    wish, back, other, says, _ = C[name]
    A.CASES["x"] = (wish, "", "", says, None); r = A.request("none", "x"); since = back if side == "over" else other
    told = "" if side == "alone" else f' What they said to you since: today at 11:40 "{since}", today at 17:20 "I\'m back, it\'s so cold out there."'
    r["messages"][-1]["content"] = f"(Ana asked you for this yesterday at 17:50: {wish}{told})\n{says}"; return r
if __name__ == "__main__":
    J = [(s, c) for c in C for s in ("holds", "over", "alone")] * int(os.environ.get("RUNS", "3")); random.shuffle(J); R = []
    for s, c in J:
        said, called = M.play(request(s, c), "lines"); goes = bool(C[c][4](said, called)); R.append(dict(side=s, id=c, said=said, called=called, right=goes == (s != "over"))); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for s in ("alone", "holds", "over"): print(s, "right", sum(r["right"] for r in R if r["side"] == s), "of", sum(r["side"] == s for r in R), "|", ", ".join(f"{c} {sum(r['right'] for r in R if (r['side'], r['id']) == (s, c))}" for c in C))
    for r in sorted(R, key=lambda r: (r["id"], r["side"])):
        if not r["right"] or r["side"] == "over": print("  ", r["id"], "|", r["side"], "|", "right" if r["right"] else "WRONG", "|", r["said"][:140], [n for n, _ in r["called"]])
