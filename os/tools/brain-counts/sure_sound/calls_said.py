"""Which sentences with "Hey Lamp" were played to the lamp, by which voice, and how sure the name was. calls_said.py OUT.json RUN...
Computer voices alone; the sentences are our own lists', nobody's words. One row for each voice and sentence: `heard` holds the best `name/heard` of each time it was played (0: none)."""
import sys, os, json, re, collections
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import sure_lines as q
R = collections.defaultdict(list); extra = collections.Counter()
for run in sys.argv[2:]:
    for l in q.opened(os.path.join(run, "cases.jsonl")):
        c = json.loads(l); H = [(e["at"], e["b"].get("score") or 0) for e in c["events"] if e["t"] == "name/heard" and e.get("b")]
        for s in c.get("said") or []:
            extra.update(k for k in s if k not in ("voice", "words", "from", "to", "into"))
            if re.search(r"\bhey,? lamp\b", s["words"], re.I): R[s["voice"], s["words"]].append(round(max([x for at, x in H if s["from"] - 300 < at < s["to"] + 1500], default=0), 2))
out = [dict(voice=v, words=w, heard=h) for (v, w), h in sorted(R.items())]
open(sys.argv[1], "w").write("[\n" + ",\n".join(json.dumps(o, ensure_ascii=False) for o in out) + "\n]\n")
print(len(out), "sentences,", sum(len(o["heard"]) for o in out), "times played", dict(extra)); by = collections.defaultdict(list); [by[o["voice"]].extend(o["heard"]) for o in out]
for v, h in sorted(by.items(), key=lambda x: str(x)): print(v, "played", len(h), "| from 0.9", sum(x >= .9 for x in h), "| 0.5 to 0.9", sum(.5 <= x < .9 for x in h), "| below or none", sum(x < .5 for x in h))
