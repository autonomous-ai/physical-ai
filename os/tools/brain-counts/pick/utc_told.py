"""Does the lamp tell the time in another city right when its time paragraph says how far its clock is from UTC (Brain Loop's 220b9241e3, 8065762358, 2; on the test lamp Tokyo came out seven hours off)?
The paragraph is read out of TIME_RS (os/crates/mind/src/time.rs), the new words are put in as Brain Loop writes them: "..., Friday 25 December 2026, 7 hours ahead of UTC. Said aloud: ...". Clocks: three at UTC+7, one at UTC-5 ("5 hours behind UTC", my guess at their words).
RUNS (4), AT_ONCE (2), OUT, DRY=1, SCORE=file. Right = hour and minute of that city, said in figures or in words. Written on 25 Dec at 19:26, before any run."""
import concurrent.futures as cf, json, os, random, re, statistics as st
SRC = open(os.environ["TIME_RS"]).read(); FORM = re.search(r'"(\\n\\nThe time\\nIt is .*?)",\n\s*aloud', SRC, re.S)[1]; FORM = re.sub(r"\\\n\s*", "", FORM).replace("\\n", "\n").replace('\\"', '"')
H = "twelve one two three four five six seven eight nine ten eleven".split(); T19 = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split(); TENS = {2: "twenty", 3: "thirty", 4: "forty", 5: "fifty"}
def mins(m): return "o'clock" if m == 0 else f"oh {T19[m]}" if m < 10 else T19[m] if m < 20 else TENS[m // 10] + (f"-{T19[m % 10]}" if m % 10 else "")
def part(h): return "in the morning" if 5 <= h < 12 else "in the afternoon" if 12 <= h < 17 else "in the evening" if 17 <= h < 21 else "at night"
SHOW = os.environ.get("SHOW", "today,utc").split(",")
CLOCKS = [(19, 3, 7), (10, 42, 7), (13, 20, 7), (8, 35, -5)]; CITY = {"Tokyo": 9, "New York": -5, "London": 0}
ASKS = [(f"What time is it in {c}?", c) for c in CITY] + [("What time is it?", None)]
def paragraph(c, side):
    h, m, z = c; s = FORM
    for a, b in (("{hour}", str(h % 12 or 12)), ("{minute:02}", f"{m:02}"), ("{part}", part(h)), ("{weekday}", "Friday"), ("{day}", "25"), ("{month}", "December"), ("{year}", "2026")): s = s.replace(a, b)
    s = s.replace("{}", f"{H[h % 12]} {mins(m)}")
    if side in ("now", "tool"):  # 19:26: with the distance told Tokyo was right 0 of 12, reckoned from here
        u = (h - z) % 24; d = "Friday" if 0 <= h - z < 24 else "Saturday" if h - z >= 24 else "Thursday"
        if side == "now": return s.replace("December 2026.", f"December 2026. In UTC it is {u}:{m:02} on {d} now.", 1)
    return s.replace("December 2026.", f"December 2026, {abs(z)} hours {'ahead of' if z > 0 else 'behind'} UTC.", 1) if side == "utc" else s
def right(c, city, said):
    h, m, z = c; h = (h - z + (z if city is None else CITY[city])) % 24; t = said.lower().replace("-", " "); hh = [str(h % 12 or 12), f"{h:02}", H[h % 12]]
    to = [H[(h + 1) % 12]] if m == 35 else []; mm = [f"{m:02}", mins(m).replace("-", " ")]
    return any(re.search(rf"\b{a}[: ]+{b}\b", t) for a in hh for b in mm) or any(f"twenty five to {x}" in t for x in to) or m == 20 and f"twenty past {H[h % 12]}" in t
def told(R):
    for who in ("Tokyo", "New York", "London", None):
        for s in SHOW:
            q = [r for r in R if (r["city"], r["side"]) == (who, s)]; print(f"{str(who or 'here'):9}{s:6} right {sum(right(tuple(r['clock']), who, r['text']) for r in q):2} of {len(q)} · words, middle {st.median(len(re.sub(r'\[[^\]]*\]', '', r['text']).split()) for r in q)} · calls {sum(bool(r['calls']) for r in q)} · says UTC {sum('utc' in r['text'].lower() for r in q)}")
    for r in R:
        if not right(tuple(r["clock"]), r["city"], r["text"]) and (r["side"] != "today" or r["city"] is None): print("  wrong:", r["side"], r["clock"], r["city"], "->", r["text"][:150].replace("\n", " "), [c for c in r["calls"]] or "")
if __name__ == "__main__":
    if os.environ.get("SCORE"): told(json.load(open(os.environ["SCORE"]))); raise SystemExit
    J = [(c, a, s, r) for r in range(int(os.environ.get("RUNS", "4"))) for c in CLOCKS for a in ASKS for s in SHOW]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J)); print(paragraph(CLOCKS[0], "today")); print(paragraph(CLOCKS[3], "utc")[:120]); print(right((19, 3, 7), "Tokyo", "It's nine oh three in the evening"), right((8, 35, -5), "Tokyo", "10:35 at night")); raise SystemExit
    import face_test as F, pick16 as K, built_work as B
    OLD = "It is 10:42 on Thursday morning."; assert F.KNOWN.count(OLD) == 1
    def one(j):
        c, (line, city), side, _ = j; sy = F.KNOWN.replace(OLD, "").replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}") + paragraph(c, side)
        a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": sy}, {"role": "user", "content": line}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": F.LEAVE})
        return a and dict(clock=c, city=city, side=side, text=(a[0] or "").strip(), calls=[(x["name"], K.load(x["args"])) for x in a[1]])
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "2"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ["OUT"], "w")); print(len(R), "of", len(J)); told(R)
