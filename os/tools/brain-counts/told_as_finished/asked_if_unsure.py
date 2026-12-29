#!/usr/bin/env python3
"""Others talk, and the ear isn't sure it heard the lamp's name. Were "whose words are these?" asked there too, how often would that be, and how much of it for nothing?

    python3 -B -I asked_if_unsure.py --bus BUS... [--from HH:MM] [--to HH:MM]      BUS as changed.py; no model, no word printed
    python3 -B -I asked_if_unsure.py --test

Today a hearing under 0.9 (`NameHeard::ITS_NAME`) asks nothing: beside others all nine calls over it were asked about and none of fifteen under it (hear-m2 on #13165, 30 Dec).
Counted is each hearing of the name (`name/heard`, its last and surest word) that lies in a line somebody had been speaking in before it, by more than the half second "Hey" may take: where
a sure one is asked about today. For each, by how sure it was:
- how many an hour, and in how many lines, as a line is asked about for its first call only;
- whom its line was settled as said to in the end: with "lamp" in the words and without, called or not. **Not called and no "lamp" in it is where a question could only make a wrong call**; it's
  the most there could be, for the model may say "nobody called" each time. Called already is where it could only have been quicker.
- for how long the line went on behind the name: that long the words are asked about again and again.
A hearing that opens its line is told apart: nobody is asked there today either, and `ends_where_they_were_done` goes by a sure one alone.
It can't say what the model would answer. Set before the run, 0.6 to 0.9 without the sure ones, over the day among people: more than 12 lines an hour, and it isn't worth a count of our Qwen."""
import argparse, collections, datetime, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("name/heard", "hearing/line", "call/verdict")
HEY_US, OPENS_US = 500_000, 1_500_000      # NameHeard::SAID_BEFORE_US and ::BEFORE_US
BANDS = ((0.9, "0.9 and more, asked today"), (0.8, "0.8 to 0.9"), (0.6, "0.6 to 0.8"))
LAMP = re.compile(r"\blamp\b", re.I)


def lay_out(bus):
    hearings, lines, hours, before = {}, {}, 0.0, None
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        hours += (at - before) / 3_600_000 if before is not None and at - before <= 60_000 else 0
        before = at
        if topic == "name/heard" and body.get("hearing"):
            one = hearings.setdefault(body["hearing"], {"at": at, "score": 0.0})
            one["score"] = max(one["score"], body.get("score") or 0.0)
        elif topic == "hearing/line" and body.get("line") and body.get("start_us"):
            one = lines.setdefault(body["line"], {"start": body["start_us"], "end": 0, "at": at, "words": "", "called": None, "over": False})
            one["start"] = min(one["start"], body["start_us"])
            if body.get("final"):
                one.update(end=max(one["end"], body["start_us"] + ((body.get("sound") or {}).get("for_ms") or 0) * 1000), words=body.get("words") or one["words"], over=True)
        elif topic == "call/verdict" and body.get("settled") and body.get("line") in lines:
            lines[body["line"]]["called"] = bool((body.get("called") or {}).get("open"))
    over = sorted((one for one in lines.values() if one["over"]), key=lambda one: one["start"])
    out, lost = [], 0
    for first_us, one in sorted(hearings.items()):
        band = next((name for bar, name in BANDS if one["score"] >= bar), None)
        if band is None:
            continue
        # The machine's clock begins anew with it: a line of about the same moment of the record, too.
        its = [line for line in over if line["start"] - OPENS_US <= first_us <= max(line["end"], line["start"]) and abs(line["at"] - one["at"]) < 300_000]
        if not its:
            lost += 1
            continue
        line = its[-1]
        out.append({"band": band, "line": id(line), "opens": line["start"] >= first_us - HEY_US, "lamp": bool(LAMP.search(line["words"])), "called": bool(line["called"]), "on": max(0, line["end"] - first_us) / 1e6})
    return out, hours, lost


def tell(some, hours, lost):
    out = [f"{len(some)} hearings of the name at 0.6 and more in a line, {lost} in none; {hours:.2f} h recorded", "",
           "| others had spoken before it | hearings | lines | lines an hour | \"lamp\" read, called | read, not called | not read, called | **not read, not called** | on behind it, s: middle · longest |", "|---|---:|---:|---:|---:|---:|---:|---:|---:|"]

    def row(name, its):
        first = {}
        for one in its:
            first.setdefault(one["line"], one)
        one_each = list(first.values())
        count = lambda lamp, called: sum(one["lamp"] is lamp and one["called"] is called for one in one_each)
        on = sorted(one["on"] for one in one_each) or [0]
        return (f"| {name} | {len(its)} | {len(one_each)} | {len(one_each) / hours if hours else 0:.1f} | {count(True, True)} | {count(True, False)} | {count(False, True)} | {count(False, False)} | {on[len(on) // 2]:.1f} · {on[-1]:.1f} |"), len(one_each)
    beside = [one for one in some if not one["opens"]]
    asked = {one["line"] for one in beside if one["band"] == BANDS[0][1]}
    out += [row(name, [one for one in beside if one["band"] == name])[0] for _, name in BANDS]
    new, lines = row("**0.6 to 0.9, in a line with no sure one: new**", [one for one in beside if one["band"] != BANDS[0][1] and one["line"] not in asked])
    out.append(new)
    rate = lines / hours if hours else 0
    out += ["", f"{rate:.1f} lines an hour more: " + ("MORE THAN 12, it isn't worth a count" if rate > 12 else "at most 12, so our Qwen may be asked what it says of them"), "", "| it opens its line | hearings | \"lamp\" read | called |", "|---|---:|---:|---:|"]
    for _, name in BANDS:
        its = [one for one in some if one["opens"] and one["band"] == name]
        out.append(f"| {name} | {len(its)} | {sum(one['lamp'] for one in its)} | {sum(one['called'] for one in its)} |")
    return "\n".join(out)


def test():
    base = 1_798_000_000_000
    name = lambda ms, first, score, **more: (base + ms, "name/heard", {"hearing": first * 1000, "score": score, "ago_ms": 0, **more})
    line = lambda ms, who, start, long, words: (base + ms, "hearing/line", {"line": who, "start_us": start * 1000, "final": True, "words": words, "sound": {"for_ms": long}})
    says = lambda ms, who, called: (base + ms, "call/verdict", {"line": who, "settled": True, "called": {"open": called}})
    bus = [name(3000, 3000, 0.5, rising=True), name(3300, 3000, 0.7), line(9000, "a", 1000, 8000, "secret film"), says(9100, "a", False),
           name(13_000, 13_000, 0.95), name(15_000, 15_000, 0.65), line(19_000, "b", 11_000, 8000, "secret Hey Lamp now"), says(19_100, "b", True),
           name(21_100, 21_100, 0.85), line(24_000, "c", 21_000, 3000, "Hey Lamp"), says(24_100, "c", True), name(33_000, 33_000, 0.85), line(39_000, "d", 31_000, 8000, None), says(39_100, "d", False),
           name(50_000, 50_000, 0.8), name(60_000, 60_000, 0.3)]
    bus += [(base + ms, "call/verdict", {}) for ms in range(0, 3_600_001, 30_000)]
    some, hours, lost = lay_out(bus)
    assert [(one["band"][:3], one["opens"], one["lamp"], one["called"]) for one in some] == [("0.6", False, False, False), ("0.9", False, True, True), ("0.6", False, True, True), ("0.8", True, True, True), ("0.8", False, False, False)] and lost == 1, (some, lost)
    text = tell(some, hours, lost)
    assert "in a line with no sure one: new** | 2 | 2 | 2.0 | 0 | 0 | 0 | 2 | 6.0 · 6.0 |" in text and "| 0.8 to 0.9 | 1 | 1 | 1 |" in text and "secret" not in text and "at most 12" in text, text
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--bus", nargs="+", default=[])
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.bus:
        asks.error("the bus of the hours to count")
    changed.WANTED = TOPICS
    inside = lambda row: args.begins <= datetime.datetime.fromtimestamp(row[0] / 1000, ZONE).strftime("%H:%M") < args.ends
    bus = [row for run in args.bus for row in changed.rows(run) if inside(row)]
    seen = collections.Counter(topic for _, topic, _ in bus)
    print("read: " + ", ".join(f"{topic} {seen[topic]}" for topic in TOPICS))
    if not all(seen[topic] for topic in TOPICS):
        sys.exit("**NO RESULT:** one of the topics isn't in the record")
    print(tell(*lay_out(bus)))


if __name__ == "__main__":
    main()
