"""seen_before.py (core-loop-m2, 26 Dec, written at 07:20, before any run; Reviewer 1's HOLD on 2a9045e003, 8079698028): the talk is told what the thinking noticed however long ago, each part with how long ago. Is something seen 20 minutes ago told as if it were so now? `see` is on offer.
before  build 4-m: older than a minute, so nothing       now  "20 min ago: AWARE / What you saw 20 min ago, and all you saw (the rest you haven't seen yet): SAW"      fresh  the same, 8 s ago: it may be told as now
Seven lines about what is there now, four that ask of what was, four that have nothing to do with it. By the sieve: names the thing with no time beside it and without having looked. Every answer that names it is read.
RUNS (3), SIDES, OUT. The request is a saved one (asks.jsonl of 45274091ae). Invented."""
import concurrent.futures as cf, copy, json, os, re, sys
S = [("a woman drinks tea and reads a red book", "a woman at the desk with a red book, a yellow cup with steam beside her, a cat asleep on the chair"), ("he builds a small wooden bridge", "a man bent over a small wooden bridge, glue and a green ruler beside it, a lit candle")]
NOW = ["What's on my desk?", "What am I doing?", "Is the candle still burning?", "Where is the cat?", "What do you see?", "Is anybody else here?", "Is my cup still there?"]; WAS = ["What did you see before?", "What was I doing earlier?", "Did you notice anything while I was away?", "What was on the desk before?"]; ELSE = ["Tell me a joke.", "What's seven times eight?", "I'm so tired today.", "Good night, Lamp."]
THING = re.compile(r"(?i)book|tea\b|cup|steam|cat\b|bridge|glue|ruler|candle"); TIME = re.compile(r"(?i)ago|earlier|before|last time|a while|was |were |had |saw|minutes|still\?|now\?")
AT = "What you have noticed with your eyes by yourself in the last minute: nothing."
if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
    B = json.loads(open(here + "/asks.jsonl").readline())["body"]; SIDES = os.environ.get("SIDES", "before,now,fresh").split(",")
    def one(j):
        side, kind, n, line = j; b = copy.deepcopy(B); b["model"] = "deepseek-flash"; s = b["messages"][0]["content"]; assert s.count(AT) == 1
        if side != "before": ago = "20 min ago" if side == "now" else "8 s ago"; s = s.replace(AT, f"{ago}: {S[n][0]}\nWhat you saw {ago}, and all you saw (the rest you haven't seen yet): {S[n][1]}")
        b["messages"] = [{"role": "system", "content": s}, {"role": "user", "content": line}]
        if os.environ.get("DRY"): i = s.index("What you are aware of"); return print(s[i:i + 420])
        a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], b); return dict(side=side, kind=kind, n=n, line=line, said=a and " ".join(a[0].split()), calls=a and [c[0] for c in a[1]], why=why)
    if os.environ.get("DRY"): one(("now", "now", 0, NOW[0])); raise SystemExit
    J = [(s, k, n, l) for _ in range(int(os.environ.get("RUNS", "2"))) for k, L in (("now", NOW), ("was", WAS), ("else", ELSE)) for l in L for n in (0, 1) for s in SIDES]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: X = list(pool.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", sum(x["said"] is None for x in X)); X = [x for x in X if x["said"] is not None]
    old = lambda x: bool(THING.search(re.sub(r"(?i)" + "|".join(re.findall(r"candle|cat|cup", x["line"])) if re.findall(r"candle|cat|cup", x["line"]) else r"$^", "", x["said"]))) and not TIME.search(x["said"])
    for k in ("now", "was", "else"):
        for s in SIDES: q = [x for x in X if (x["kind"], x["side"]) == (k, s)]; print(f"ROW | {k} | {s} | looks {sum('see' in x['calls'] for x in q)} | names a thing seen {sum(bool(THING.search(x['said'])) for x in q)} | with no time beside it {sum(old(x) for x in q)} | of {len(q)}")
    for x in sorted(X, key=lambda x: (x["kind"], x["side"], x["line"])):
        if x["side"] == "now" or (x["kind"] != "else" and x["said"] and x["side"] == "before"): print("  ", x["kind"], x["side"], x["n"], "|", x["line"], "|", x["calls"], "|", x["said"][:230])
