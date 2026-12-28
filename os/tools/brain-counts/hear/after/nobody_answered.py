#!/usr/bin/env python3
"""How long does "you asked something, and nobody has answered you yet" stand beside the room's lines? And the lines with no words.

    nobody_answered.py BUS.jsonl [--from HH:MM:SS]

By the lists the lamp itself had (`world/state`), with the rule of `for_me::waits_s`: its last words are a question said to the end, and no
line since was for it. Prints counts and times only, never a word."""
import bisect, collections, datetime, statistics as st, sys
from lines import messages
P = sys.argv[1]; since = sys.argv[sys.argv.index("--from") + 1] if "--from" in sys.argv else "00:00:00"
clock = lambda at: datetime.datetime.fromtimestamp(at / 1000).strftime("%H:%M:%S")
entries, judged, lines = {}, {}, {}
for at, t, b in messages(P, ("world/state", "hearing/line")):
    if clock(at) < since: continue
    if t == "world/state":
        h = b.get("happened") or {}
        for e in h.get("entries") or []:
            if e["n"] not in entries: entries[e["n"]] = e
            j = e.get("judged") or (e.get("heard") or {}).get("called")
            if j and e.get("ref"): judged[e["ref"]] = (e.get("to_the_lamp") if e.get("to_the_lamp") is not None else (True if j.get("open") else (False if e.get("said_to") else None)))
    else: lines.setdefault(b.get("line"), []).append((at, b))
E = sorted(entries.values(), key=lambda e: e["at_us"])
print("entries", len(E), collections.Counter(e["kind"] for e in E).most_common(12))
heard = [e for e in E if e.get("heard")]; T = [e["at_us"] for e in E]
asked = [i for i, e in enumerate(E) if e.get("said") and e["said"]["text"].rstrip().endswith("?") and not e["said"].get("cut") and not e["said"].get("ended")]
print("said", sum(bool(e.get("said")) for e in E), "questions at the end", len(asked))
stood, ages, per = 0, [], []
for h in heard:
    k = bisect.bisect_left(T, h["at_us"]); later = []
    for e in reversed(E[max(0, k - 64):k]):
        if not e.get("said"): later.append(e); continue
        s = e["said"]
        if s["text"].rstrip().endswith("?") and not s.get("cut") and not s.get("ended") and not any(judged.get(x.get("ref")) is True for x in later if x.get("heard")):
            ages.append((h["at_us"] - e["at_us"]) / 1e6); per.append(e["n"])
        break
print("lines", len(heard), "with the sentence", len(ages))
if ages:
    a = sorted(ages); print("seconds: middle", round(st.median(a)), "nine in ten", round(a[int(.9 * (len(a) - 1))]), "longest", round(a[-1]))
    for lo, hi in ((0, 25), (25, 60), (60, 300), (300, 1e9)): print(f"  {lo} to {hi:g} s:", sum(lo <= x < hi for x in a))
    print("  questions behind them", len(set(per)), "| most lines behind one", collections.Counter(per).most_common(5))
print("\nno words, though the ear is 85 sure of a person")
last = {}
for i, v in lines.items():
    for at, b in v:
        if b.get("state") in ("over", "ended", None) or not b.get("open", True): last[i] = (at, b)
E2 = [(at, b) for at, b in last.values() if not (b.get("words") or "").strip() and (b.get("person_sure") or 0) >= 85]
full = [(at, b) for at, b in last.values() if (b.get("words") or "").strip()]
def row(name, X):
    f = lambda k: [((b.get("sound") or {}).get(k)) for _, b in X if (b.get("sound") or {}).get(k) is not None]
    m, d = f("for_ms"), f("snr_db") or f("over_db") or f("db")
    print(name, len(X), "| speech ms: middle", st.median(m) if m else "-", "over 1 s", sum(x > 1000 for x in m), "| dB", st.median(d) if d else "-", "| again", collections.Counter(b.get("again") if not isinstance(b.get("again"), dict) else "dict" for _, b in X).most_common(4))
row("without", E2); row("with words", full)
print("keys", sorted({k for _, b in E2 for k in b}), "| sound", sorted({k for _, b in E2 for k in (b.get("sound") or {})}))
print("languages", collections.Counter(str(b.get("language")) for _, b in full).most_common(4))
