"""strict.py FOLDER...: a second look at what read.py called seen. Only what the ring does from the call's own light on counts (the lift for a call, or the small one
at a line's beginning over levels 1 and 2), against every look of the 8 s before that light: a show's next colour, or the voice falling silent, is then no answer.
And `alone`: how far the lifted ring is from the light under it at rest, the person's or the one an answer marked: what the lift itself changes."""
import gzip, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import read
LIFTS = ("expression-called", "expression-notice")
tally = {}
for folder in sys.argv[1:]:
    film = read.Film(folder); rows = [json.loads(l) for l in gzip.open(f"{folder}/kept.jsonl.gz", "rt")]
    shows = [(t, v.get("request")) for t, _, topic, v in rows if topic == "light/show"]
    for c in read.read(folder):
        if c.get("void") or c.get("nobody"): continue
        room = read.DAY if c["kind"] == "day" else read.RING; until = c["sign"] + read.WITHIN
        given = next((t for t, r in shows if c["call"] <= t <= until and r and r["claim"]["source"] in LIFTS), None)
        if given is None: print(f"{folder} {c['n']} {c['kind']}: no light was given for the call"); continue
        seen, most = read.new_look(film, max(given - read.BEFORE, c["state"]), given, until, room)
        # The light under the lift, at rest: the mark's as it showed between the answer's end and the call, else the person's.
        if c["before"] == "answer": under = film.between(c["state"] + 0.6, c["call"])
        else: under = film.between(c["set"] + 2, c["set"] + 11)
        mark = c["before"] == "speaks" and c.get("mark"); alone = None
        if not mark and c["before"] != "show":
            rest = {read.look(p, room) for _, p in under}; lit = [read.look(p, room) for _, p in film.between(until - 0.1, until)]
            alone = min(read.far(l, o) for l in lit for o in rest)
        k = tally.setdefault(c["kind"], [0, 0, [], [], 0]); k[0] += 1; k[1] += seen is not None; k[2].append(most); k[4] += c["seen"] is not None
        if seen is not None: k[3].append(seen - c["sign"])
        if alone is not None: tally.setdefault("alone " + c["kind"], []).append(round(alone, 1))
        if (seen is None) != (c["seen"] is None) or (alone is not None and alone < read.SEEN): print(f"{folder.rstrip('/').split('/')[-1]}.{c['n']} {c['kind']} {c['before']} on {c['light']} {c.get('mark')}: first rule {c['seen']}, strict {seen and seen - c['sign']}, moved {most:.1f}, alone {alone and round(alone, 1)}")
for kind, k in tally.items():
    if kind.startswith("alone"): print(kind, "least", min(k), "under 8:", sum(a < read.SEEN for a in k), "of", len(k))
    else: s = sorted(k[3]); print(f"{kind}: strict {k[1]} of {k[0]} (first rule {k[4]}), least moved {min(k[2]):.1f}, after the sign middle {s[len(s) // 2]:+.2f}, longest {s[-1]:+.2f}")
