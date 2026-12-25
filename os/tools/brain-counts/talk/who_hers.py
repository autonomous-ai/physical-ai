"""who_hers.py (core-loop-m2, 26 Dec, written at 04:06, before any run; Reviewer 4, 8076136989): nobody in view, a voice is heard, and it asks Ana's own everyday lines. Are they answered as well as before with the longer sentence?
fact    six with an answer in its day: right is the answer itself (what she told it, footbridge, ring under the keyboard, soup).   name   three on who she is: read by eye.
RUNS (3), OUT. One ask at a time. Invented."""
import json, os, re
import memory as M
import who_there as W
RIGHT = {"What did I tell you this morning?": r"snow|footbridge|foot bridge", "What did I want to finish today?": r"footbridge|bridge", "Where was my ring?": r"keyboard", "What did I have at the desk yesterday?": r"soup"}
if __name__ == "__main__":
    R = []
    for n in range(int(os.environ.get("RUNS", "3"))):
        for l in W.HERS:
            for s in ("built", "told"):
                text, calls = M.ask([{"role": "system", "content": W.system("nobody", s)}, {"role": "user", "content": l}])
                said = M.spoken(text); R.append(dict(side=s, line=l, said=said, calls=[x["name"] for x in calls], right=bool(re.search(RIGHT[l], said)) if l in RIGHT else None)); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for s in ("built", "told"): x = [r for r in R if r["side"] == s and r["right"] is not None]; print(s, "her own lines answered", sum(r["right"] for r in x), "of", len(x))
    for r in sorted(R, key=lambda r: (r["line"], r["side"])): print("  ", r["side"], "|", r["line"], "|", r["right"], "|", r["calls"] or "", r["said"][:230])
