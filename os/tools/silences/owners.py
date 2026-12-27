"""Whose is each silence in the middle of something the lamp says? Times, ids and service names only, no words.
python3 owners.py REC.jsonl..."""
import base64, collections, json, sys
MIN = 40_000
def read(name):
    out = collections.defaultdict(list)
    for line in open(name):
        try: m = json.loads(line)
        except ValueError: continue
        h = m.get("header")
        if not h or "payload_b64" not in m: continue
        t = h["topic"]
        if t in ("speaker/played", "voice/saying", "voice/now", "hearing/turn") or t.endswith("/done"):
            try: p = json.loads(base64.b64decode(m["payload_b64"]))
            except ValueError: continue
            out["done" if t.endswith("/done") else t].append((m["recv_us"], t, p))
    return out
def silences(r):
    heard = collections.defaultdict(list)
    for at, _, p in r["speaker/played"]:
        if p["to"] > p["from"]: heard[p.get("of")].append((p["start_us"], p["end_us"], p["from"], at))
    words = {p["of"] for _, _, p in r["voice/saying"]}
    for of, v in heard.items():
        if of not in words: continue
        v.sort()
        yield of, None, None, sum(e - s for s, e, *_ in v)
        for a, b in zip(v, v[1:]):
            if b[0] - a[1] > MIN: yield of, a, b, None
def owner(r, of, a, b, heard_all):
    """From the last sound's message to the next one's, on the recorder's clock."""
    lo, hi = a[3], b[3]
    if any(p.get("of") not in (of, None) and p["to"] > p["from"] and a[1] <= p["start_us"] < b[0] for _, _, p in r["speaker/played"]):
        return "another line in between", ""
    now = [(at, p.get("silent", False)) for at, _, p in r["voice/now"]]
    before = [s for at, s in now if at <= lo][-1:]
    if any(s for at, s in now if lo - 50_000 <= at < hi) or before == [True]:
        turn = [(at, p) for at, _, p in r["hearing/turn"] if lo - 2_000_000 <= at <= hi + 500_000]
        said = {p.get("words") for _, p in turn}
        return "lets somebody talk", "words" if True in said else "no word" if False in said else "not known"
    begins = [at for at, _, p in r["voice/saying"] if p["of"] == of and abs(p["from"] - b[2]) <= 480]
    begins = min(begins) if begins else None
    if begins is not None and begins <= lo:
        return "pai-speak or pai-sound: its sound was there", ""
    came = begins or hi
    got = [at for at, t, p in r["done"] if t == "speak/say/goal/done" and at <= came]
    got = got[-1] if got else None
    if got is None: return "not known", "no piece seen"
    if got <= lo:
        return "the voice's maker: words there, sound not", f"asked {(lo - got) / 1e6:.1f} s before"
    asks = [(at, p["elapsed_us"]) for at, t, p in r["done"] if t == "act/ask/done" and "pai-mind" in str(p.get("unit")) and at - p["elapsed_us"] <= got <= at + 50_000]
    if asks and asks[-1][1] > 200_000:
        return "pai-act: it held the piece", f"{asks[-1][1] / 1e6:.1f} s"
    tools = [(t[:-5], p["elapsed_us"]) for at, t, p in r["done"] if "pai-mind" in str(p.get("unit")) and p.get("elapsed_us", 0) > 200_000
             and at - p["elapsed_us"] < got and at > lo - 200_000 and not t.startswith(("act/ask", "speak/", "mind/"))]
    if tools: return "a tool of the talk in the middle", ", ".join(sorted({t for t, _ in tools}))
    if begins and begins - got > got - lo: return "the voice's maker: words there, sound not", "and the words came late"
    return "the model: its next words came late", ""
def main(names):
    said, rows = 0, []
    for name in names:
        r = read(name)
        if not r["speaker/played"]: print(f"{name}: no speaker/played"); continue
        for of, a, b, whole in silences(r):
            if a is None: said += whole > 1_000_000; continue
            who, how = owner(r, of, a, b, None)
            rows.append(((b[0] - a[1]) / 1e6, who, how, name, of))
    print(f"{said} things said for over 1 s; {len(rows)} silences over 0.04 s, {sum(x[0] > .2 for x in rows)} over 0.2 s, {sum(x[0] > 1.5 for x in rows)} over 1.5 s")
    table = collections.defaultdict(list)
    for s, who, *_ in rows: table[who].append(s)
    print("| whose | over 0.2 s | over 1.5 s | longest |\n|---|---:|---:|---:|")
    for who, v in sorted(table.items(), key=lambda x: -sum(y > .2 for y in x[1])):
        print(f"| {who} | {sum(x > .2 for x in v)} | {sum(x > 1.5 for x in v)} | {max(v):.1f} s |")
    for s, who, how, name, of in sorted(rows, reverse=True): print(f"  {s:5.1f} s  {who}  {how}  {name.split('/')[-2] if '/' in name else name}  {of}")
if __name__ == "__main__": main(sys.argv[1:])
