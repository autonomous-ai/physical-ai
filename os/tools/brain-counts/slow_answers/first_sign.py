#!/usr/bin/env python3
"""Somebody asks it to do something. How long until they see or hear that it's coming, and is it a word or the act itself? "A friend says yes and then gets up" (PM on #13196, D3, 30 Dec).

    python3 -B first_sign.py [--from HH:MM] [--to HH:MM] [--lines FILE] RUN...        RUN and FILE as among.py reads them; the record alone is enough
    python3 -B first_sign.py --test

Of each line for the lamp whose answer began an act (a move, a pose, a light, a skill; its words are none, nor is an act that its own words are marked with): from their last sound to its first sound, and to the first act.
Three real people waited 12 to 30 s on 29 December because the act came before any word (print 2019). Since then a move's words stand in its call; no lamp has had that yet.
Set before any run, for a build that has it (`d502bbf045`) beside one that hasn't, the same lists on both, at least ten such lines on each: a first sign, word or act, within 4 s in nine of ten, and no line in which the act was begun 4 s and more before the first word.
Its last act of an answer that ends with no word at all counts as the sign and stands apart. It prints counts, clocks, seconds, the kind of the act and the ends of line ids: no word anybody said."""
import argparse
import collections
import sys

import among
import slow

SIGN_S, APART_S, ENOUGH = 4.0, 4.0, 10


def signs(told):
    """For each such line: its end, its first sound and its first act, in ms behind the end; None where there was none."""
    told = sorted(told, key=lambda one: one[0])
    ends, starts, decided, opened, acts = {}, {}, {}, set(), collections.defaultdict(list)
    clocks = [at * 1000 - body["at_us"] for at, topic, body in told if topic in ("call/verdict", "act/progress") and body.get("at_us")]
    if not clocks:
        return []
    clock = sorted(clocks)[len(clocks) // 2]
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("final") and body.get("sound") and body["line"] not in ends:
            ends[body["line"]] = (body["start_us"] + body["sound"]["for_ms"] * 1000 + clock) / 1000
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            (opened.add if body["called"]["open"] else opened.discard)(body["line"])
        elif topic == "mind/decision" and body.get("cause") == "line":
            decided.setdefault(body["id"], body["cause_id"])
        elif topic == "act/progress" and body.get("status") == "started":
            acts[body["id"]].append(((body["at_us"] + clock) / 1000, body))
    out = collections.defaultdict(lambda: {"word": None, "act": None, "what": None})
    for name, some in acts.items():
        at, body = some[0]
        line = next((one for one in (decided.get(body.get("cause"), body.get("cause")), body.get("asked_by")) if one in ends), None)
        # "d-7-m1" is one marked in its words, and comes with them.
        if line is None or line not in opened or name.rsplit("-", 1)[-1][:1] in ("m", "f"):
            continue
        its, kind = out[line], "word" if body["kind"] == "speech" else "act"
        if its[kind] is None or at < its[kind]:
            its[kind] = at
            if kind == "act":
                its["what"] = body["what"]
    return sorted(({"line": line, "at": ends[line], "what": its["what"], **{kind: None if its[kind] is None else its[kind] - ends[line] for kind in ("word", "act")}}
                   for line, its in out.items() if its["act"] is not None), key=lambda one: one["at"])


def tell(some):
    out = [f"{len(some)} lines for the lamp whose answer began an act"]
    if not some:
        return out, None
    first = [min(ms for ms in (one["word"], one["act"]) if ms is not None) / 1000 for one in some]
    spoke = [one for one in some if one["word"] is not None]
    apart = [one for one in spoke if one["word"] - one["act"] >= APART_S * 1000]
    s = lambda values, share=0.5: f"{slow.middle(values, share):.1f}" if values else "-"
    out += ["", "| behind their last sound, s | middle | nine in ten |", "|---|---:|---:|", f"| the first sign, whichever | {s(first)} | {s(first, 0.9)} |",
            f"| the first word, of {len(spoke)} | {s([one['word'] / 1000 for one in spoke])} | {s([one['word'] / 1000 for one in spoke], 0.9)} |",
            f"| the first act | {s([one['act'] / 1000 for one in some])} | {s([one['act'] / 1000 for one in some], 0.9)} |", "",
            f"the word first in {sum(one['word'] <= one['act'] for one in spoke)} of {len(spoke)}, the act 4 s and more ahead of it in {len(apart)}; no word at all: {len(some) - len(spoke)}", ""]
    quick = sum(value <= SIGN_S for value in first)
    held = None if len(some) < ENOUGH else quick * 10 >= 9 * len(some) and not apart
    out.append(f"**{'no verdict, fewer than ten' if held is None else 'HELD' if held else 'MISSED'}:** a first sign within 4 s in {quick} of {len(some)}, bar nine in ten; the act 4 s ahead in {len(apart)}, bar none")
    for one in some:
        out.append(f"  {slow.clock(one['at'])}  {'no word' if one['word'] is None else format(one['word'] / 1000, '.1f') + ' s word'}, {one['act'] / 1000:.1f} s {one['what']}   {one['line'][-14:]}")
    return out, held


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--lines")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    some = signs(row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends)
    if args.lines:
        wanted = among.lines_of(args.lines)
        some = [one for one in some if one["line"] in wanted]
    print("\n".join(tell(some)[0]))


def test():
    base = 1_798_000_000_000

    def play(word, act, line="a", open_=True, mark="a1", at=0):
        row = lambda ms, topic, **body: (base + at + ms, topic, body)
        told = [row(2_100, "hearing/line", line=line, final=True, start_us=(at + 1_000) * 1000, sound={"for_ms": 1_000}), row(2_500, "call/verdict", line=line, settled=True, called={"open": open_}, at_us=(at + 2_500) * 1000),
                row(2_600, "mind/decision", id=f"d-{line}", cause="line", cause_id=line)]
        for ms, name, kind, what in ((word, "s1", "speech", "say"), (act, mark, "gesture", "act.nod")):
            if ms is not None:
                told.append(row(2_000 + ms, "act/progress", id=f"d-{line}-{name}", cause=f"d-{line}", status="started", kind=kind, what=what, at_us=(at + 2_000 + ms) * 1000))
        return told
    one = signs(play(1_500, 2_000))
    assert len(one) == 1 and round(one[0]["word"]) == 1_500 and round(one[0]["act"]) == 2_000, one
    assert signs(play(1_500, None)) == [] == signs(play(1_500, 2_000, mark="m1")) == signs(play(1_500, 2_000, open_=False))
    many = lambda *some: signs([row for n in range(12) for row in play(*(some[n % len(some)]), line=f"l{n}", at=n * 60_000)])
    assert tell(many((1_500, 2_000)))[1] is True and tell(many((1_500, 2_000), (9_000, 8_500)))[1] is False
    assert tell(many((7_000, 2_000)))[1] is False, "the act long ahead of the word"
    assert tell(many((None, 2_000)))[1] is True and tell(one)[1] is None
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
