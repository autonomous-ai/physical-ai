"""twice.py (core-loop-m2, 26 Dec, 21:58, before any run). The second look in whole talks (Quiet 2's loop.py): a talk with the lamp stops where it lets a line go, as the person waits for it, so it is asked again with "Nobody has answered it, for 3 s." and goes on if it takes it. Between two people somebody answers; only the pair's last line stands alone, and SLOW=1 lets the second one take 4 to 6 s each time, so every line is asked again. W wording, R=q|d. TO=1 (22:48): each earlier line says whom it went to."""
import collections, concurrent.futures as cf, os, re
seen = []
os.environ["RUNS"] = "0"
import alone; from alone import ask, again as once_more, loop
ALONE = os.environ.get("ALONE", "")  # told where one voice alone was heard
SLOW = os.environ.get("SLOW")
def play(job):
    kind, ours, start, lines = job; n = [0]; out = []
    def judge(text):
        n[0] += 1
        if os.environ.get("TO"):  # whom each earlier line went to, by the judge's own word on it
            L = text.split("\n"); P = [i for i, l in enumerate(L) if re.match(r"- \d+ s ago, (?!you said)", l)]
            for k, i in enumerate(P):
                at = k - (len(P) - len(out)); to = out[at][1] if at >= 0 else ("lamp" if i + 1 < len(L) and ", you said" in L[i + 1] else None)
                if to: L[i] = L[i].replace(" said: ", " said to you: " if to == "lamp" else " said to somebody else: ", 1)
            text = "\n".join(L); seen.append(text)
        if os.environ.get("FIRST") and len({l[0] for l in lines}) == 1: h, e = text.rsplit("\n", 1); text = f"{h}\n{os.environ['FIRST']}\n{e}"
        first = ask(text); again = first
        if first != "lamp" and (ours or SLOW or n[0] == len(lines)):
            head, ears = text.rsplit("\n", 1); again = once_more(f"{head}\nNobody has answered it, for 3 s.{ALONE if len({l[0] for l in lines}) == 1 else ''}\n{ears}")
        out.append((first, again)); return again
    loop.play("today", start, lines, judge)
    return [(kind, ours, l[1], f, a) for l, (f, a) in zip(lines, out)]
with cf.ThreadPoolExecutor(2) as x: rows = [r for g in x.map(play, list(loop.plays())) for r in g]
for ours in (True, False):
    g = [r for r in rows if r[1] == ours]; bad = lambda i: sum((r[i] == "lamp") != ours for r in g)
    print("talks with it, lost" if ours else "between two, taken", "| at first", bad(3), "| after the second look", bad(4), "of", len(g))
print(collections.Counter((r[2], r[3], r[4]) for r in rows if (r[4] == "lamp") != r[1]).most_common(30))

if os.environ.get("SHOW"): print(max(seen, key=len))
