#!/usr/bin/env python3
"""An answer is begun at the pause, while it is still being asked whether they have finished. Where it can be used its first words are nearly there as the line is over. How often is it, and why not?

    head_start.py --journal FILE... [--from HH:MM] [--to HH:MM] RUN...        beside acts.py; RUN and FILE as there
    head_start.py --what-changed ...        the same, and of each answer thrown away for the room: what of the light, the stand and who is in view was otherwise, from the pause to the answer. By `world/state`
    head_start.py --better-words ...        the same, and of each answer thrown away for better words: how the two readings differ, in counts of words. Beside it those whose words differed and that were used all the same
    head_start.py --test

On the lists of 29 Dec the first words took 0.27 s, among people 1.06 (#13122). `acts.py` told of waits, "not to be heard" and "the same request", that are none: the model is asked beside both, and whichever comes first
goes on. So that time is the model's own, of answers that had no head start. This says how many those are, and what became of what was begun.

- `used`          what was begun at the pause is what they heard
- `never begun`   nothing in the journal of one
- anything else   thrown away, by the journal's own code

It prints counts, times, codes and the ends of line ids; no word anybody said."""
import argparse
import bisect
import collections
import contextlib
import difflib
import gzip
import io
import json
import os
import re
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import acts as A

S = A.S
USED = re.compile(r"pai-mind: line (\S+): its talk was begun beside the question, (\d+) ms ago")
AWAY = re.compile(r"pai-mind: line (\S+): the talk begun beside the question is thrown away: (\w+)")


def became(names):
    """By line, what became of the answer begun for it: the last word on it."""
    found = {}
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if one := USED.search(text):
                    found[one[1]] = "used"
                elif one := AWAY.search(text):
                    found[one[1]] = one[2]
    return found


def flat(value, name=""):
    """Every leaf of a part of the world by its path. No name of anybody is in the parts that are asked."""
    if isinstance(value, dict):
        return {path: leaf for key, more in value.items() for path, leaf in flat(more, f"{name}.{key}" if name else key).items()}
    return {name: json.dumps(value)} if value is not None else {}


def room(world):
    """Of the world what an answer begun is held against, that a reflex of the lamp's may change: codes and numbers alone."""
    its = world.get("self") or {}
    return {**flat({"light": its.get("light")}), **flat({"posture": its.get("posture")}),
            **flat({"in view": world.get("people_in_view"), "faces": ",".join(sorted(str((one.get("face") or {}).get("n")) for one in world.get("people") or []))})}


def changed(rows, every, what):
    """For each answer thrown away: the world as its last pause was told, beside the world as it was answered."""
    worlds = [(at, body) for at, topic, body in rows if topic == "world/state"]
    times = [at for at, _ in worlds]
    pauses = collections.defaultdict(list)
    for at, topic, body in rows:
        if topic == "hearing/line" and body.get("until_us") and not body.get("final") and not body.get("since_name"):
            pauses[body["line"]].append(at)
    print("\nwhat was otherwise, from its last pause to its answer (of fields that say since when, nothing):")
    for one in every:
        kind = what.get(one["line"], "never begun")
        if kind in ("used", "other_words"):
            continue
        told = pauses.get(one["line"], [])
        head = f"  {S.clock(one['at'])} {one['line'][-14:]} {kind}, {len(told)} pauses with words"
        if not told or not worlds:
            print(head)
            continue
        spoke = next((at for at, topic, body in rows if topic == "call/verdict" and body.get("line") == one["line"] and body.get("settled") and (body.get("called") or {}).get("open")), one["at"])
        was, now = (room(worlds[max(bisect.bisect_right(times, at) - 1, 0)][1]) for at in (told[-1], spoke))
        other = [f"{key}: {was.get(key, 'none')} -> {now.get(key, 'none')}" for key in sorted({*was, *now}) if was.get(key) != now.get(key) and "since" not in key and not key.endswith("_us")]
        print(f"{head}, {(spoke - told[-1]) / 1000:.1f} s: " + ("; ".join(other) or "nothing of these"))
        # Something that came and went between the two: every change from its first pause until the answer was asked for aloud.
        last, course = None, []
        for at, world in worlds[max(bisect.bisect_right(times, told[0]) - 1, 0):bisect.bisect_right(times, max(spoke, one["at"]) + 1_500)]:
            its = {key: value for key, value in room(world).items() if "since" not in key and not key.endswith("_us") and not key.endswith("share")}
            if last is not None and its != last:
                course.append(f"{(at - told[0]) / 1000:+.1f} " + ", ".join(f"{key} {last.get(key, 'none')} -> {its.get(key, 'none')}" for key in sorted({*last, *its}) if last.get(key) != its.get(key)))
            last = its
        print("      from its first pause on: " + ("; ".join(course[:12]) or "no change in the record"))


def bare(words):
    """Its words by their letters, without how the lamp was called at the beginning."""
    said = [kept for word in (words or "").split() if (kept := re.sub(r"[^\w]", "", word.lower()))]
    called = next((n for n, word in enumerate(said[:3]) if difflib.SequenceMatcher(None, word, "lamp").ratio() >= 0.7), None)
    return said if called is None else said[called + 1:], called is not None


def apart(first, better):
    """How two readings of one line differ: a class, and the counts behind it. Never a word."""
    (one, by_name), (other, named) = bare(first), bare(better)
    if one == other:
        return ("the same but for how it was called" if by_name != named or (first or "").lower().split()[:2] != (better or "").lower().split()[:2] else "the same but for marks"), len(one), len(other), 0
    if not other:
        return "nothing left but its name, or nothing", len(one), len(other), len(one)
    same = sum(block.size for block in difflib.SequenceMatcher(None, one, other, autojunk=False).get_matching_blocks())
    odd = max(len(one), len(other)) - same
    figures = lambda words: [word for word in words if any(letter.isdigit() for letter in word)]
    if figures(one) != figures(other):
        return "a figure is another", len(one), len(other), odd
    if len(other) > len(one) and other[:len(one)] == one or len(one) > len(other) and one[:len(other)] == other:
        return "one goes on where the other ends", len(one), len(other), odd
    return ("one word is another" if odd == 1 else "two or three are" if odd <= 3 else "more than three are"), len(one), len(other), odd


def better_words(rows, every, what):
    said, over = collections.defaultdict(list), {}
    for at, topic, body in rows:
        if topic == "hearing/line" and body.get("words") and not body.get("since_name"):
            said[body["line"]].append((at, body["words"], bool(body.get("final")), body.get("again")))
    kinds, lines = collections.defaultdict(collections.Counter), []
    for one in every:
        kind = what.get(one["line"], "never begun")
        if kind not in ("used", "other_words") or not said[one["line"]]:
            continue
        told = said[one["line"]]
        before = [words for _, words, final, again in told if not final and again != "better"]
        last = next((words for _, words, _, again in reversed(told) if again == "better"), told[-1][1])
        if not before or before[-1] == last:
            kinds["the two readings I have are alike, or there is one alone"][kind] += 1
            continue
        how, first, better, odd = apart(before[-1], last)
        kinds[how][kind] += 1
        lines.append(f"  {S.clock(one['at'])} {one['line'][-14:]} {kind}: {how}; {first} words, then {better}, {odd} otherwise")
    print("\n| how the better words differ from those at its last pause, its call left out | begun anew | used all the same |\n|---|---:|---:|")
    for how, some in sorted(kinds.items(), key=lambda one: -sum(one[1].values())):
        print(f"| {how} | {some['other_words']} | {some['used']} |")
    print("\n".join(["", *lines]))


def lay_out(every, lines, what):
    kinds = collections.defaultdict(list)
    for one in every:
        first = lines[one["line"]][0]
        if first is not None:
            kinds[what.get(one["line"], "never begun")].append((first, one["all"], one["line"], one["at"]))
    print(f"| what was begun at the pause | answers | first words after it began to answer, ms, the middle | nine in ten | the whole wait, s, the middle | over 4 s |\n|---|---:|---:|---:|---:|---:|")
    for kind, some in sorted(kinds.items(), key=lambda one: -len(one[1])):
        first, whole = [one[0] for one in some], [one[1] for one in some]
        print(f"| {kind} | {len(some)} | {S.middle(first):.0f} | {S.middle(first, 0.9):.0f} | {S.middle(whole) / 1000:.1f} | {sum(ms > S.SLOW_MS for ms in whole)} |")
    print()
    for kind, some in sorted(kinds.items(), key=lambda one: -len(one[1])):
        if kind != "used":
            print(f"{kind}: " + ", ".join(f"{S.clock(at)} {line[-14:]}" for *_, line, at in some[:40]))


def main():
    asks = argparse.ArgumentParser()
    asks.add_argument("--what-changed", action="store_true")
    asks.add_argument("--better-words", action="store_true")
    asks.add_argument("--journal", action="append", default=[])
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    if args.what_changed:
        S.WANTED += ("world/state",)
    rows = [row for run in args.runs for row in S.rows(run) if args.begins <= S.clock(row[0])[:5] < args.ends]
    lines, _ = A.told(args.journal)
    every = [one for one in S.answers(rows, *S.journal(args.journal)) if one["line"] in lines]
    print(f"{len(every)} answers said aloud with their journal\n")
    what = became(args.journal)
    lay_out(every, lines, what)
    if args.better_words:
        better_words(sorted(rows, key=lambda row: row[0]), every, what)
    if args.what_changed:
        changed(sorted(rows, key=lambda row: row[0]), every, what)


def test():
    with tempfile.NamedTemporaryFile("w", suffix=".log") as file:
        file.write("1.0 lamp pai-mind[1]: pai-mind: line a-1: the talk begun beside the question is thrown away: other_words\n"
                   "2.0 lamp pai-mind[1]: pai-mind: line a-2: the talk begun beside the question is thrown away: something_said\n"
                   "2.5 lamp pai-mind[1]: pai-mind: line a-2: its talk was begun beside the question, 610 ms ago\n")
        file.flush()
        what = became([file.name])
    assert what == {"a-1": "other_words", "a-2": "used"}, what
    every = [{"line": f"a-{n}", "all": 1000 * n, "at": 1_798_000_000_000} for n in (1, 2, 3, 5)]
    shown = io.StringIO()
    with contextlib.redirect_stdout(shown):
        lay_out(every, {"a-1": (900, []), "a-2": (60, []), "a-3": (700, []), "a-5": (None, [])}, what)
    assert "| used | 1 | 60 | 60 | 2.0 | 0 |" in shown.getvalue() and "never begun: " in shown.getvalue() and "a-5" not in shown.getvalue(), shown.getvalue()
    base = 1_798_000_000_000
    world = lambda colour, stand: {"self": {"light": {"colour": colour, "since_us": 5}, "posture": {"stand": stand}}, "people_in_view": 1, "people": [{"face": {"n": 3}}]}
    rows = [(base, "world/state", world("dim", "folded")), (base + 100, "hearing/line", {"line": "a-3", "until_us": 7}), (base + 200, "world/state", world("listening", "rising")),
            (base + 900, "call/verdict", {"line": "a-3", "settled": True, "called": {"open": True}})]
    shown = io.StringIO()
    with contextlib.redirect_stdout(shown):
        changed(rows, [{"line": "a-3", "at": base + 1_000}], {"a-3": "the_light"})
    assert 'from its first pause on: +0.1 light.colour "dim" -> "listening", posture.stand "folded" -> "rising"' in shown.getvalue(), shown.getvalue()
    assert 'the_light, 1 pauses with words, 0.8 s: light.colour: "dim" -> "listening"; posture.stand: "folded" -> "rising"' in shown.getvalue(), shown.getvalue()
    for first, better, how in (("Hey, Lam. What time is it?", "Hey Lamp, what time is it", "the same but for how it was called"), ("Set a timer for 5 minutes.", "Set a timer for 15 minutes.", "a figure is another"),
                               ("Lamp, turn it on", "Lamp, turn it on in the kitchen", "one goes on where the other ends"), ("What's a mood?", "What's the mood?", "one word is another"), ("Hey Lamp.", "Hey, Lamp!", "the same but for how it was called"),
                               ("lamp good morning", "Lamp.", "nothing left but its name, or nothing")):
        assert apart(first, better)[0] == how, (first, better, apart(first, better))
    line = lambda at, words, **body: (base + at, "hearing/line", {"line": "a-1", "words": words, **body})
    shown = io.StringIO()
    with contextlib.redirect_stdout(shown):
        better_words([line(0, "secret one"), line(5, "secret two", final=True), line(9, "secret two three", final=True, again="better")], [{"line": "a-1", "at": base}], {"a-1": "other_words"})
    assert "other_words: two or three are; 2 words, then 3, 2 otherwise" in shown.getvalue() and "secret" not in shown.getvalue(), shown.getvalue()
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
