#!/usr/bin/env python3
"""Which answers did the lamp say aloud to a line that is, in its last words, one to three words long? And what did the judge say of it, first and last?

    python3 -B scraps.py [--from HH:MM] [--to HH:MM] [--scrap CLOCK,...] [--asked CLOCK,...] [--unsure CLOCK,...] RUN...        RUN as slow.py reads it
    python3 -B scraps.py --test

It prints counts, clocks, codes and the ends of line ids: no word anybody said, no name.

**Row 6, bar for Wednesday 30 Dec, set by the PM before the first run: no answer aloud to a scrap.** A scrap asks nothing of the lamp: "okay" to a colleague. "Go on" and "louder" are as short and
are no scrap, and no rule here tells the two apart: whoever read or listened to the line says so, by its CLOCK as printed (HH:MM:SS, one second beside it is the same).
Each such answer is told with: how the judge settled it first and last (`name`: its name was heard and stands in the words; `sound`: heard as a sound alone, and the first words don't have it; `for_me`: by its words; `hand`, `press`, …; `shut`: not for the lamp), whether it was read again
and came out as other words, how long ago the lamp had last spoken, and whether it was the voice that last spoke to it. A typed line is left out, and so is a stop."""
import argparse
import bisect
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow
import taken_for_it
import unanswered

MOST_WORDS = 3


def how(body):
    why = (body["called"].get("why") or "open") if body["called"]["open"] else "shut"
    return "sound" if why == "name" and not body.get("name_confirmed") else why


def found(told):
    told, lines, _, _ = unanswered.read(told)
    words, spoke, starts = collections.defaultdict(list), [], {}
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("final") and (body.get("words") or body.get("again") in (None, "better")):
            words[body["line"]].append((at, body.get("again"), body.get("words") or ""))
        elif topic == "act/progress" and body["kind"] == "speech":
            if body["status"] == "started":
                starts[body["id"]] = at
            elif body["id"] in starts:
                del starts[body["id"]]
                spoke.append(at)
    spoke.sort()
    answered, out, last_voice = 0, [], None
    for name, line in sorted(lines.items(), key=lambda one: one[1]["final"] or 0):
        settled = [body for _, body in line["verdicts"] if body.get("settled")]
        if line["typed"] or not settled or not words[name] or settled[-1].get("kind") in ("stop", "pause"):
            continue
        before, opened = last_voice, any(body["called"]["open"] for body in settled)
        if opened and line["voice"] is not None:
            last_voice = line["voice"]
        if unanswered.own_end(line)[0] != "heard":
            continue
        answered += 1
        plain = [one for one in words[name] if one[1] != "better"]
        better = [one for one in words[name] if one[1] == "better"]
        last = (better or plain)[-1][2]
        if not 1 <= len(last.split()) <= MOST_WORDS:
            continue
        began = line["final"] - line["ms"]
        said = bisect.bisect_right(spoke, began) - 1
        out.append({"name": name, "at": line["final"], "first": len(plain[-1][2].split()) if plain else None, "last": len(last.split()),
                    "again": None if not better else "other words" if plain and taken_for_it.plain(plain[-1][2]) != taken_for_it.plain(last) else "same words",
                    "how": (how(settled[0]), how(settled[-1])), "judged": len(settled), "lamp_s": (began - spoke[said]) / 1000 if said >= 0 else None,
                    "same_voice": line["voice"] is not None and line["voice"] == before})
    return answered, out


def tell(told, given):
    answered, rows = found(told)
    missing = []
    for label, clocks in given.items():
        for clock in clocks:
            near = [one for one in rows if abs(taken_for_it.second(slow.clock(one["at"])) - taken_for_it.second(clock)) <= 1]
            for one in near:
                one["label"] = label
            if len(near) != 1:
                missing.append(f"{clock} ({len(near)})")
    groups = collections.Counter(one.get("label", "nobody has read it") for one in rows)
    out = [f"{answered} lines answered aloud; {len(rows)} of them are one to three words in their last reading: " + (", ".join(f"{label} {count}" for label, count in groups.most_common()) or "none")]
    if missing:
        out.append("clocks that aren't one line: " + ", ".join(missing))
    out += ["", "| the judge, first -> last | " + " | ".join(groups) + " |", "|---|" + "---:|" * len(groups)]
    ways = collections.Counter((one["how"], one.get("label", "nobody has read it")) for one in rows)
    for way in dict.fromkeys(way for (way, _), _ in ways.most_common()):
        out.append(f"| {way[0]} -> {way[1]} | " + " | ".join(str(ways[(way, label)]) for label in groups) + " |")
    out.append("")
    for one in rows:
        ago = "the lamp had said nothing" if one["lamp_s"] is None else f"{one['lamp_s']:.0f} s after the lamp's last word"
        out.append(f"  {slow.clock(one['at'])} …{one['name'][-6:]}  {one.get('label', '')}; {one['first']} -> {one['last']} words, read again: {one['again'] or 'no'}; "
                   f"judged {one['judged']} times, {one['how'][0]} -> {one['how'][1]}; {ago}; {'the voice of its last' if one['same_voice'] else 'another voice, or none'}")
    return out, rows


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--scrap", default="")
    asks.add_argument("--asked", default="")
    asks.add_argument("--unsure", default="")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    given = {label: [one for one in getattr(args, label).split(",") if one] for label in ("scrap", "asked", "unsure")}
    told = [row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends]
    print("\n".join(tell(told, given)[0]))


def test():
    base, told = 1_798_000_000_000, []

    def line(at, name, why, words, better=None, then=None, voice=1, answered=True, **more):
        row = lambda ms, topic, **body: told.append((base + at + ms, topic, body))
        called = lambda why: {"open": why is not None, **({"why": why} if why else {})}
        row(0, "hearing/line", line=name, final=True, words=words, sound={"for_ms": 500, "voice": voice}, **more)
        row(200, "call/verdict", line=name, settled=True, called=called(why))
        if better is not None:
            row(400, "hearing/line", line=name, final=True, again="better", words=better, sound={"for_ms": 500, "voice": voice})
            row(500, "call/verdict", line=name, settled=True, called=called(then))
        if answered:
            row(900, "mind/decision", id="d-" + name, cause="line", cause_id=name, acts=[], said=True)
            row(900, "act/progress", id="s-" + name, kind="speech", what="say", status="started", cause="d-" + name)
            row(1_900, "act/progress", id="s-" + name, kind="speech", what="say", status="done", cause="d-" + name)

    line(0, "long", "name", "secret words of four")
    line(10_000, "scrap", "for_me", "secret words, five of them", better="Secret.", then="for_me")
    line(20_000, "same", "for_me", "Secret on", better="secret on.", then="for_me", voice=2)
    line(30_000, "unsaid", "for_me", "secret", answered=False)
    line(40_000, "typed", "name", "secret", opened="typed")
    line(50_000, "once", "name", "secret two")
    out, rows = tell(told, {"scrap": [slow.clock(base + 10_000)], "asked": []})
    by, text = {one["name"]: one for one in rows}, "\n".join(out)
    assert list(by) == ["scrap", "same", "once"], by
    assert (by["scrap"]["first"], by["scrap"]["last"], by["scrap"]["again"], by["scrap"]["label"], by["scrap"]["lamp_s"], by["scrap"]["same_voice"]) == (5, 1, "other words", "scrap", 7.6, True), by["scrap"]
    assert by["same"]["again"] == "same words" and not by["same"]["same_voice"] and by["once"]["again"] is None and by["once"]["how"] == ("sound", "sound"), by
    assert "4 lines answered aloud; 3 of them" in out[0] and "ecret" not in text, text
    print("the test holds")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
