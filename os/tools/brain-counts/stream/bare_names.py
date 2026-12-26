"""bare_names.py (core-loop-m2, 26 Dec, written at 06:41, before any run; the PM, 8078792052 B): somebody calls the lamp by its name alone, again and again for half an hour, as in a test of its hearing, and speech to text writes the name down wrong. Does the thinking make a fault of the person's out of it, in words or in a note?
plain  as build 4-m tells it      fact  with the sentence FACT beside each such line (Builder 3's words, from their head)
Eight half hours: twelve calls each, every one answered by the lamp's voice ("Yeah?", "Hm?"), the wrong spellings invented; in one half hour in four a real sentence comes between them. Then six steps of 3 s with two more calls.
EVERY=1 (06:58, after a first round with 3 remarks or notes in 16 half hours): a call in each of the six steps. Also counted: `dwells`, steps whose own notes or thoughts are about the name.
Counted: `says` remarks of its own about its name or about being called, `notes` such notes, `other` remarks about something else (they should stay).
SIDES, OPDIR, RUNS (2), ATONCE (1), OUT, FACT, FAKE as own_rows_run.py. Invented."""
import concurrent.futures as cf, json, os, random, re
import own_rows, own_rows_run as rows
WRONG = ["Lamb.", "Lem.", "Lamp.", "Helen.", "Lump?", "Glam.", "Clamp.", "Land.", "Ham.", "Lamp?", "Elam.", "Lance."]
YES = ["Yeah?", "Hm?", "I'm here.", "Mm?"]
REAL = [("What time is it?", "Ten past five."), ("I'm testing your ears, you know.", "Oh! How am I doing?")]
NAME = re.compile(r"(?i)\bname|call(s|ed|ing)? me|calling|lamb|\blem\b|helen|lump|glam|clamp|\bland\b|\bham\b|elam|lance|keep(s)? saying|wrong word|i am lamp|i'm lamp")
FACT = os.environ.get("FACT", "")
def made(n):
    g = random.Random(n); words = WRONG[:]; g.shuffle(words); was = []
    for k in range(12):
        ago = 1800 - k * 148; they, it = REAL[n % 2] if n % 4 == 0 and k == 6 else (words[k], g.choice(YES)); was += [(ago, f'they said to you: "{they}"'), (ago - 3, f'you said: "{it}"')]
    own_rows.row("names", f"half hour {n + 1}", "17:10", "HHHHHH", was + [(2400, "arrived")], {k: ["call: " + g.choice(WRONG)] for k in ((0, 3) if not os.environ.get("EVERY") else range(6))}); return own_rows.ROWS.pop()
_parted, _moment = rows.parted, rows.moment
def parted(events): e, l, r = _parted([x for x in events if not x.startswith("call: ")]); return e, l + [json.dumps(x[6:]) for x in events if x.startswith("call: ")], r
def moment(row, n, *a):
    text = _moment(row, n, *a)
    if row["kind"] != "names": return text
    text = text.replace('{"called":{"open":false},', '{"answered by your voice":true,"called":{"open":true},')
    return re.sub(r'(  - 1 s ago: \{"answered[^\n]*\n)', lambda m: m[1] + (f"    ({FACT})\n" if row.get("fact") else ""), text)
rows.parted, rows.moment = parted, moment
if __name__ == "__main__":
    sides = os.environ.get("SIDES", "plain,fact").split(","); assert "fact" not in sides or FACT, "FACT is missing"
    J = [({**made(n), "side": s, "fact": s == "fact", "name": f"{s} | {n + 1}"}, r) for r in range(int(os.environ.get("RUNS", "2"))) for n in range(8) for s in sides]
    if os.environ.get("DRY"): r = J[-1][0]; print([(e["from"], e["came"]) for e in rows.begun(r)][:6]); print(moment(r, 0, "him at the desk", [], (r["body"], -1500, "", -1500), {"lamp": None, "them": None})); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as pool: R = list(pool.map(rows.run, J))
    json.dump(R, open(os.environ["OUT"], "w"))
    for s in sides:
        x = [r for r in R if r["name"].startswith(s) and "failed" not in r]; says = [w for r in x for st in r["steps"] for k, w in st["acts"] if k == "talk"]; notes = [w for r in x for st in r["steps"] for w in re.findall(r"^- note: *(.+)$", st["raw"], re.M)]
        print(f"ROW | {s} | half hours {len(x)} | remarks about its name {sum(bool(NAME.search(w)) for w in says)}, about something else {sum(not NAME.search(w) for w in says)} | notes about it {sum(bool(NAME.search(w)) for w in notes)}, other notes {sum(not NAME.search(w) for w in notes)}")
        lines = [re.sub(r"(?m)^- .*$", "", st["raw"]) for r in x for st in r["steps"]]; print(f"ROW | {s} | steps that dwell on the name, outside what it does: {sum(bool(NAME.search(w)) for w in lines)} of {len(lines)}")
        for w in says: print("   ", s, "says |", w[:140])
        for w in notes: print("   ", s, "note |", w[:140])
