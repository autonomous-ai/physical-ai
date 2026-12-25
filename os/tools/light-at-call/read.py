#!/usr/bin/env python3
"""read.py [-v] FOLDER...: a line for each case, and the table by kind. What a person sees is worked out from the ring's film: the 32 pixels as the lamp's own
face draws them, under the product's own ceiling of 30 (`--ring-film`).

A LOOK is the ring's mean colour in CIELAB and how uneven it is round the ring (each pixel with its two neighbours either side, as a diffuser blurs them).
SEEN: within 0.5 s of the name's first sign the ring takes a look at least 8 away from every look it had in the 8 s before anything was said (or since the
show, the story or the end of the answer began), and keeps away for 0.2 s. So its own breath and a show's own colours are no answer. 8 is Light's bar:
about three times what an eye just tells apart side by side.
BACK: later the ring is again within 8 of the looks it had at rest in the light the person set, for 1 s, with no light over it, by 5 s after the
answer and any light the answer marked are over.
RIGHT: seen and back. The room: in the dark and where no room is said the ring is all there is to see, and its own fullest white is the eye's white. By
daylight the room's light lies on the ring too (VEIL, a share of the ring's fullest white) and the eye's white is white paper in that room."""
import gzip, json, sys
CEILING = 30.0; SEEN = 8.0; WITHIN = 0.5; HOLDS = 0.2; BEFORE = 8.0; STEP = 0.02
DAY = (0.18, 0.225)            # 500 lux on a ring whose fullest white is about 700 cd/m2: an estimate, nobody has measured this ring
WINDOW = (0.73, 0.90)          # 2000 lux, close to a window: said beside it, not judged by
RING = (0.0, 1.0)


def lab(rgb, room):
    veil, white = room; r, g, b = rgb
    x = ((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505 + veil) / white
    y = (0.2126 * r + 0.7152 * g + 0.0722 * b + veil) / white
    z = ((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089 + veil) / white
    f = lambda t: t ** (1 / 3) if t > 0.008856 else 7.787 * t + 16 / 116
    return 116 * f(y) - 16, 500 * (f(x) - f(y)), 200 * (f(y) - f(z))


def far(a, b): return sum((p - q) ** 2 for p, q in zip(a, b)) ** 0.5


def look(pixels, room, kept={}):
    key = (pixels, room)
    if key not in kept:
        raw = [c / CEILING for c in bytes.fromhex(pixels)]; dots = [raw[n * 3:n * 3 + 3] for n in range(32)]
        mean = lab([sum(d[c] for d in dots) / 32 for c in range(3)], room)
        soft = [lab([sum(dots[(n + k) % 32][c] for k in (-2, -1, 0, 1, 2)) / 5 for c in range(3)], room) for n in range(32)]
        kept[key] = (*mean, sum(far(s, mean) for s in soft) / 32)
    return kept[key]


class Film:
    def __init__(self, folder):
        self.at, self.px = [], []
        for line in gzip.open(f"{folder}/ring-film.jsonl.gz", "rt"):
            try: frame = json.loads(line)
            except ValueError: continue
            self.at.append(frame["at_unix_ms"] / 1e3); self.px.append(frame["pixels"])

    def between(self, start, end):
        """(time, pixels) as shown from `start` to `end`: the one already there, then each change."""
        from bisect import bisect_right
        n = max(0, bisect_right(self.at, start) - 1); m = bisect_right(self.at, end)
        return [(max(start, self.at[i]), self.px[i]) for i in range(n, m)]


def new_look(film, since, begun, until, room):
    """When the ring first took a look unlike all before `begun` and kept it, how far it was, and the farthest by `until`."""
    old = {look(p, room) for _, p in film.between(since, begun)}
    shown = [(t, min(far(look(p, room), o) for o in old)) for t, p in film.between(begun, until + HOLDS)][1:]
    first = None
    for n, (t, d) in enumerate(shown):
        if t > until: break
        rest = [e for u, e in shown[n:] if u < t + HOLDS]
        if d >= SEEN and min(rest) >= SEEN: first = t; break
    return first, max([d for t, d in shown if t <= until], default=0.0)


def shade(l): return f"{l['colour']} {l['level']}" if l.get("on") else "off"


def read(folder):
    whole = json.load(open(f"{folder}/cases.json")); film = Film(folder); rows = [json.loads(l) for l in gzip.open(f"{folder}/kept.jsonl.gz", "rt")]
    for case in whole["cases"]:
        out = dict(case)
        if "void" in case: yield out; continue
        call, end = case["call"], case["end"]; room = DAY if case["kind"] == "day" else RING
        sign = next((t for t, _, topic, _ in rows if topic in ("name/nearing", "name/rising") and call - 0.01 <= t < call + 3), None)
        if case.get("nobody"): sign = call + 0.55
        elif sign is None: out["void"] = "its name was never on the bus"; yield out; continue
        since = max(call - BEFORE, case["state"]); until = sign + WITHIN
        seen, most = new_look(film, since, call, until, room)
        out.update(sign=sign, seen=None if seen is None else seen - sign, most=most, window=new_look(film, since, call, until, WINDOW)[1])
        out["held"] = max((b - a for a, b in whole["held"] if a < until and b > call), default=0.0)
        shows = [(t, at, v.get("request")) for t, at, topic, v in rows if topic == "light/show"]
        whose = lambda r: "the person's own" if not r else f"{r['claim']['source']} {shade(r['light'])}"
        at = lambda t: next((r for u, _, r in reversed(shows) if u <= t), None)
        out["over"] = whose(at(call)); out["lift"] = next((f"{shade(r['light'])} at {t - sign:+.2f}" for t, _, r in shows if call <= t <= sign + 2 and r and r["claim"]["source"] == "expression-called"), None)
        # Back: as at rest in the person's light, which it had from 2 s after it was set (the last 9 s of it).
        rest = {look(p, RING) for _, p in film.between(case["set"] + 2, case["set"] + 11)}; own = {"on": case["light"][1] > 0, "colour": case["light"][0], "level": case["light"][1] or 3}
        marks = [t + (r["claim"]["until_us"] - a) / 1e6 for t, a, r in shows if r and call <= t < end and r["claim"]["source"] != "expression-called" and "feel" not in r["claim"]["source"]]
        due = max([case["quiet"], *[m for m in marks if m < end]]) + 5
        back = None; good = None
        for t, p in film.between(sign, end):
            drawn = next((v for u, _, topic, v in reversed(rows) if topic == "light/state" and u <= t), own)
            fits = min(far(look(p, RING), o) for o in rest) < SEEN and not (at(t) and at(t)["claim"]["source"] == "expression-called") and (at(t) is None or "feel" in at(t)["claim"]["source"]) and drawn == own
            if not fits: good = None
            elif good is None: good = t
        if good is not None and end - good >= 1: back = good
        out["back"] = None if back is None else back - sign; out["late"] = None if back is None else back - due
        out["right"] = (seen is None) if case.get("nobody") else seen is not None and back is not None and back <= due
        yield out


def main():
    all_ = []
    for folder in [a for a in sys.argv[1:] if a != "-v"]: all_ += [dict(c, lamp=folder.rstrip("/").split("/")[-1]) for c in read(folder)]
    for c in all_:
        if "-v" in sys.argv or c.get("void") or not c.get("right"):
            head = f"{c['lamp']}.{c['n']} {c['kind']:6} {c['before']:6} on {c['light'][0]} {c['light'][1]}" + "".join(f" {c[k]}" for k in ("mark", "act") if c.get(k))
            if c.get("void"): print(f"VOID  {head}: {c['void']}"); continue
            print(f"{'right' if c['right'] else 'MISS '} {head}: showing {c['over']}; lift {c['lift']}; seen {'-' if c['seen'] is None else format(c['seen'], '+.2f')} s, "
                  f"moved {c['most']:.0f} (by a window {c['window']:.0f}); back {'-' if c['back'] is None else format(c['back'], '.1f')} s, {'-' if c['late'] is None else format(-c['late'], '.1f')} s in time"
                  + (f"; the computer stood still {c['held'] * 1000:.0f} ms" if c['held'] else ""))
    for kind in dict.fromkeys(c["kind"] for c in all_):
        mine = [c for c in all_ if c["kind"] == kind and not c.get("void")]; seen = sorted(c["seen"] for c in mine if c["seen"] is not None); back = sorted(c["back"] for c in mine if c["back"] is not None)
        mid = lambda x: "-" if not x else f"{x[len(x) // 2]:.2f} / {x[-1]:.2f}"
        print(f"KIND {kind}: right {sum(c['right'] for c in mine)} of {len(mine)}, void {sum(c['kind'] == kind and bool(c.get('void')) for c in all_)}; seen {len(seen)}, middle / longest {mid(seen)}; "
              f"back {len(back)}, {mid(back)}; least moved {min((c['most'] for c in mine), default=0):.0f}, by a window under 8: {sum(c['window'] < SEEN for c in mine)}")


if __name__ == "__main__": main()
