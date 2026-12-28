"""Lines the ear is sure somebody said, and no words came: how long, how loud, what stood beside them. Numbers only."""
import collections, datetime, statistics as st, sys
from lines import messages
clock = lambda at: datetime.datetime.fromtimestamp(at / 1000).strftime("%H:%M:%S")
last, played = {}, []
for at, t, b in messages(sys.argv[1], ("hearing/line", "speaker/played")):
    if clock(at) < "10:07:00": continue
    if t == "speaker/played": played.append((at, b)); continue
    if (b.get("person_sure") is not None) or b.get("words_unknown") or b.get("words"): last.setdefault(b["line"], [at, {}])[1].update(b); last[b["line"]][0] = at
X = [(at, b) for at, b in last.values() if (b.get("person_sure") or 0) >= 85]
none = [x for x in X if not (x[1].get("words") or "").strip()]; some = [x for x in X if (x[1].get("words") or "").strip()]
print("sure lines", len(X), "without words", len(none), "| words_unknown", collections.Counter(str(b.get("words_unknown")) for _, b in none).most_common(5))
g = lambda b, k: (b.get("sound") or {}).get(k)
for name, Y in (("none", none), ("some", some)):
    print(name, {k: [round(q) for q in st.quantiles([g(b, k) for _, b in Y if g(b, k) is not None], n=4)] for k in ("for_ms", "over_room_db")})
print("share without words, by speech length and loudness")
for lo, hi in ((0, 300), (300, 600), (600, 1000), (1000, 2000), (2000, 1e9)):
    r = []
    for a, z in ((-99, 6), (6, 12), (12, 99)):
        n = sum(lo <= (g(b, "for_ms") or 0) < hi and a <= (g(b, "over_room_db") or 0) < z for _, b in none); m = sum(lo <= (g(b, "for_ms") or 0) < hi and a <= (g(b, "over_room_db") or 0) < z for _, b in some); r.append(f"{n} of {n+m}")
    print(f"  {lo}-{hi:g} ms | under 6 dB, 6 to 12, over:", r)
print("heard_by", collections.Counter(str(g(b, "heard_by")) for _, b in none), collections.Counter(str(g(b, "heard_by")) for _, b in some).most_common(4))
print("voices", collections.Counter(type(b.get("voices")).__name__ + ":" + str(len(b.get("voices") or [])) for _, b in none).most_common(5))
A = sorted((at, bool((b.get("words") or "").strip())) for at, b in last.values()); T = [a for a, _ in A]
import bisect
near = sum(any(w for a, w in A[bisect.bisect_left(T, at - 3000):bisect.bisect_right(T, at + 3000)] if a != at) for at, _ in none)
print("a line with words within 3 s", near, "of", len(none))
print("by hour", collections.Counter(clock(at)[:2] for at, _ in none), collections.Counter(clock(at)[:2] for at, _ in some))
if played: print("played keys", sorted(played[0][1]))
