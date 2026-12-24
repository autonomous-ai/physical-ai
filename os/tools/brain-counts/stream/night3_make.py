"""Makes night3.json: invented weeks as the program tells them, for night3.py. Nobody real is in it.
The words are read out of os/crates/tasks/src/night_routines.rs, so what is counted is what is built."""
import datetime, json, random, re, sys
src = open(sys.argv[1]).read()
def const(name):
    raw = re.search(name + r': &str = "(.*?)";', src, re.S).group(1)
    return re.sub(r'\\\n\s*', '', raw)
ASK, HEAD = const("ASK"), const("THERE_HEADING")
OLD = json.load(open(sys.argv[2]))["ask"]
D = "mon tue wed thu fri sat sun".split()
days = [datetime.date(2026, 12, 10) + datetime.timedelta(i) for i in range(14)]
hm = lambda m: "%02d:%02d" % (m // 60, m % 60)
def week(kind, r):
    out = {}
    for d in days:
        w = d.weekday(); j = lambda m, s: int(r.gauss(m, s)); s = []
        if kind == "office" and w < 5: s = [(j(550, 5), j(722, 6)), (j(776, 7), j(1085, 12))]
        if kind == "three" and w in (0, 2, 4): s = [(j(1140, 5), j(1230, 6))]      # mon, wed, fri evenings only
        if kind == "leaves" and w < 5: s = [(r.randrange(420, 960), j(1080, 5))]   # comes at any time, leaves at 18:00
        if kind == "none":
            t = r.randrange(430, 800)
            for _ in range(r.randrange(1, 4)):
                e = t + r.randrange(20, 125); s.append((t, min(e, 1300))); t = e + r.randrange(30, 240)
                if t > 1230: break
        out[d] = s
    return out
def told(wk, new):
    t = "Their page:\n\n\nThe last days' pages:\n"
    for d in days:
        if not wk[d]: continue
        t += "\n## %s%s\nThe lamp's place that day:\n" % (D[d.weekday()] + " " if new else "", d)
        t += "".join("- %s someone came\n- %s nobody there\n" % (hm(a), hm(b)) for a, b in wk[d])
    if not new: return t
    rows = []
    for m in range(0, 1440, 30):
        some, look = [0] * 7, [0] * 7
        for d in days:
            look[d.weekday()] += 1; some[d.weekday()] += any(a <= m < b for a, b in wk[d])
        if rows and rows[-1][2:] == [some, look]: rows[-1][1] = m
        else: rows.append([m, m, some, look])
    t += "\n%s\n" % HEAD
    for a, b, s, l in rows:
        t += "- %s: someone on %d of %d days, nobody on %d (%s)\n" % (hm(a) + (" to " + hm(b) if b > a else ""), sum(s), sum(l), sum(l) - sum(s), ", ".join("%s %d of %d" % x for x in zip(D, s, l) if x[2]))
    return t
W = {}
for kind, n in (("none", 6), ("office", 2), ("three", 2), ("leaves", 2)):
    for i in range(n):
        wk = week(kind, random.Random("%s%d" % (kind, i)))
        W["%s%d" % (kind, i)] = {"old": told(wk, False), "new": told(wk, True)}
json.dump({"ask": {"old": OLD, "new": ASK}, "weeks": W}, open("night3.json", "w"), indent=1)
