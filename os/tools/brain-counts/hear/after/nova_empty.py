"""The same lines, Nova's alone: in what order, on which build, how long after the talk's last line for the lamp. Numbers only."""
import collections, datetime, itertools, statistics as st, sys
from lines import messages
clock = lambda at: datetime.datetime.fromtimestamp(at / 1000).strftime("%H:%M:%S")
last, first, said = {}, {}, []
for at, t, b in messages(sys.argv[1], ("hearing/line", "voice/line")):
    if clock(at) < "10:07:00": continue
    if t == "voice/line": said.append((at, b)); continue
    first.setdefault(b["line"], at); last.setdefault(b["line"], [at, {}])[1].update(b)
g = lambda b, k: (b.get("sound") or {}).get(k)
N = sorted((first[i], i, b) for i, (at, b) in last.items() if g(b, "heard_by") == "nova" and (b.get("person_sure") or 0) >= 85)
empty = lambda b: not (b.get("words") or "").strip()
print("nova, sure", len(N), "empty", sum(empty(b) for *_, b in N))
runs = [(k, len(list(v))) for k, v in itertools.groupby(empty(b) for *_, b in N)]
print("runs of empty", sorted((n for k, n in runs if k), reverse=True), "| by chance, half and half, the longest of 150 would be about 7")
for name, a, z in (("to 12:04", "10:07", "12:04"), ("12:04-13:55", "12:04", "13:55:41"), ("the tenth", "13:55:41", "15:10"), ("after 15:10", "15:10", "24")):
    Y = [b for at, _, b in N if a <= clock(at) < z]; L = [b for b in Y if (g(b, "for_ms") or 0) >= 1000]
    print(name, "empty", sum(map(empty, Y)), "of", len(Y), "| from 1 s on", sum(map(empty, L)), "of", len(L))
pre = collections.Counter(i.split("-line-")[0] for _, i, _ in N); print("pai-hear starts", [(clock(min(at for at, i, _ in N if i.startswith(p))), n, sum(empty(b) for _, i, b in N if i.startswith(p))) for p, n in pre.items()])
print("when", [(clock(at), "-" if empty(b) else "w", round((g(b, "for_ms") or 0) / 1000, 1), g(b, "over_room_db")) for at, _, b in N])
