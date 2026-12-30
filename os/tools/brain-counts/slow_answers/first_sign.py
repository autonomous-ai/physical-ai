#!/usr/bin/env python3
"""Somebody asks it to do something. How long until they see or hear that it's coming, and is it a word or the act itself? "A friend says yes and then gets up" (PM on #13196, D3, 30 Dec).

    python3 -B first_sign.py [--from HH:MM] [--to HH:MM] [--lines FILE] RUN...        RUN and FILE as among.py reads them; the record alone is enough
    python3 -B first_sign.py --test

Of each line for the lamp whose answer began an act (a move, a pose, a light, a skill; its words are none, nor is an act that its own words are marked with): from their last sound to its first sound, and to the first act.
Three real people waited 12 to 30 s on 29 December because the act came before any word (print 2019). Since then a move's words stand in its call; no lamp has had that yet.
Set before any run, for a build that has it (`d502bbf045`) beside one that hasn't, the same lists on both, at least ten such lines on each: a first sign, word or act, within 4 s in nine of ten, and no line in which the act was begun 4 s and more before the first word.
Its last act of an answer that ends with no word at all counts as the sign and stands apart. What it leaves out it counts by its reason, as over the 29th it once found no line at all and said nothing of why (30 Dec): `LEFT_OUT`.
It prints counts, clocks, seconds, the kind of the act and the ends of line ids: no word anybody said."""
import argparse
import collections
import json
import sys

import among
import slow

SIGN_S, APART_S, ENOUGH = 4.0, 4.0, 10
LEFT_OUT = ("no line it answers", "its line has no end", "its line wasn't for the lamp", "marked in its words", "marked, and 1 s and more ahead of the first word", "never told as begun")


def signs(told, left=None):
    """`left` counts the acts it leaves out, by why. For each such line: its end, its first sound and its first act, in ms behind the end; None where there was none."""
    left = collections.Counter() if left is None else left
    told = sorted(told, key=lambda one: one[0])
    ends, starts, decided, opened, acts = {}, {}, {}, set(), collections.defaultdict(list)
    clocks = [at * 1000 - body["at_us"] for at, topic, body in told if topic in ("call/verdict", "act/progress") and body.get("at_us")]
    if not clocks:
        return []
    clock = sorted(clocks)[len(clocks) // 2]
    lines = {body["line"] for _, topic, body in told if topic == "hearing/line"}
    first, over = {}, {}
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("final") and body.get("sound") and body["line"] not in ends:
            ends[body["line"]] = (body["start_us"] + body["sound"]["for_ms"] * 1000 + clock) / 1000
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            (opened.add if body["called"]["open"] else opened.discard)(body["line"])
        elif topic == "mind/decision" and body.get("cause") == "line":
            # Two lines answered as one: either of them is its line, as among.py has it.
            decided.setdefault(body["id"], [body["cause_id"], *body.get("also", [])])
        elif topic == "act/progress":
            first.setdefault(body["id"], body)
            when = (body["at_us"] + clock) / 1000
            if body.get("status") == "started":
                acts[body["id"]].append((when, body))
            elif body.get("status") in ("done", "failed", "stopped"):
                over.setdefault(body["id"], (when, body))
    # One told of only once it was over has begun by then, as among.py has it.
    for name, one in over.items():
        if name not in acts and one[1]["kind"] != "speech":
            acts[name].append(one)
    left["never told as begun"] += sum(name not in acts and body["kind"] != "speech" for name, body in first.items())
    out, marked = collections.defaultdict(lambda: {"word": None, "act": None, "what": None}), []
    for name, some in acts.items():
        at, body = some[0]
        # Whose it is may stand in the first word told of it alone.
        whose = [one for told_of in (body, first[name]) for one in [*decided.get(told_of.get("cause"), [told_of.get("cause")]), told_of.get("asked_by")]]
        line = next((one for one in whose if one in ends), None)
        if line is None or line not in opened:
            if body["kind"] != "speech":
                left["its line wasn't for the lamp" if line else "its line has no end" if any(one in lines for one in whose) else "no line it answers"] += 1
            continue
        # "d-7-m1" is one marked in its words, and comes with them.
        if name.rsplit("-", 1)[-1][:1] in ("m", "f"):
            if body["kind"] != "speech":
                marked.append((line, at))
            continue
        its, kind = out[line], "word" if body["kind"] == "speech" else "act"
        if its[kind] is None or at < its[kind]:
            its[kind] = at
            if kind == "act":
                its["what"] = body["what"]
    for line, at in marked:
        word = out[line]["word"] if line in out else None
        left["marked, and 1 s and more ahead of the first word" if word is not None and word - at >= 1_000 else "marked in its words"] += 1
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
    left = collections.Counter()
    some = signs((row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends), left)
    if args.lines:
        wanted = among.lines_of(args.lines)
        whole, some = len(some), [one for one in some if one["line"] in wanted]
        print(f"of {whole} such lines in the record {len(some)} are on the list")
    print("\n".join(tell(some)[0]))
    print("\nacts left out, over the whole record: " + "; ".join(f"{why} {left[why]}" for why in LEFT_OUT))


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
    # What it leaves out, by why; and one told of only as it was over, one in an answer to two lines, one whose line stands in its first word alone.
    def why(told):
        left = collections.Counter()
        return len(signs(told, left)), {name: count for name, count in left.items() if count}
    other = lambda told, topic, **new: [(at, of, {**body, **new} if of == topic and body.get("kind") != "speech" else body) for at, of, body in told]
    assert why(play(1_500, 2_000, open_=False)) == (0, {"its line wasn't for the lamp": 1}) and why(play(1_500, 1_600, mark="m1")) == (0, {"marked in its words": 1})
    assert why(play(5_500, 2_000, mark="m1")) == (0, {"marked, and 1 s and more ahead of the first word": 1})
    assert why(other(play(1_500, 2_000), "act/progress", cause="x")) == (0, {"no line it answers": 1}) and why(other(play(1_500, 2_000), "act/progress", status="accepted")) == (0, {"never told as begun": 1})
    assert why(other(play(1_500, 2_000), "act/progress", status="done")) == (1, {}) == why(other(play(1_500, 2_000), "mind/decision", cause_id="gone", also=["a"]))
    late = other(play(1_500, 2_000), "act/progress", cause="x")
    act = next(body for _, topic, body in late if topic == "act/progress" and body["kind"] != "speech")
    assert why(late + [(base + 2_550, "act/progress", {**act, "status": "accepted", "cause": "d-a"})]) == (1, {})
    # Packed any way it's the same rows.
    import gzip, lzma, pathlib, tempfile
    text = "\n".join(json.dumps({"t": topic, "at": at, "b": body}) for at, topic, body in play(1_500, 2_000)) + "\n"
    with tempfile.TemporaryDirectory() as folder:
        for name, how in (("plain", lambda raw: raw), ("a.gz", gzip.compress), ("a.xz", lzma.compress), ("named-wrong.jsonl", lzma.compress)):
            path = pathlib.Path(folder) / name
            path.write_bytes(how(text.encode()))
            assert signs(slow.rows(str(path))) == one, name
        (pathlib.Path(folder) / "none").write_text("not a record\n")
        try:
            list(slow.rows(str(pathlib.Path(folder) / "none")))
            raise AssertionError("a file with no row passed for one")
        except SystemExit as why:
            assert "not one row" in str(why)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
