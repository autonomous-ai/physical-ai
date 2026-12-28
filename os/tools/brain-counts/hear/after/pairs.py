"""A called line read as it was said, or whole: the same thirty played with and without. pairs.py RUN ... [-v]   (cases.jsonl of the lists' runner)
Per case: the words that counted for the line (the last `hearing/line` with words that isn't `coming`), were they right; when they were there after the last sound of the line;
when the lamp's first sound came. How long the played line's own words took to be told is by this Mac's clock, the same for both kinds."""
import json, re, statistics as st, sys
NUM = {"zero": "0", "one": "1", "two": "2", "three": "3", "four": "4", "five": "5", "six": "6", "seven": "7", "eight": "8", "nine": "9", "ten": "10", "eleven": "11", "twelve": "12", "fifteen": "15", "seventeen": "17", "twenty": "20", "thirty": "30", "forty": "40", "fifty": "50"}
def W(t):
    t = re.sub(r"\[\[.*?\]\]", " ", t.lower()).replace("'", "").replace("’", "").replace("%", " percent").replace("colour", "color"); w = [NUM.get(x, x) for x in re.findall(r"[a-z0-9]+", t)]
    return [x for x in w if x not in ("hey", "lamp", "a", "the")], "lamp" in w
def read(run):
    out = {}
    for l in open(run + "/cases.jsonl"):
        c = json.loads(l); s = c["said"][-1]; to = s["to"]; L = {}
        for e in c["events"]:
            b = e["b"]
            if e["t"] == "hearing/line" and s["from"] - 500 < e["at"] < to + 9000 and b.get("words") and b.get("again") != "coming" and not b.get("since_name"): L.setdefault(b["line"], []).append((e["at"] - to, b["words"], b.get("final")))
        parts = []; ms = None                                    # a request heard as two lines is one request; its words are there when the last of them is
        for v in L.values():
            end = v[-1][1]; at = next(m for m, w, _ in v if W(w) == W(end)); parts.append(end); ms = max(at, ms if ms is not None else at)
        best = (ms, " / ".join(parts), None, len(parts)) if parts else None
        t, _ = W(s["words"]); g, name = W(best[1]) if best else ([], False)
        out[c["id"]] = dict(row=c["row"], right=t == g, name=name, ms=best[0] if best else None, first=c["first_ms"], got=best[1] if best else None, said=s["words"], again=best[3] if best else None)
    return out
if __name__ == "__main__":
    R = {r.rstrip("/").split("/")[-1]: read(r) for r in sys.argv[1:] if r != "-v"}; mid = lambda x: round(st.median(x)) if x else None
    for r, C in R.items():
        for row in sorted({c["row"] for c in C.values()}):
            X = [c for c in C.values() if c["row"] == row]; print(r, "|", row, len(X), "| right", sum(c["right"] for c in X), "| name written", sum(c["name"] for c in X), "| words after ms: middle", mid([c["ms"] for c in X if c["ms"] is not None]), "| first sound: middle", mid([c["first"] for c in X if c["first"] is not None]), "none", sum(c["first"] is None for c in X), "| again", {a: sum(c["again"] == a for c in X) for a in {c["again"] for c in X}})
    if "-v" in sys.argv:
        for k in sorted(set().union(*R.values())):
            if not all(C.get(k, {}).get("right") for C in R.values()): print("##", k, next(C[k]["said"] for C in R.values() if k in C)); [print("    ", r[-9:], C[k]["got"], C[k]["ms"], C[k]["first"]) for r, C in R.items() if k in C]
