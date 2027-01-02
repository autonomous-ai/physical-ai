#!/usr/bin/env python3
"""EgoLife's habit questions answered by counting alone, with no model: which of the four answers stands most often beside what is asked about?

    habit_words.py open|closed     the questions with an odd number (looked at while this was written) or an even one (run once, on 2 January 2027)

Run in a folder with `data/` (egolife.py fetch data) and `magic/`, which holds two files of huggingface.co/datasets/jiazhengli7/magic-video-artifacts
(CC BY 4.0), egolife/A1_JAKE: captions/A1_JAKE_30sec.json and episodic_memory/episodic_triple_results_openai_gpt-oss-120b.json."""
import json, math, re, sys, collections
Q = [q for q in json.load(open("data/EgoLifeQA/EgoLifeQA_A1_JAKE.json")) if q["type"] == "HabitInsight"]
Q = [q for q in Q if int(q["ID"]) % 2 == (sys.argv[1] == "open")]
STOP = set("a an the of to in on at for and or is are was were be do does did what who which when where why how i me my we us our it its that this with by from as usually always often most least rarely every time after before during like likes love loves especially not doesn don t today morning up one they them their he she his her will have has someone something no".split())
def stem(w):
    w = w.lower()
    for e in ("ing", "ies", "ed", "es", "s"):
        if w.endswith(e) and len(w) - len(e) >= 3: return w[:-len(e)] + ("y" if e == "ies" else "")
    return w
def stems(t, keep_me=False):
    w = re.findall(r"[a-z]+", t.lower()); out = {stem(x) for x in w if x not in STOP}
    if re.search(r"\b(I|me|my|Me)\b", t): out.add("_me")
    return out
secs = lambda s: int(s[:2]) * 3600 + int(s[2:4]) * 60 + int(s[4:6])
notes = [(int(c["date"][3:]), secs(c["start_time"]), c["text"]) for c in json.load(open("magic/A1_JAKE_30sec.json"))]
tri = []
for k, v in json.load(open("magic/episodic_triple_results_openai_gpt-oss-120b.json"))["episodic_triples"].items():
    k = k.zfill(9); tri += [(int(k[0]), secs(k[1:7]), [str(x) for x in t]) for t in v if len(t) == 3]
NEG = re.compile(r"\b(not|n't|least|rarely|never)\b|n't")
def vote(rows, q):
    """Each moment counts as much as it holds of the question times as much as it holds of the answer, rare words more."""
    df = collections.Counter(s for _, _, r in rows for s in r); n = len(rows); w = lambda s: math.log((n + 1) / (df[s] + 1))
    day, at = int(q["query_time"]["date"][3:]), secs(q["query_time"]["time"])
    opts = [stems(q["choice_" + c]) for c in "abcd"]; shared = set.intersection(*opts); qs = stems(q["question"]); opts = [o - shared for o in opts]
    W = sum(w(s) for s in qs) or 1; score = []
    for o in opts:
        O = sum(w(s) for s in o) or 1; t = 0
        for d, a, r in rows:
            if (d, a) < (day, at):
                x = sum(w(s) for s in o & r) / O
                if x: t += x * (sum(w(s) for s in qs & r) / W) ** 2
        score.append(t)
    return score
def strict(q):
    """The answer's whole name as one end of a "who does what", a thing or person of the question as the other."""
    day, at = int(q["query_time"]["date"][3:]), secs(q["query_time"]["time"]); qs = stems(q["question"]); res = []
    for c in "abcd":
        o = q["choice_" + c].lower().strip(" ."); o = {"me": "i"}.get(o, o)
        res.append(sum(1 for d, a, (s, p, b) in tri if (d, a) < (day, at) and ((s.lower() == o and qs & stems(p + " " + b)) or (b.lower() == o and qs & stems(s + " " + p)))))
    return res
def pick(score, q):
    if max(score) == 0 or sorted(score)[-1] == sorted(score)[-2] and not NEG.search(q["question"].lower()): return "-"
    f = min if NEG.search(q["question"].lower()) else max
    b = f(score); return "-" if score.count(b) > 1 else "ABCD"[score.index(b)]
ways = {"same name": strict, "stems, who-does-what": lambda q, R=[(d, a, stems(" ".join(t))) for d, a, t in tri]: vote(R, q), "stems, whole note": lambda q, R=[(d, a, stems(t)) for d, a, t in notes]: vote(R, q)}
if __name__ == "__main__":
    right = collections.defaultdict(set); none = collections.Counter()
    for name, f in ways.items():
        for q in Q:
            p = pick(f(q), q); none[name] += p == "-"
            if p == q["answer"]: right[name].add(q["ID"])
    for name in ways: print(f"{name:24} right {len(right[name])} of {len(Q)}, no answer {none[name]}", sorted(map(int, right[name])) if sys.argv[1] == "open" else "")
