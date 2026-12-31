#!/usr/bin/env python3
"""Can the thinking aloud before "does a skill fit?" be made shorter, and no skill be lost? It's 80,700 of the 174,700 tokens our Qwen writes for a lamp in a busy hour, some 276 before nearly every "none" (8254359871 on #13331).
A question in front of it held too little back (print 4701), without thinking it names nothing (print 4693). So the PM, 8255567930: the asking stays, only the thinking gets shorter.

    python3 -B a_shorter_thinking.py MOMENTS --day YYYY-MM-DD --from HH:MM --to HH:MM --today PRINT --check                    how many calls; no model, no key
    KEY=... python3 -B a_shorter_thinking.py MOMENTS --day ... --from ... --to ... --today PRINT --part 1/4 > PART1            asks our Qwen, one at a time; URL and MODEL as with `with_me.py`
    python3 -B a_shorter_thinking.py --sum PART1 PART2 PART3 PART4
    python3 -B a_shorter_thinking.py --test

MOMENTS and PRINT as in `a_quick_sieve.py`: the file kept by `1711-behind_the_thought.py`, and print 4693. **The moments are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints numbers and the names of skills.**

**The ways**, all with today's effort for thinking, but for the ten words of `first`:
- `today`: the question word for word as it was asked. Here for its tokens; how often it names the lamp's pick is in the print, eight times asked.
- `brief`: the same, and one line behind the moment: think only about the one or two that come nearest, in at most three short sentences.
- `budget`: the same word for word, with `thinking_token_budget` 120 in the request. Not every server takes it, and one may take it and do nothing: the first answer that wrote more than 200 tokens, or a refusal, ends this way for the part, and it's said.
- `first`: two calls. The sieve's `doing`: ten words on what they are in the middle of, and the nearest skill. Then today's question, with the line that only that one is to be thought about.
- `first, far held back`: no call of its own. The same answers, reckoned as if nothing followed a "far".

**The moments:** the 27 and the 48 of print 4693: each of the 27 four times each way, `today` twice; the 48 once.

**Bars, set on 31 December, 20:50, before any call.** 1 to 3 are those of print 4693, 4 is the PM's.
1. No sure moment is lost: each that today's question named in 6 of its 8 and more is named in at least 2 of 4.
2. The lamp's own pick is named no less often than by today's question in the print's worse row, less three calls.
3. Among the 48 it names a skill at most twice oftener than the print's better row: at most 3.
4. It writes at most half of today's tokens, thinking and all, by the server's own count, at 94 moments with none to 6 with a pick, as in the twelve hours.
A part that isn't whole, a print of other moments, fewer than three sure moments: no verdict on what hangs on it."""
import argparse, collections, contextlib, datetime, io, json, os, pathlib, sys, tempfile, time, urllib.error, urllib.request  # noqa: E401

import a_quick_sieve as sieve
import a_shorter_skill_question as shorter
import what_never_changes_first as w
from with_me import LAMP, ZONE

BRIEF = "Think only about the one or two that come nearest, in at most three short sentences; leave the others."
WAYS, FREE = ("today", "brief", "budget", "first"), "first, far held back"
BUDGET, TOO_MUCH, MOST = 120, 200, 5000
OTHERS, TIMES, NONE_OF_100 = 48, 4, 94


def call(messages, effort, more=()):
    """(the answer, the tokens it wrote with its thinking, whether it was cut off, seconds). A minute for each: some of today's thinking takes most of one, and leaving those out would make it look short."""
    line = next(line.split() for line in (LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or line[1], "stream": False, "reasoning_effort": effort, "temperature": 0.3, "max_tokens": MOST, "messages": messages, **dict(more)}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=60) as response:
        said = json.load(response)
    one = said["choices"][0]
    return one["message"].get("content") or "", said["usage"]["completion_tokens"], one.get("finish_reason") == "length", time.monotonic() - began


class Refused(Exception):
    pass


def one_call(messages, effort, more=()):
    for wait in (5, 20, None):
        try:
            return call(messages, effort, more)
        except w.FAILS as why:
            code = getattr(why, "code", 500)
            if code < 500 and code != 429:
                raise Refused(str(code)) from why
            if wait is None:
                return None
            print("asked once more:", type(why).__name__, flush=True)
            time.sleep(wait)


def behind(messages, line):
    last = messages[-1]
    return [*messages[:-1], {**last, "content": last["content"].rstrip("\n") + "\n\n" + line}]


def answer(one, way):
    """[(the row it counts for, the skill named or None, tokens, cut off, seconds)], or None if a call failed."""
    offered, asked = one["offered"], one["messages"]
    if way != "first":
        said = one_call({"brief": behind(asked, BRIEF)}.get(way, asked), "low", {"thinking_token_budget": BUDGET} if way == "budget" else ())
        return said and [(way, shorter.named(said[0], offered), *said[1:])]
    said = one_call(sieve.ask(one, "doing"), "none")
    if said is None:
        return None
    nearest, goes = sieve.named(said[0], offered), sieve.through(said[0], "doing")[0]
    then = one_call(behind(asked, f"What comes nearest just now is {nearest}. Think about that one alone; leave the others.") if nearest else asked, "low")
    if then is None:
        return None
    both = ("first", shorter.named(then[0], offered), said[1] + then[1], said[2] or then[2], said[3] + then[3])
    return [both, (FREE, *both[1:]) if goes else (FREE, None, *said[1:])]


def plan(found, today):
    """[(n, moment, today's hits of 8 or None)] of the 27, and [(n, moment, None)] of the 48."""
    picks, hits = w.few([one for one in found if one["pick"]], TIMES), collections.defaultdict(list)
    for n, one in enumerate(picks):
        hits[one["pick"]].append(n)
    fits = {skill: len(each) for skill, each in hits.items()} == {skill: len(each) for skill, each in today.items()}
    known = {n: hit for skill, each in hits.items() for n, hit in zip(each, today[skill])} if fits else {}
    return [(n, one, known.get(n)) for n, one in enumerate(picks)], [(n, one, None) for n, one in enumerate(shorter.spread([one for one in found if not one["pick"]], OTHERS))]


def often(way, one):
    return 1 if not one["pick"] else 2 if way == "today" else TIMES


def calls(picks, others):
    return sum(often(way, one) * (2 if way == "first" else 1) for way in WAYS for _, one, _ in picks + others)


def count(picks, others, part):
    at, most = part
    jobs = [(n, one, time_) for each in (picks, others) for n, one, _ in each if n % most == at - 1 for time_ in range(TIMES if one["pick"] else 1)]
    jobs = [jobs[n] for start in range(7) for n in range(start, len(jobs), 7)]
    print(f"part {at} of {most}: {len(jobs)} moments", flush=True)
    sums, late, out = collections.Counter(), 0, {}
    for turn, (n, one, again) in enumerate(jobs):
        for step in range(len(WAYS)):
            way = WAYS[(step + turn) % len(WAYS)]
            if way in out or again >= often(way, one):
                continue
            try:
                rows = answer(one, way)
            except Refused as why:
                if way != "budget":
                    print("refused:", why, flush=True)
                    return sums, False, out
                out[way] = f"the server refused it ({why})"
                continue
            if rows is None:
                late += 1
                print("call failed three times", flush=True)
                if late > 1:
                    return sums, False, out
                continue
            if way == "budget" and rows[0][2] > TOO_MUCH:
                out[way] = f"the server doesn't hold to it: {rows[0][2]} tokens"
                continue
            for row, name, tokens, cut, took in rows:
                kind = "pick" if one["pick"] else "other"
                for what, much in ((("asked", kind, n), 1), (("hit", kind, n), kind == "pick" and name == one["pick"]), (("another", kind), bool(name) and name != one["pick"]), (("tokens", kind), tokens), (("calls", kind), 1), (("cut",), cut), (("ms", kind), int(took * 1000))):
                    sums[(row,) + what] += int(much)
    return sums, not late, out


def each(sums, row, what, kind):
    return sums[row, what, kind] / max(1, sums[row, "calls", kind])


def by_day(sums, row, what):
    """A mean over the kinds of moment as they come in the twelve hours."""
    return (NONE_OF_100 * each(sums, row, what, "other") + (100 - NONE_OF_100) * each(sums, row, what, "pick")) / 100


def verdict(sums, picks, others, whole, out, worse, better):
    """`picks`: [[skill, today's hits of 8 or None]]; `others`: how many; `worse`, `better`: from the print, how often of 108 today's question named the pick in its worse row, and a skill among the 48 in its better one."""
    rows = [row for row in (*WAYS, FREE) if row not in out]
    print("\n| way | tokens written, each | today = 100 | seconds, each | tokens at a pick · at none | the lamp's own pick named | another skill there | a skill among the others | cut off |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    today = by_day(sums, "today", "tokens")
    for row in rows:
        hit = sum(sums[row, "hit", "pick", n] for n in range(len(picks)))
        print(f"| `{row}` | {by_day(sums, row, 'tokens'):.0f} | {100 * by_day(sums, row, 'tokens') / max(1, today):.0f} | {by_day(sums, row, 'ms') / 1000:.1f} | {each(sums, row, 'tokens', 'pick'):.0f} · {each(sums, row, 'tokens', 'other'):.0f} | {hit} of {sums[row, 'calls', 'pick']} | {sums[row, 'another', 'pick']} | {sums[row, 'another', 'other']} of {sums[row, 'calls', 'other']} | {sums[row, 'cut']} |")
    for way, why in out.items():
        print(f"\n`{way}` is left out: {why}.")
    print("\n| the lamp's pick, moment by moment | today, of 8 | " + " | ".join(f"`{row}`" for row in rows) + " |\n|---|---:|" + "---:|" * len(rows))
    for n, (skill, hit) in enumerate(picks):
        print(f"| {skill} | {'–' if hit is None else hit} | " + " | ".join(f"{sums[row, 'hit', 'pick', n]} of {sums[row, 'asked', 'pick', n]}" for row in rows) + " |")
    sure = [n for n, (_, hit) in enumerate(picks) if hit is not None and hit >= sieve.SURE]
    print(f"\nsure moments: {len(sure)}")
    whole_of = lambda row: whole and all(sums[row, "asked", "pick", n] == (2 if row == "today" else TIMES) for n in range(len(picks))) and all(sums[row, "asked", "other", n] == 1 for n in range(others))
    say, held = {True: "HELD", False: "MISSED", None: "NO VERDICT"}, {}
    for row in rows[1:]:
        full, known = whole_of(row), all(hit is not None for _, hit in picks) and worse is not None
        lost, hit = sum(sums[row, "hit", "pick", n] < 2 for n in sure), sum(sums[row, "hit", "pick", n] for n in range(len(picks)))
        named, share = sums[row, "another", "other"], by_day(sums, row, "tokens") / max(1, today)
        a = None if not full or len(sure) < 3 else not lost
        b = None if not full or not known else hit >= worse - 3
        c = None if not full or not known else named <= better + 2
        d = None if not full or not whole_of("today") else share <= 0.5
        held[row] = (a, b, c, d)
        print(f"- `{row}`: no sure moment lost **{say[a]}** ({lost} of {len(sure)}) · the pick no less often **{say[b]}** ({hit}, at least {'–' if worse is None else worse - 3}) · not oftener among the others **{say[c]}** ({named}, at most {'–' if better is None else better + 2}) · at most half of today's tokens **{say[d]}** ({100 * share:.0f} of 100)")
    return held


def rows_of(path):
    """(the worse of its two rows at the picks, the better at the others) from the print."""
    pick, other = [], []
    for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines():
        if line.startswith(("| `today` |", "| `again` |")):
            cells = line.strip("| ").split(" | ")
            pick.append(int(cells[2].split()[0]))
            other.append(int(cells[4].split()[0]))
    return (min(pick), max(other)) if len(pick) == 2 else (None, None)


def last_line(sums, whole, out, part, picks, others, worse, better):
    head = {"picks": [[one["pick"], hit] for _, one, hit in picks], "others": len(others), "worse": worse, "better": better}
    return "PART " + json.dumps({"part": part, "whole": whole, "out": out, "head": head, "sums": [[list(key), much] for key, much in sums.items()]}) + "\n"


def summed(paths):
    sums, whole, seen, out, head = collections.Counter(), True, set(), {}, None
    for path in paths:
        lines = [line for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines() if line.startswith("PART ")]
        if not lines:
            whole = False
            continue
        part = json.loads(lines[-1][5:])
        if head not in (None, part["head"]):
            sys.exit("the parts are of different moments")
        head, whole = part["head"], whole and part["whole"]
        out.update(part["out"])
        seen.add(tuple(part["part"]))
        sums.update({tuple(key): much for key, much in part["sums"]})
    if head is None:
        sys.exit("NOTHING READ: no part has its last line")
    whole = whole and seen == {(n + 1, len(seen)) for n in range(len(seen))}
    print(f"parts: {len(paths)}, whole: {whole}")
    return verdict(sums, head["picks"], head["others"], whole, out, head["worse"], head["better"])


def test():
    system = "These are your skills:\n- sip-of-water: a sip\n- stand-up: a break\n\nHas it come? Most of the time none is. Answer with its name, or with: none"
    base = {"messages": [{"role": "system", "content": system}, {"role": "user", "content": "Now:\nIt is 9:47.\n"}], "parts": [system, "", "", "Now:\nIt is 9:47.\n"], "offered": ["sip-of-water", "stand-up"]}
    assert behind(base["messages"], BRIEF)[1]["content"] == "Now:\nIt is 9:47.\n\n" + BRIEF and base["messages"][1]["content"] == "Now:\nIt is 9:47.\n"
    found = [{**base, "messages": [base["messages"][0], {"role": "user", "content": f"Now:\nMoment {n}.\n"}], "at": n, "pick": "sip-of-water" if n < 9 else "stand-up" if n < 12 else None} for n in range(300)]
    real, asked = call, collections.Counter()
    def made_up(messages, effort, more=()):
        last = messages[-1]["content"]
        moment = int(last.split("Moment ")[1].split(".")[0])
        pick = "sip-of-water" if moment < 9 else "stand-up" if moment < 12 else None
        way = "doing" if effort == "none" else "budget" if more else "brief" if last.endswith(BRIEF) else "then" if "comes nearest just now is" in last else "today"
        asked[way] += 1
        if way == "doing":
            return "They type.\n" + (f"{pick}: near" if pick else "stand-up: far"), 20, False, 0.5
        if way == "then":
            assert (f"now is {pick or 'stand-up'}. ") in last, last
        return f"{pick}: now" if pick else "none", {"today": 300, "brief": 140, "budget": 260 if made_up.ignores else 150, "then": 160}[way], False, 1.0
    with tempfile.TemporaryDirectory() as folder:
        sheet = pathlib.Path(folder, "print.txt")
        sheet.write_text("| way | s | own | another | others |\n|---|---:|---:|---:|---:|\n| `today` | 5.0 | 12 of 28 | 1 | 1 of 48 |\n| `again` | 5.0 | 11 of 28 | 1 | 0 of 48 |\n\n| the lamp's pick, moment by moment | today | again | behind |\n|---|---:|---:|---:|\n"
                         + "".join(f"| {skill} | {a} | {b} | 0 |\n" for skill, a, b in [("sip-of-water", 4, 4), ("sip-of-water", 1, 0), ("sip-of-water", 3, 3), ("sip-of-water", 0, 0), ("stand-up", 4, 2), ("stand-up", 0, 1), ("stand-up", 0, 1)]))
        assert rows_of(sheet) == (11, 1)
        picks, others = plan(found, sieve.todays(sheet))
        assert [hit for _, _, hit in picks] == [8, 1, 6, 0, 6, 1, 1] and len(others) == OTHERS and plan(found, {"stand-up": [1]})[0][0][2] is None
        def played(ignores, parts=4):
            made_up.ignores, paths = ignores, []
            for part in range(1, parts + 1):
                quiet = io.StringIO()
                with contextlib.redirect_stdout(quiet):
                    sums, whole, out = count(picks, others, (part, 4))
                paths.append(pathlib.Path(folder, f"{part}.txt"))
                paths[-1].write_text(quiet.getvalue() + last_line(sums, whole, out, (part, 4), picks, others, *rows_of(sheet)))
            shown = io.StringIO()
            with contextlib.redirect_stdout(shown):
                return summed(paths), shown.getvalue()
        globals()["call"] = made_up
        try:
            held, shown = played(False)
            assert sum(asked.values()) == calls(picks, others), (asked, calls(picks, others))
            # 160 and 20 of the ten words are more than half of 300; with "far" held back only the ten words are left at "none".
            yes = (True, True, True)
            assert held == {"brief": (*yes, True), "budget": (*yes, True), "first": (*yes, False), FREE: (*yes, True)}, (held, shown)
            held, shown = played(True)
            assert "budget" not in held and "doesn't hold to it: 260 tokens" in shown and held["brief"] == (*yes, True)
            held, _ = played(False, 3)
            assert set(held["brief"]) == {None}
            def refuses(messages, effort, more=()):
                if more:
                    raise urllib.error.HTTPError("", 400, "", None, None)
                return made_up(messages, effort)
            globals()["call"] = refuses
            made_up.ignores = False
            with contextlib.redirect_stdout(io.StringIO()):
                sums, whole, out = count(picks, others, (1, 4))
            assert whole and "refused it (400)" in out["budget"]
        finally:
            globals()["call"] = real
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("moments", nargs="?")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--from", dest="begin", default="08:00")
    given.add_argument("--to", default="20:00")
    given.add_argument("--today", help="print 4693")
    given.add_argument("--part", default="1/1")
    given.add_argument("--check", action="store_true")
    given.add_argument("--sum", nargs="+")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.sum:
        summed(given.sum)
        return None
    if not given.today:
        sys.exit("--today: print 4693")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = sieve.read(given.moments, ms(given.begin), ms(given.to))
    picks, others = plan(found, sieve.todays(given.today))
    fits = bool(picks) and picks[0][2] is not None
    print(f"{len(found)} answered skill questions; {len(picks)} moments with a pick, {len(others)} others; {calls(picks, others)} calls in all parts. " + ("They are the print's." if fits else "THE PRINT IS OF OTHER MOMENTS: no verdict."), flush=True)
    if not picks or not others:
        sys.exit("NOTHING READ: no such question in that time")
    for _, one, _ in picks + others:  # Put together once before any call, so that none ends the run halfway.
        sieve.ask(one, "doing")
    if given.check:
        return None
    part = tuple(map(int, given.part.split("/")))
    sums, whole, out = count(picks, others, part)
    print(last_line(sums, whole, out, part, picks, others, *rows_of(given.today)), end="")
    return None


if __name__ == "__main__":
    main()
