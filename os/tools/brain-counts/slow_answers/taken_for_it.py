#!/usr/bin/env python3
"""Lines the judge took as said to the lamp by their words: what have those in common that weren't?

    python3 -B taken_for_it.py [--from HH:MM] [--to HH:MM] [--right CLOCK,...] [--wrong CLOCK,...] [--unsure CLOCK,...] RUN...        RUN as slow.py reads it
    python3 -B taken_for_it.py --test

It prints counts, clocks, codes and the ends of line ids: no word anybody said, no name, no place.

Looked at is every line whose first settled verdict opened it with `for_me`: no name was heard in it, the judge took it by its words. A CLOCK is HH:MM:SS as this script
prints it, from whoever listened to the line; one second beside it is still the same. Without clocks there are two groups, the ones it took back itself and the ones it kept.
Beside each group stand the lines settled as not for the lamp: a sign that those have as often tells nothing.

The bar, set before the first run: a sign is what the wrong ones have in common where at least 8 in 10 of them have it, and at most 1 in 4 of the right ones."""
import argparse
import bisect
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow
import unanswered

NEAR_MS, TALK_MS = 10_000, 60_000
SIGNS = (
    ("the lamp had spoken within 10 s before it", lambda one: one["lamp_s"] is not None and one["lamp_s"] <= NEAR_MS / 1000),
    ("no line was the lamp's in the minute before", lambda one: not one["ours"]),
    ("others had spoken within 10 s before it", lambda one: one["others_near"] > 0),
    ("three lines of others or more in the minute before", lambda one: one["others"] >= 3),
    ("a line without a word in the minute before", lambda one: one["empty"] > 0),
    ("one to three words", lambda one: one["words"] <= 3),
    ("under a second of speech", lambda one: one["ms"] < 1_000),
    ("fewer than 1.5 words a second", lambda one: one["ms"] and one["words"] * 1_000 / one["ms"] < 1.5),
    ("the quick reader heard it", lambda one: one["by"] == "parakeet"),
    ("read again, other words", lambda one: one["again"] == "other words"),
    ("read again, the same words", lambda one: one["again"] == "same words"),
    ("read again, no words", lambda one: one["again"] == "no words"),
    ("its voice has no number", lambda one: one["voice"] is None),
    ("the voice that last spoke to the lamp", lambda one: one["same_voice"]),
    ("somebody was turned to the lamp", lambda one: one["faced"]),
    ("nobody in view", lambda one: one["view"] == 0),
    ("the eyes saw who said it", lambda one: one["seen"]),
    ("the ears under 90 of 100 that it's a person", lambda one: one["sure"] is not None and one["sure"] < 90),
)


def plain(words):
    return "".join(letter for letter in (words or "").casefold() if letter.isalnum())


def facts(told):
    told, lines, views, _ = unanswered.read(told)
    spoke, detail, starts = [], {}, {}
    for at, topic, body in told:
        if topic == "act/progress" and body["kind"] == "speech":
            if body["status"] == "started":
                starts[body["id"]] = at
            elif body["id"] in starts:
                spoke.append((starts.pop(body["id"]), at))
        elif topic == "hearing/line" and body.get("final") and body.get("opened") != "typed":
            sound = body.get("sound") or {}
            one = detail.setdefault(body["line"], {"at": at, "began": None, "first": body.get("words"), "last": None, "how": None, "by": sound.get("heard_by"), "sure": body.get("person_sure"), "seen": bool(body.get("who") or body.get("face"))})
            if body.get("again") in ("better", "none", "not_read"):
                one["last"], one["how"] = body.get("words"), body["again"]
    spoke += [(at, at) for at in starts.values()]
    spoke.sort()
    ends_ = sorted(end for _, end in spoke)
    finals = sorted((one["at"], name) for name, one in detail.items())
    clocks = [at for at, _ in finals]
    seen_at = [at for at, _ in views]
    out = []
    for at, name in finals:
        line, one = lines[name], detail[name]
        settled = [(when, body) for when, body in line["verdicts"] if body.get("settled")]
        if line["typed"] or not settled or not (one["first"] or one["last"]) or settled[0][1].get("kind") in ("stop", "pause"):
            continue
        called = settled[0][1]["called"]
        if called["open"] and called.get("why") != "for_me":
            continue
        began = at - line["ms"]
        before = [other for _, other in finals[bisect.bisect_left(clocks, at - TALK_MS):bisect.bisect_left(clocks, at)] if other != name]
        opened = lambda other: any(body.get("settled") and body["called"]["open"] for _, body in lines[other]["verdicts"])
        ours, others = [other for other in before if opened(other)], [other for other in before if not opened(other)]
        last = next((other for _, other in reversed(finals[:bisect.bisect_left(clocks, at)]) if opened(other)), None)
        said = bisect.bisect_right(ends_, at) - 1
        view = bisect.bisect_right(seen_at, began) - 1
        again = {None: None, "not_read": "not read", "none": "no words"}.get(one["how"], "same words" if plain(one["first"]) == plain(one["last"]) else "other words")
        decided = [body.get("quiet") for _, body in sorted(line["decisions"], key=lambda row: row[0])]
        back = called["open"] and (not settled[-1][1]["called"]["open"] or bool(decided) and decided[-1] in ("no_words", "to_others"))
        out.append({"name": name, "at": settled[0][0], "group": ("taken back" if back else "kept") if called["open"] else "let go", "end": unanswered.own_end(line)[0],
                    "over": any(start < at and end > began for start, end in spoke), "lamp_s": (max(0, began - ends_[said]) / 1000) if said >= 0 else None,
                    "ours": len(ours), "others": len(others), "others_near": sum(began - detail[other]["at"] <= NEAR_MS for other in others), "empty": sum(not detail[other]["first"] for other in before),
                    "words": len((one["first"] or one["last"]).split()), "ms": line["ms"], "by": one["by"], "again": again, "voice": line["voice"], "same_voice": last is not None and line["voice"] is not None and lines[last]["voice"] == line["voice"],
                    "faced": line["faced"], "view": views[view][1] if view >= 0 else None, "seen": one["seen"], "sure": one["sure"], "waited": settled[0][0] - at})
    return out


def second(clock):
    hour, minute, sec = clock.split(":")
    return int(hour) * 3600 + int(minute) * 60 + int(float(sec))


def tell(told, given):
    rows = facts(told)
    taken, left = [one for one in rows if one["group"] != "let go"], [one for one in rows if one["group"] == "let go"]
    missing = []
    for label, clocks in given.items():
        for clock in clocks:
            near = [one for one in taken if abs(second(slow.clock(one["at"])) - second(clock)) <= 1]
            for one in near:
                one["label"] = label
            if len(near) != 1:
                missing.append(f"{clock} ({len(near)} lines)")
    groups = [(label, [one for one in taken if one.get("label") == label]) for label in given if given[label]]
    groups += [(f"{label}, not listened to" if groups else label, [one for one in taken if one["group"] == label and "label" not in one]) for label in ("taken back", "kept")]
    groups = [(label, some) for label, some in groups if some]
    out = [f"{len(taken)} lines the judge took for the lamp by their words, {len(left)} it let go", ""]
    if missing:
        out += ["clocks that aren't one line: " + ", ".join(missing), ""]
    out += ["| sign | " + " | ".join(f"{label} ({len(some)})" for label, some in groups) + f" | let go ({len(left)}) |", "|---|" + "---:|" * (len(groups) + 1)]
    by = dict(groups)
    for what, has in SIGNS:
        counts = [sum(bool(has(one)) for one in some) for _, some in groups]
        share = f"{100 * sum(bool(has(one)) for one in left) / len(left):.0f} in 100" if left else "-"
        wrong, right = by.get("wrong", []), by.get("right", [])
        bar = wrong and right and sum(bool(has(one)) for one in wrong) >= 0.8 * len(wrong) and sum(bool(has(one)) for one in right) <= 0.25 * len(right)
        out.append(f"| {'**' + what + '**' if bar else what} | " + " | ".join(map(str, counts)) + f" | {share} |")
    out += ["", "each one it took:"]
    for one in taken:
        lamp = "over the lamp's own voice" if one["over"] else f"{one['lamp_s']:.0f} s after the lamp's last word" if one["lamp_s"] is not None else "the lamp had said nothing"
        out.append(f"  {slow.clock(one['at'])}  {one.get('label', one['group'])}, {one['end']}; {one['words']} words in {one['ms'] / 1000:.1f} s by {one['by']}, read again: {one['again']}; {lamp}; in the minute before {one['ours']} for it, {one['others']} not, {one['empty']} without a word; "
                   f"voice {'none' if one['voice'] is None else 'the one of its last' if one['same_voice'] else 'another'}, {'turned to it' if one['faced'] else 'not turned'}, {one['view']} in view; ears {one['sure']}; judged after {one['waited'] / 1000:.1f} s   {one['name'][-14:]}")
    hours = collections.Counter(slow.clock(one["at"])[:2] for one in taken)
    out += ["", "by the hour: " + ", ".join(f"{hour}h {count}" for hour, count in sorted(hours.items()))]
    return out, rows


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    for label in ("right", "wrong", "unsure"):
        asks.add_argument(f"--{label}", default="")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    given = {label: [one for one in getattr(args, label).split(",") if one] for label in ("wrong", "unsure", "right")}
    told = [row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends]
    print("\n".join(tell(told, given)[0]))


def test():
    base, told = 1_798_000_000_000, []
    row = lambda at, topic, **body: told.append((base + at, topic, body))

    def line(at, name, why, words="secret words", voice=None, ms=900, by="parakeet", better=None, **more):
        row(at, "hearing/line", line=name, final=True, words=words, sound={"for_ms": ms, "voice": voice, "heard_by": by}, **more)
        row(at + 200, "call/verdict", line=name, settled=True, called={"open": why is not None, **({"why": why} if why else {})})
        if better is not None:
            row(at + 700, "hearing/line", line=name, final=True, again="better", words=better, sound={"for_ms": ms, "voice": voice, "heard_by": by})

    row(0, "world/state", people_in_view=2)
    line(1_000, "named", "name", voice=4)
    row(2_000, "act/progress", id="s", kind="speech", what="say", status="started", cause="d-named")
    row(4_000, "act/progress", id="s", kind="speech", what="say", status="done", cause="d-named")
    line(7_000, "answers", "for_me", voice=4, by="nova", person_sure=99, faced=True)
    line(100_000, "talk", None, words=None), line(101_000, "talk 2", None), line(102_000, "talk 3", None), line(103_000, "talk 4", None)
    line(105_000, "scrap", "for_me", words="Okay.", better="Secret other words.", voice=9)
    row(106_000, "mind/decision", id="d", cause="line", cause_id="scrap", acts=[], said=False, quiet="no_words")
    line(300_000, "same", "for_me", words="Thank you.", better="thank you")
    row(300_900, "call/verdict", line="same", settled=True, called={"open": False}, again="had")
    line(400_000, "a stop", None)
    told[-1][2]["kind"] = "stop"
    out, rows = tell(told, {"wrong": [slow.clock(base + 105_200)], "unsure": [], "right": [slow.clock(base + 7_200)]})
    by, text = {one["name"]: one for one in rows}, "\n".join(out)
    assert {name: one["group"] for name, one in by.items()} == {"answers": "kept", "talk 2": "let go", "talk 3": "let go", "talk 4": "let go", "scrap": "taken back", "same": "taken back"}, by
    assert by["answers"]["same_voice"] and by["answers"]["lamp_s"] == 2.1 and by["answers"]["ours"] == 1 and by["answers"]["view"] == 2 and not by["answers"]["over"], by["answers"]
    assert (by["scrap"]["others"], by["scrap"]["others_near"], by["scrap"]["empty"], by["scrap"]["again"], by["same"]["again"]) == (4, 4, 1, "other words", "same words"), by["scrap"]
    assert "3 lines the judge took for the lamp by their words, 3 it let go" in text and "| **three lines of others or more in the minute before** | 1 | 0 | 0 | 33 in 100 |" in text and "aren't one line" not in text, text
    assert "secret" not in text.casefold() and "okay" not in text.casefold(), text
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
