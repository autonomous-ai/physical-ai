#!/usr/bin/env python3
"""What we played into the lamp's own speech, cut out for `hear/first_words.py` (laptop team): CLIPS.tsv and one record a play.

    clips_over_voice.py OUT RUN…      # RUN/cases.jsonl(.gz), RUN/lamp/{hearing_line,speaker_played,voice_saying,mic2_over_voice}.jsonl(.gz)
OUT/QUIET.tsv: the same for what was said into its silence. Read it with the same reader first: a word it doesn't get there says nothing over the voice either.
OUT/CLIPS.tsv: name, record, what was said, what the lamp was saying, the line's id. OUT/<run>.jsonl.gz: `mic2/over_voice` and `hearing/line` of that play in one file, as first_words.py reads one.
The line: open from the clip's beginning to 2 s behind its end, the one with the most of its words; a clip without a line stands in no row and is counted.
OUT holds sound and words: it's made readable for its owner alone and stays on the Mac. Printed are counts, no word."""
import base64, collections, gzip, json, os, re, statistics, sys
opened = lambda p, m="rt": (gzip.open if p.endswith(".gz") else open)(p, m)
def path(r, n): return next((p for p in (f"{r}/{n}.jsonl", f"{r}/{n}.jsonl.gz") if os.path.exists(p)), None)
def rows(p):
    for l in opened(p) if p else ():
        try: d = json.loads(l); yield d["header"]["at_us"], json.loads(base64.b64decode(d["payload_b64"]))
        except (ValueError, KeyError, TypeError): continue
W = lambda s: re.findall(r"[a-z0-9']+", (s or "").lower())
os.umask(0o077); out = sys.argv[1]; os.makedirs(out, exist_ok=True); made, still = [], []
for r in sys.argv[2:]:
    r = os.path.expanduser(r.rstrip("/")); run = os.path.basename(r); N = collections.Counter()
    sound = path(r + "/lamp", "mic2_over_voice")
    if not sound: print(run, "no mic2/over_voice kept: nothing to cut"); continue
    C = [json.loads(l) for l in opened(path(r, "cases")) if l.strip()]; L, F, last = {}, {}, {}
    for at, b in rows(path(r + "/lamp", "hearing_line")):
        x = L.setdefault(b["line"], dict(a=b.get("start_us") or at, z=at, w=set())); x["z"] = at; x["w"] |= set(W(b.get("words")))
        if b.get("final"): F.setdefault(b["line"], at)
    off = [e["at"] * 1000 - F[e["b"]["line"]] for c in C for e in c["events"] if e["t"] == "hearing/line" and e["b"].get("final") and e["b"].get("line") in F]
    if not off: print(run, "no line in both clocks: left out"); continue
    off = statistics.median(off)                                             # this Mac's clock less the lamp's
    on = [(at, b["of"]) for at, b in rows(path(r + "/lamp", "speaker_played")) if b.get("of") and (b.get("level") or 0) > .001]
    say = [(at, b.get("text") or b.get("words") or "") for at, b in rows(path(r + "/lamp", "voice_saying"))]
    for c in C:
        for n, s in enumerate(c["said"]):
            if not s.get("from") or not s.get("words"): continue
            a, z = s["from"] * 1000 - off, s["to"] * 1000 - off
            over = any(a - 1e6 <= t <= a + 1.5e6 for t, _ in on); N["into its voice" if over else "into its silence"] += 1; near = [(k, x) for k, x in L.items() if x["a"] < z + 2e6 and x["z"] > a and x["a"] > a - 3e7]
            best = max(near, key=lambda k: (len(k[1]["w"] & set(W(s["words"]))), k[1]["a"]), default=None)
            if not best: N["without a line, " + ("into its voice" if over else "into its silence")] += 1; continue
            told = " ".join(t for at, t in say if a - 2e7 <= at <= z + 1e6)
            (made if over else still).append((f"{run}-{c['id']}-{n + 1}", f"{os.path.abspath(out)}/{run}.jsonl.gz", s["words"], re.sub(r"\s+", " ", told), best[0]))
    with gzip.open(f"{out}/{run}.jsonl.gz", "wt", compresslevel=4) as f:
        for p in (sound, path(r + "/lamp", "hearing_line")): f.writelines(l for l in opened(p) if '"payload_b64"' in l)
    print(run, dict(N))
open(out + "/CLIPS.tsv", "w").writelines("\t".join(m) + "\n" for m in made)
open(out + "/QUIET.tsv", "w").writelines("\t".join(m) + "\n" for m in still); print("rows in CLIPS.tsv:", len(made), "| in QUIET.tsv:", len(still))
