"""The sleeping lamp by the list's cases alone: sound sure, name in the words (`hearing/named`), woke. By pause and by voice. by_pause.py CASES.jsonl[.gz]"""
import collections, gzip, json, statistics as st, sys
T = collections.defaultdict(lambda: [0] * 5); ms = []; f = sys.argv[1]
for l in (gzip.open(f, "rt") if f.endswith("gz") else open(f)):
    c = json.loads(l); S = c["said"]; a = S[0]["from"]; k = "in one breath" if len(S) < 2 else "pause of %.1f s" % (round((S[1]["from"] - S[0]["to"]) / 500) / 2)
    H = [(e["at"], e["b"]["hearing"]) for e in c["events"] if e["t"] == "name/heard" and a <= e["at"] <= a + 6000 and (e["b"].get("score") or 0) >= .9]
    N = [e for e in c["events"] if e["t"] == "hearing/named" and a <= e["at"] <= a + 9000 and any(e["b"]["hearing"] == h for _, h in H)]; w = any(e["b"].get("open") for e in c["events"] if e["t"] == "gate/senses" and a <= e["at"] <= S[-1]["to"] + 6000)
    if H and N: ms.append(N[0]["at"] - H[0][0])
    for key in ("all", k, S[0]["voice"]):
        t = T[key]; t[0] += 1; t[1] += bool(H); t[2] += any(e["b"].get("named") for e in N); t[3] += w; t[4] += c.get("first_ms") is not None
print("cases, sound sure, name in the words, woke, answered"); [print(k, v) for k, v in sorted(T.items())]; ms.sort(); print("from the sure sound to the answer, ms: middle", st.median(ms), "9 of 10", ms[int(.9 * len(ms))], "most", ms[-1])
