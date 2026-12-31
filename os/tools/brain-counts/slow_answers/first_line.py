#!/usr/bin/env python3
"""A line for the lamp that hasn't got its name, and no talk before it, waits longest: of 52 in the night of 30 December 29 took over 4 s, 3.8 s in the middle with nobody else talking, where a line with the name takes 2.4 (Mood 2's `among.py`).
Which of the parts is it?

    python3 -B first_line.py BUS...      the topics of `among.py` beside this file; no model, no word printed
    python3 -B first_line.py --test

The parts are `among.py`'s. Beside each other the lines by their name and the first lines without it, only those in which nobody else talked: there the difference is the lamp's own. Then: what if that one part were in the first lines never longer than
its middle in the lines with the name?
**Bar, set before any run:** a part that would alone bring the first lines' middle down by half a second and more is a piece for whoever has it. None does: they're several small ones, and nothing is built. Under 20 first lines with nobody talking: no
verdict."""
import os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import among, slow

NAME, FIRST = "by its name, or a hand", "by the words, a first line"
WHOSE = {"line over": "`pai-mind`, \"have they finished?\", asked behind \"is it for me?\"", "read again": "the ear", "for it?": "`pai-mind`", "read again, waited": "the ear: the better reading, begun only once the line is the lamp's",
         "words": "`pai-mind` and the talk", "voice": "`pai-speak`", "first act": "`pai-act`", "acts": "`pai-act`"}


def report(said, out=print):
    alone = {how: [one for one in said if one["how"] == how and not one["among"] and not one["back"]] for how in (NAME, FIRST)}
    called, first = alone[NAME], alone[FIRST]
    if not called or not first:
        return out(f"{len(called)} lines with the name, {len(first)} first lines without it: NOTHING TO COMPARE")
    middle = lambda some: slow.middle(some) / 1000
    whole = middle([one["all"] for one in first])
    out(f"nobody else talking: {len(called)} lines with the name, the middle {middle([one['all'] for one in called]):.2f} s; {len(first)} first lines without it, {whole:.2f} s\n")
    out("| part | with the name: middle, mean, s | first line: middle, mean, s | first lines' middle, were it as with the name | over 4 s then, of now "
        f"{sum(one['all'] > slow.SLOW_MS for one in first)} | whose |\n|---|---:|---:|---:|---:|---|")
    pieces = []
    for part in among.PARTS:
        usual = slow.middle([one[part] for one in called])
        left = [one["all"] - max(0, one[part] - usual) for one in first]
        mean = lambda some: sum(one[part] for one in some) / len(some) / 1000
        out(f"| {part} | {usual / 1000:.2f} · {mean(called):.2f} | {middle([one[part] for one in first]):.2f} · {mean(first):.2f} | {middle(left):.2f} | {sum(ms > slow.SLOW_MS for ms in left)} | {WHOSE.get(part, '')} |")
        pieces += [part] * (whole - middle(left) >= 0.5)
    if len(first) < 20:
        return out(f"\n**under 20 first lines: no verdict ({len(first)})**")
    out("\n**" + (f"a piece by itself: {', '.join(pieces)}" if pieces else "several small ones: nothing is built for one of them") + "**")


def test():
    answer = lambda how, among_=False, **parts: {"how": how, "among": among_, "back": False, **{part: parts.get(part.replace(" ", "_").replace(",", "").replace("?", ""), 0) for part in among.PARTS}}
    sums = lambda one: {**one, "all": sum(one[part] for part in among.PARTS)}
    called = [sums(answer(NAME, line_over=1_000, words=600, voice=500))] * 30
    late = [sums(answer(FIRST, line_over=1_300, read_again_waited=1_400, words=700, voice=500))] * 25
    said = []
    report([*called, *late, sums(answer(FIRST, True, line_over=60_000))], said.append)
    assert "30 lines with the name, the middle 2.10 s; 25 first lines without it, 3.90 s" in said[0], said[0]
    assert said[-1] == "\n**a piece by itself: read again, waited**", said
    assert any(row.startswith("| read again, waited | 0.00 · 0.00 | 1.40 · 1.40 | 2.50 | 0 |") for row in said), said
    said.clear()
    report([*called, *[sums(answer(FIRST, line_over=1_300, for_it=300, words=900, voice=500))] * 25], said.append)
    assert "several small ones" in said[-1], said[-1]
    report([*called, *late[:3]], said.append)
    assert "no verdict (3)" in said[-1]
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if not sys.argv[1:]:
        sys.exit(__doc__)
    told = [row for run in sys.argv[1:] for row in slow.rows(run)]
    print("\n".join(slow.missing(told, slow.WANTED)))
    report(among.lay_out(told)[0])


if __name__ == "__main__":
    main()
