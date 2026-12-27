"""Whose is each silence in the middle of something the lamp says? Times, ids and service names only, no words.
python3 -I owners.py RUN... : a run's folder (bus.jsonl or bus.jsonl.gz, lines {"t", "at", "b"}), or a file of `pai-bus record-all`.
For the longest of them (LONGEST=12) also what a person hears, second by second, still with no words: how many were said before it
and after it, and whether it broke off inside a sentence."""
import base64, collections, gzip, json, os, sys
MIN = 40_000
TOPICS = ("speaker/played", "voice/saying", "voice/now", "voice/state", "hearing/turn", "act/progress")
NEEDED = ("speaker/played", "voice/saying", "voice/now", "speak/say/goal/done")
WHO_HELD = "act/ask/done"  # Without it the model's delay can't be told from pai-act's.
def rows(name):
    if os.path.isdir(name): name = next((p for p in (os.path.join(name, "bus.jsonl"), os.path.join(name, "bus.jsonl.gz")) if os.path.exists(p)), name)
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as lines:
        for line in lines:
            try: m = json.loads(line)
            except ValueError: continue
            if "t" in m and "at" in m:
                if isinstance(m.get("b"), dict): yield int(m["at"] * 1000), m["t"], m["b"]
            elif "header" in m and "payload_b64" in m:
                try: yield m["recv_us"], m["header"]["topic"], json.loads(base64.b64decode(m["payload_b64"]))
                except ValueError: continue
def read(name):
    out = collections.defaultdict(list)
    for at, t, p in rows(name):
        if t in TOPICS or t.endswith("/done"): out["done" if t.endswith("/done") else t].append((at, t, p))
        if t in NEEDED or t == WHO_HELD: out["seen"].append(t)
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
    # In the middle of a sentence: its end was told, so all its sound had come (`to`). A remark that lets somebody talk isn't told on
    # `voice/now`, which is of answers alone.
    there = [at for at, _, p in r["voice/saying"] if p["of"] == of and p["from"] + 480 < b[2] <= (p.get("to") or 0) + 480]
    if there and min(there) <= lo and b[2] - a[2] >= 0:
        turn = [(at, p) for at, _, p in r["hearing/turn"] if lo - 2_000_000 <= at <= hi + 500_000]
        said = {p.get("words") for _, p in turn}
        if turn: return "lets somebody talk", "words" if True in said else "no word" if False in said else "not known"
        return "pai-speak or pai-sound: its sound was there", ""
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
    return ("the model: its next words came late" if WHO_HELD in r["seen"] else "the model or pai-act: this run can't tell which"), ""
def hears(r, of, a, b):
    """What a person hears around it: seconds from the last sound."""
    lo, hi, parts = a[3], b[3], {}
    for _, _, p in r["voice/saying"]:
        if p["of"] == of: parts[p["from"]] = p
    before = [p for f, p in sorted(parts.items()) if f < b[2] - 480]
    after = [p for f, p in sorted(parts.items()) if f >= b[2] - 480]
    count = lambda some: sum(len(p.get("words", "").split()) for p in some)
    last = before[-1].get("words", "").rstrip() if before else ""
    whole = last.endswith((".", "!", "?", "…", '"', "'")) and (before[-1].get("to") is None or abs(before[-1]["to"] - a[2]) < 4_800 or before[-1]["to"] <= b[2] + 480)
    told = [f"{count(before)} words, {'a whole sentence' if whole else 'BROKEN OFF inside a sentence'}"]
    then = [(at, "the lamp's state: " + p["state"] + (", holds" if p.get("holds") else "")) for at, _, p in r["voice/state"]]
    then += [(at, "somebody: " + p["state"] + ("" if p.get("words") is None else ", a word" if p["words"] else ", no word")) for at, _, p in r["hearing/turn"]]
    was, lines = None, []
    for at, what in sorted(then):
        if lo - 1_500_000 <= at <= hi + 300_000 and what != was: lines.append(f"{(at - lo) / 1e6:+.1f} {what}")
        if at <= hi + 300_000 and lo - 1_500_000 <= at: was = what
    return "; ".join(told + lines[:12] + [f"{(b[0] - a[1]) / 1e6:+.1f} goes on, {count(after)} words"])
def main(names):
    said, found = 0, []
    for name in names:
        r = read(name)
        gone = [t for t in NEEDED if t not in r["seen"]]
        if gone: print(f"{name}: left out, it has no {', '.join(gone)}"); continue
        for of, a, b, whole in silences(r):
            if a is None: said += whole > 1_000_000; continue
            who, how = owner(r, of, a, b, None)
            found.append(((b[0] - a[1]) / 1e6, who, how, os.path.basename(name.rstrip("/")), of, hears(r, of, a, b)))
    print(f"{said} things said for over 1 s; {len(found)} silences over 0.04 s, {sum(x[0] > .2 for x in found)} over 0.2 s, {sum(x[0] > 1.5 for x in found)} over 1.5 s")
    table = collections.defaultdict(list)
    for s, who, *_ in found: table[who].append(s)
    print("| whose | over 0.2 s | over 1.5 s | longest |\n|---|---:|---:|---:|")
    for who, v in sorted(table.items(), key=lambda x: -sum(y > .2 for y in x[1])):
        print(f"| {who} | {sum(x > .2 for x in v)} | {sum(x > 1.5 for x in v)} | {max(v):.1f} s |")
    found.sort(key=lambda x: -x[0])
    for s, who, how, name, of, _ in found: print(f"  {s:5.1f} s  {who}  {how}  {name}  {of}")
    print("What a person hears in the longest:")
    for s, who, how, name, of, what in found[:int(os.environ.get("LONGEST", "12"))]: print(f"  {s:5.1f} s  {name}  {who}: {what}")
if __name__ == "__main__": main(sys.argv[1:])
