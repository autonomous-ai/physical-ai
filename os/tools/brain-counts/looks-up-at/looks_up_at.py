#!/usr/bin/env python3
"""Can a small question tell what a friend at the same desk would look up for? (Brain Loop's plan for the quiet desk, 8299286591 and 8299615558 on #13470.)

To the program everything somebody does at the desk is one kind of find: "gets half up" and "turns the head a little" are the same. If finds wait for the next thought, something has to tell the few for which the lamp looks up at once. This asks our Qwen that, from the look's own words, without a picture.

    URL=... KEY=... python3 -B looks_up_at.py ask ANSWERS.json     # 80 lines, two ways, two rounds: 320 calls of a page and one word, four at a time
    python3 -B looks_up_at.py sheet SHEET.tsv                       # for two markers, each alone: the same lines, no answer on it
    python3 -B looks_up_at.py sum ANSWERS.json FIRST.tsv SECOND.tsv # the verdict
    python3 -B looks_up_at.py --dry · --test

**The lines (`lines.json`, 80):** `m`, 42 made up in the way a look writes; `r`, 38 that our Qwen really wrote over 18 free films (print 4754, its first round): every look at a desk there with one person in it, an earlier look at somebody before it, and by its own lines nobody and no thing that came or went. None is from the desk film by which builds are judged.
**Two ways:** `alone`, what they do now; `before`, with what the looks before it said and how long ago, at most three.
**What's right** is what both markers say, neither of whom has seen an answer, this page or the other's marks. Where they part, the line is told apart and counts for nothing.

**Bars, set before any run, each way, two rounds:** of the lines both call "at once" it misses at most 1 in 10 · of those both call "not" it takes at most 1 in 10 for one. Fewer than 15 lines that both call "at once", or more than 20 of 80 on which they part, or more than 8 calls failed: no verdict. Do both ways hold, `alone` is taken, as it's the shorter.
An answer that can't be read counts as no: then the find waits.
*It can't show* whether the look sees such a thing at all, nor how often it comes in a day, nor whether a lamp that lives by it looks alive. The made-up lines are by the same hand as the page."""
import concurrent.futures
import csv
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for

LINES = json.loads((HERE / "lines.json").read_text(encoding="utf-8"))
PAGE = (HERE / "page.md").read_text(encoding="utf-8").rstrip()
WAYS, ROUNDS = ("alone", "before"), 2
MOST_PART = 20


def ago(seconds):
    return f"{seconds} s ago" if seconds < 90 else f"{round(seconds / 60)} min ago"


def earlier(row):
    return "\n".join(f"{ago(seconds)}: {what}" for seconds, what in row["before"])


def asked(way, row):
    page = PAGE.replace("{before}\n", earlier(row) + "\n" if way == "before" else "", 1)
    return [{"role": "user", "content": page.replace("{now}", row["now"], 1)}]


def word(text):
    return {"yes": True, "no": False}.get((re.findall("[a-z]+", (text or "").lower()) or [""])[0])


def run(ask):
    """{"way/round/id": [seconds, text]}; the text is None where nothing came. Two fours in a row without any answer end it."""
    jobs = [(way, turn, row) for turn in range(ROUNDS) for row in LINES for way in WAYS]

    def one(job):
        try:
            return ask(asked(job[0], job[2]))
        except waits_for.FAULTS:
            return 0.0, None
    got, dead = {}, 0
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        for begin in range(0, len(jobs), 4):
            some = jobs[begin:begin + 4]
            answers = list(four.map(one, some))
            got.update({f"{way}/{turn}/{row['id']}": [round(seconds, 2), text] for (way, turn, row), (seconds, text) in zip(some, answers)})
            dead = dead + 1 if all(text is None for _, text in answers) else 0
            if dead == 2:
                print("nothing comes any more: the count ends here")
                break
    return got


def told(got):
    """What can be said before anybody has marked."""
    print(f"| way | says yes, of {ROUNDS * len(LINES)} | otherwise in the second round, of {len(LINES)} | not to be read | failed | seconds, middle | nine in ten |\n|---|---:|---:|---:|---:|---:|---:|")
    for way in WAYS:
        its = {key: value for key, value in got.items() if key.startswith(way + "/")}
        says = {key: word(text) for key, (_, text) in its.items()}
        other = sum(says.get(f"{way}/0/{row['id']}") != says.get(f"{way}/1/{row['id']}") for row in LINES) if ROUNDS > 1 else "-"
        took = sorted(seconds for seconds, text in its.values() if text is not None) or [0]
        failed = ROUNDS * len(LINES) - sum(text is not None for _, text in its.values())
        unread = sum(text is not None and word(text) is None for _, text in its.values())
        print(f"| {way} | {sum(value is True for value in says.values())} | {other} | {unread} | {failed} | {took[len(took) // 2]} | {took[len(took) * 9 // 10]} |")


def marks(path):
    """{id: True or False} of a sheet; every line has to be marked."""
    with open(path, encoding="utf-8", newline="") as file:
        its = {row["id"]: word(row["at once?"]) for row in csv.DictReader(file, delimiter="\t")}
    if set(its) != {row["id"] for row in LINES} or None in its.values():
        raise SystemExit(f"{path}: every line wants a yes or a no")
    return its


def summed(got, first, second):
    both = {key: first[key] for key in first if first[key] == second[key]}
    yes, no = ([key for key, value in both.items() if value is which] for which in (True, False))
    failed = ROUNDS * len(LINES) * len(WAYS) - sum(text is not None for _, text in got.values())
    out, held = {}, []
    for way in WAYS:
        says = lambda key: [word((got.get(f"{way}/{turn}/{key}") or [0, None])[1]) is True for turn in range(ROUNDS)]
        missed, taken = sum(not one for key in yes for one in says(key)), sum(one for key in no for one in says(key))
        out[way] = (missed, taken, [key for key in yes if not all(says(key))], [key for key in no if any(says(key))])
        if missed * 10 <= ROUNDS * len(yes) and taken * 10 <= ROUNDS * len(no):
            held.append(way)
    if len(yes) < 15 or len(LINES) - len(both) > MOST_PART or failed > 8:
        verdict = "no verdict: too few that both call at once, too many on which they part, or too many failed"
    else:
        verdict = f"HELD: {held[0]}" if held else "MISSED"
    return out, yes, no, verdict


def tell(got, first, second):
    out, yes, no, verdict = summed(got, first, second)
    print(f"Both markers: at once {len(yes)}, not {len(no)}, they part on {len(LINES) - len(yes) - len(no)}.\n\n| way | missed, of {ROUNDS * len(yes)} | taken for one, of {ROUNDS * len(no)} |\n|---|---:|---:|")
    for way, (missed, taken, _, _) in out.items():
        print(f"| {way} | {missed} | {taken} |")
    print(f"\n{verdict}\n")
    now = {row["id"]: row["now"] for row in LINES}
    for way, (_, _, lost, wrong) in out.items():
        for what, keys in (("missed", lost), ("taken for one", wrong)):
            for key in keys:
                print(f"- {way}, {what}, {key}: {now[key]}")
    return verdict


def sheet(path):
    with open(path, "w", encoding="utf-8", newline="") as file:
        out = csv.writer(file, delimiter="\t")
        out.writerow(("id", "what they did before", "what they do now", "at once?"))
        out.writerows((row["id"], earlier(row).replace("\n", " | "), row["now"], "") for row in LINES)
    print("For each line: you sit at the same desk with work of your own, and the two of you get on well. Would you look up at what they do now, right then? yes or no in the last column. A lamp's eyes wrote the lines: \"me\" is the lamp.")


def test():
    import contextlib
    import io
    import tempfile
    assert len(LINES) == 80 == len({row["id"] for row in LINES}) and sum(row["id"][0] == "m" for row in LINES) == 42 and all(row["before"] and row["now"] for row in LINES)
    assert (ago(40), ago(600)) == ("40 s ago", "10 min ago") and [word("Yes."), word("no"), word("maybe"), word(None)] == [True, False, None, None]
    for row in LINES:
        alone, before = (asked(way, row)[0]["content"] for way in WAYS)
        assert row["now"] in alone and row["before"][-1][1] in before and " ago: " in before and " ago: " not in alone and "{" not in alone + before
    right = {row["id"]: n < 30 for n, row in enumerate(LINES)}
    of = lambda says: {f"{way}/{turn}/{row['id']}": [0.1, says(way, turn, row["id"])] for way in WAYS for turn in range(ROUNDS) for row in LINES}
    knows = of(lambda way, turn, key: "yes" if right[key] else "no")
    assert summed(knows, right, right)[3] == "HELD: alone"
    assert summed(of(lambda *_: "no"), right, right)[3] == "MISSED" == summed(of(lambda *_: "yes"), right, right)[3]
    assert summed(of(lambda way, turn, key: "no" if way == "alone" else "yes" if right[key] else "no"), right, right)[3] == "HELD: before"
    assert summed(knows, right, {key: n < 9 or n > 75 for n, key in enumerate(right)})[3].startswith("no verdict") and summed({}, right, right)[3].startswith("no verdict")
    with contextlib.redirect_stdout(io.StringIO()) as shown, tempfile.TemporaryDirectory() as folder:
        assert len(run(lambda messages: (0.2, "yes"))) == 320
        def broken(messages):
            raise OSError("x")
        assert len(run(broken)) == 8
        told(knows)
        path = pathlib.Path(folder, "s.tsv")
        sheet(path)
        text = path.read_text(encoding="utf-8")
        assert text.count("\n") == 81
        try:
            marks(path)
            raise AssertionError("an empty sheet was taken")
        except SystemExit:
            pass
        path.write_text("\n".join(line if n == 0 else line.rstrip("\r\n") + "no" for n, line in enumerate(text.splitlines())), encoding="utf-8")
        assert set(marks(path).values()) == {False}
        tell(knows, right, right)
    assert "HELD: alone" in shown.getvalue()
    print("looks_up_at: ok,", len(asked("alone", LINES[0])[0]["content"]), "and", len(asked("before", LINES[0])[0]["content"]), "letters a page, 320 calls")


if __name__ == "__main__":
    given = sys.argv[1:]
    if given == ["--test"]:
        test()
    elif given == ["--dry"]:
        print(asked("before", LINES[0])[0]["content"])
    elif given[:1] == ["sheet"] and len(given) == 2:
        sheet(given[1])
    elif given[:1] == ["ask"] and len(given) == 2:
        answers = run(lambda messages: waits_for.call(messages, 0, 5))
        pathlib.Path(given[1]).write_text(json.dumps(answers, indent=1), encoding="utf-8")
        told(answers)
    elif given[:1] == ["sum"] and len(given) == 4:
        tell(json.loads(pathlib.Path(given[1]).read_text(encoding="utf-8")), marks(given[2]), marks(given[3]))
    else:
        raise SystemExit(__doc__)
