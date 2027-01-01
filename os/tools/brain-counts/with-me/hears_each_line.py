#!/usr/bin/env python3
"""A thought names about one line of what it heard, however many it's told: 76 of 100 with one, 30 with four and more (tests-9674, 8276850950 on #13392, 1 January). Its page says "Keep every line under twelve words", and all it heard is one line of it. Is that why?

    URL=... KEY=... python3 -B hears_each_line.py --from "2027-01-01 13:38" --to "2027-01-01 14:08" RECORD [--from ... --to ... RECORD]... [--most 60]
    python3 -B hears_each_line.py --dry --from ... --to ... RECORD     # how many such thoughts there are, and whether the page's two sentences stand in each; asks nobody
    python3 -B hears_each_line.py --test
    RECORD: the folder with day.*.jsonl. Who is asked, and with what: with_me.py's. **Numbers alone are printed, never a word, and nothing is written.** One question at a time; two that fail in a row end it

The thoughts that were told two lines and more, those with four and more first, each asked twice, in turns, the same to the letter but for the page:
- `now`: as the lamp asked it then
- `each`: behind "then what you heard" stands "a few words for each thing that was said", and the twelve words don't hold for that line
**The picture** isn't in the record. What it wrote then as `seeing:` stands in for it, for both alike, *so `now` is no copy of what the lamp did, and only the two are held against each other.*

**A line is named** if a word of it, of five letters and more, no everyday word and nowhere else in what it was told, stands in the answer (Quiet's measure, `names_what_it_heard.py`, by the line and not by the thought). *A paraphrase is missed in both alike.*
**Not from there:** of the words of five letters and more behind `listening:`, those that stand nowhere in what it was told. *Mostly other words for the same; more of them than `now` would be things made up.*

**Bars, set on 1 January, 15:23, before any question (8276912195):**
1. of the lines told where there were 4 and more, `each` names at least 60 of 100 · 2. where there were 2 or 3, at least 70
3. `each` writes at most 25 tokens more a thought · 4. it does something in as many thoughts, 1 in 10 apart at most, and says as often when it looks up again
5. not from there: of 100 such words no more than 5 above `now`
Under ten thoughts of a kind, or a page that isn't the one we know: no verdict."""
import argparse, collections, datetime, json, os, pathlib, re, sys, urllib.request  # noqa: E401

from with_me import LAMP, ZONE, of, rows, told
from names_what_it_heard import HEARD, words

LINE = re.compile(r'"words":"((?:[^"\\]|\\.)*)"')
PAGE = (("talking to themselves; then what you heard)", "talking to themselves; then what you heard, a few words for each thing that was said)"),
        ("Keep every line under twelve words, not counting its label; my notes too.", "Keep every line under twelve words, not counting its label, my notes too; only listening is longer when several things were said."))
WAYS, FEW = ("now", "each"), 10
KINDS = ("4 and more", "2 or 3")


def moments(folder, since, until):
    """[{messages, lines: [words], besides, all}] of each whole thought that was told two lines and more with a word of their own"""
    parts, asked, out = {}, {}, []
    for row in rows(folder):
        facts = row.get("facts") or {}
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif row.get("what") == "asked" and facts.get("cause") in ("clock", "change") and since <= row["at_ms"] < until:
            messages = [(one.get("role"), told(one.get("content"), parts)) for one in of(row, "words", "messages") or []]
            asked[row["id"]] = messages if messages and all(text is not None for _, text in messages) else None
        elif row.get("what") == "answered" and asked.get(row.get("id")) and facts.get("ended") == "whole":
            messages = asked.pop(row["id"])
            last = messages[-1][1]
            part = HEARD.search(last)
            if not part:
                continue
            besides = words(last.replace(part[0], ""))
            each = [words(line) - besides for line in LINE.findall(part[1])]
            each = [line for line in each if line]
            seeing = re.search(r"^seeing:\s*(.*)$", of(row, "words", "text") or "", re.M)
            if len(each) >= 2:
                out.append({"messages": messages, "lines": each, "all": words(" ".join(text for _, text in messages)), "seeing": seeing[1].strip() if seeing else "nothing"})
    return out


def asks(one, way):
    """The messages in that way; None where its page isn't the one we know."""
    out = [{"role": role, "content": text} for role, text in one["messages"]]
    if any(sum(message["content"].count(was) for message in out) != 1 for was, _ in PAGE):
        return None
    if way == "each":
        for message in out:
            for was, new in PAGE:
                message["content"] = message["content"].replace(was, new)
    out[-1]["content"] += f'\nThe picture can\'t be sent with this one. What you see in it now, in your own words: "{one["seeing"]}".'
    return out


def call(messages, model):
    """Asked as a step that only thinks (`THOUGHT_TEMPERATURE`): (the answer, tokens written)"""
    line = next(line.split() for line in (LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or model or line[1], "stream": False, "reasoning_effort": "none", "temperature": 1.0, "max_tokens": 800, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        back = json.load(response)
    return back["choices"][0]["message"].get("content") or "", (back.get("usage") or {}).get("completion_tokens") or 0


def read(one, answer, tokens):
    """What counts of an answer."""
    said, listening = words(answer), re.search(r"^listening:\s*(.*)$", answer, re.M)
    heard = words(listening[1]) if listening else set()
    return {"told": len(one["lines"]), "named": sum(bool(line & said) for line in one["lines"]), "tokens": tokens, "does": bool(re.search(r"^- (?!note\b)\w[\w ]*:", answer, re.M)),
            "again": bool(re.search(r"^waits for:.*again in\s+\S+", answer, re.M)), "heard": len(heard), "new": len(heard - one["all"])}


def tell(found):
    """found: {(way, kind): [what counts]}; the bars' verdicts"""
    share = lambda part, of_all: 100 * part / max(1, of_all)  # noqa: E731
    total = lambda way, kinds, what: sum(row[what] for kind in kinds for row in found[way, kind])  # noqa: E731
    many = lambda way: max(1, sum(len(found[way, kind]) for kind in KINDS))  # noqa: E731
    print("| | " + " | ".join(WAYS) + " |\n|---|---:|---:|")
    named = {(way, kind): share(total(way, (kind,), "named"), total(way, (kind,), "told")) for way in WAYS for kind in KINDS}
    for kind in KINDS:
        print(f"| thoughts told {kind} lines | " + " | ".join(str(len(found[way, kind])) for way in WAYS) + " |")
        print(f"| … of 100 of these lines named | " + " | ".join(f"{named[way, kind]:.0f}" for way in WAYS) + " |")
    each = {what: {way: total(way, KINDS, what) / many(way) for way in WAYS} for what in ("tokens", "does", "again")}
    strange = {way: share(total(way, KINDS, "new"), total(way, KINDS, "heard")) for way in WAYS}
    print("| tokens written, a thought | " + " | ".join(f"{each['tokens'][way]:.0f}" for way in WAYS) + " |")
    for what, name in (("does", "does something, of 100"), ("again", "says when it looks up again, of 100")):
        print(f"| {name} | " + " | ".join(f"{100 * each[what][way]:.0f}" for way in WAYS) + " |")
    print("| words behind \"listening\" that aren't from there, of 100 | " + " | ".join(f"{strange[way]:.0f}" for way in WAYS) + " |")
    enough = {kind: min(len(found[way, kind]) for way in WAYS) >= FEW for kind in KINDS}
    near = lambda what, by: abs(each[what]["each"] - each[what]["now"]) <= by + 1e-9  # noqa: E731
    some = any(enough.values())
    held = (named["each", KINDS[0]] >= 60 if enough[KINDS[0]] else None, named["each", KINDS[1]] >= 70 if enough[KINDS[1]] else None, each["tokens"]["each"] - each["tokens"]["now"] <= 25 if some else None,
            near("does", 0.1) and each["again"]["each"] >= each["again"]["now"] - 0.1 - 1e-9 if some else None, strange["each"] <= strange["now"] + 5 if some else None)
    said = {None: "NO VERDICT, too few", True: "HELD", False: "MISSED"}
    print("\n" + "\n".join(f"{n}. {name}: **{said[one]}**" for n, (name, one) in enumerate(zip(("four lines and more, 60 of 100", "two or three, 70 of 100", "at most 25 tokens more", "does as much, and says when it looks up again", "no more that isn't from there"), held), 1)))
    return held


def run(some, ask, most):
    """Asks each of `some`, the ones with most lines first, in both ways: {(way, kind): [what counts]}"""
    found, failed = collections.defaultdict(list), 0
    some = sorted((one for one in some if asks(one, "now")), key=lambda one: len(one["lines"]) < 4)[:most]
    for n, one in enumerate(some):
        both = {}
        for way in WAYS if n % 2 else WAYS[::-1]:
            try:
                both[way] = read(one, *ask(asks(one, way)))
                failed = 0
            except (OSError, ValueError, KeyError, IndexError) as why:
                failed += 1
                print(f"no answer: {type(why).__name__}", file=sys.stderr)
                if failed == 2:
                    sys.exit("NO COUNT: two in a row weren't answered")
        if len(both) == 2:
            for way in WAYS:
                found[way, KINDS[len(one["lines"]) < 4]].append(both[way])
    return found


def test():
    import contextlib, io, tempfile  # noqa: E401
    page = "listening: ... (reading aloud or talking to themselves; then what you heard)\nKeep every line under twelve words, not counting its label; my notes too. Write nothing."
    topics = ("casablanca", "popcorn", "director", "orchestra", "umbrella")
    def rows_of(n, many):
        line = "".join(f'  - {{"ago":"3 s ago","called":{{"open":false}},"words":"they spoke about {topic}"}}\n' for topic in topics[:many])
        messages = [{"role": "system", "content": page}, {"role": "user", "content": f"Now: a window.\nHeard since the last moment:\n{line}Your picture is attached."}]
        return [{"what": "asked", "by": "stream", "id": f"r-{n}", "at_ms": 1_000 + n, "facts": {"cause": "change"}, "words": {"messages": messages}},
                {"what": "answered", "by": "stream", "id": f"r-{n}", "at_ms": 1_001 + n, "facts": {"ended": "whole"}, "words": {"text": "seeing: a SECRET window\nlistening: casablanca"}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.0.jsonl").write_text("\n".join(json.dumps(row) for n in range(36) for row in rows_of(n, (1, 2, 5)[n % 3])))
        some = moments(folder, 0, 10_000)
    assert collections.Counter(len(one["lines"]) for one in some) == {2: 12, 5: 12} and asks(some[0], "now")[-1]["content"].endswith('"a SECRET window".')
    assert "few words for each thing" in asks(some[0], "each")[0]["content"] and "few words for each" not in asks(some[0], "now")[0]["content"]
    assert asks({**some[0], "messages": [("system", "another page"), ("user", "x")]}, "now") is None
    def model(better):
        def ask(messages):
            heard = [topic for topic in topics if topic in messages[-1]["content"]]
            each = better and "few words for each" in messages[0]["content"]
            return f"listening: not for me: {', '.join(heard if each else heard[:1])}{'' if each or better else ', dinosaur'}\nwaits for: laughter; again in 5\nactions:\n- act: nod", 170 if each else 150
        return ask
    with contextlib.redirect_stdout(io.StringIO()) as shown, contextlib.redirect_stderr(io.StringIO()):
        good = run(some, model(True), 60)
        assert tell(good) == (True, True, True, True, True) and [row["named"] for row in good["now", KINDS[0]]] == [1] * 12
        assert tell(run(some, model(False), 60)) == (False, False, True, True, True)
        # Those with most lines are asked first, and too few of the others are no verdict.
        assert tell(run(some, model(True), 15))[:2] == (True, None)
        long = {key: [{**row, "tokens": row["tokens"] + 40 * (key[0] == "each"), "does": key[0] == "now", "new": row["heard"] * (key[0] == "each")} for row in some] for key, some in good.items()}
        assert tell(long) == (True, True, False, False, False)
        def dead(_):
            raise OSError
        try:
            run(some, dead, 60)
            raise AssertionError("it went on asking")
        except SystemExit as end:
            assert "NO COUNT" in str(end)
    assert "SECRET" not in shown.getvalue() and "casablanca" not in shown.getvalue()
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="since", action="append", default=[])
    given.add_argument("--to", action="append", default=[])
    given.add_argument("records", nargs="*")
    given.add_argument("--most", type=int, default=60)
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given.add_argument("--model")
    given = given.parse_intermixed_args()
    if given.test:
        return test()
    if not given.records or not len(given.since) == len(given.to) == len(given.records):
        sys.exit(__doc__)
    ms = lambda text: int(datetime.datetime.fromisoformat(text).replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    some = [one for since, until, folder in zip(given.since, given.to, given.records) for one in moments(folder, ms(since), ms(until))]
    known = [one for one in some if asks(one, "now")]
    print(f"{len(some)} thoughts told two lines and more, {sum(len(one['lines']) >= 4 for one in some)} of them four and more; the page is the one we know in {len(known)}; "
          f"lines told: {sum(len(one['lines']) for one in some)}\n")
    if given.dry or not known:
        return None
    return tell(run(known, lambda messages: call(messages, given.model), given.most))


if __name__ == "__main__":
    main()
