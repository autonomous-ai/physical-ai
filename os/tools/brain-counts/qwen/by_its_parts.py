#!/usr/bin/env python3
"""Of what does a thought's text consist, and what of it does a thought ever take up? (The PM, 8212562865 on #13196: our Qwen forgets a text within half a minute, so each thought behind the gate is read anew, all of it.)

    by_its_parts.py RECORD --from "2026-12-30 12:40" --to "2026-12-30 13:11" [--files FOLDER]
    by_its_parts.py --test

From the lamp's own record; no model. **No word anybody said or thought is printed:** a line of the moment goes by its first words only where these stand in the program's own source, else as "words of its own".
The parts: the four files of the opening, the lists of the skills and of its acts, which the program sets behind them, what memory gives of the day, the page of what was, the time so far, the newest entry with its notes, and the moment line by line.
- *tokens*: letters over 4.2, about. The service counts whole asks, never parts
- *in*: of 100 thoughts, how many had it; *other than before*: of these, in how many it differed from the same part in the thought before
- *taken up*: of these, in how many the answer has a word of five letters or more that stands in this part and in no other of the same page. **A pointer and no proof, and only one way:** a manner that is followed leaves no word behind, and a word may come by chance. So "never" is a reason to look, not to cut
--files: the `os` folder of the lamp's build, where this checkout has another opening than the lamp had.
What is written into the answer's own form (`seeing:`, `thought:`) is left out."""
import collections, functools, json, pathlib, re, sys, tempfile  # noqa: E401

import what_it_sees as sees
from what_it_sees import with_me

OS = pathlib.Path(__file__).resolve().parents[3]
FILES = ("character", "steps", "manners", "record")
A_TOKEN = 4.2
ACTS = "Your acts, by name, and what each shows:\n"
NAME = re.compile(r"(?m)^\W*([a-z][a-z0-9_.-]{2,})")
WORD = re.compile(r"[^\W\d_]{5,}")


@functools.lru_cache(None)
def source():
    return " ".join(re.sub(r'\\\n\s*', "", path.read_text(encoding="utf-8")) for path in sorted((OS / "crates/thought/src").glob("*.rs")) if path.name != "tests.rs")


@functools.lru_cache(None)
def kind_of(line):
    """The first words of a moment's line, as far as the program itself writes them; at least two, or it is nobody's to print."""
    words = line.split()
    for n in range(min(len(words), 5), 1, -1):
        start = " ".join(words[:n])
        if f'"{start}' in source() or f"\\n{start}" in source():
            return f"the moment: {start} …"
    return "the moment: words of its own"


def add(parts, name, text):
    if text.strip():
        parts[name] = parts.get(name, "") + text + "\n"


def parts_of(messages, files):
    out = {}
    system, users = messages[0], messages[1:]
    page = system.find("\n\nYour page of what was")
    if page >= 0:
        add(out, "the page of what was", system[page:])
        system = system[:page]
    # The record closes the opening but for the two lists, which `main.rs` sets behind it (`with_skills`, `with_acts`).
    record = system.find(files["record"])
    if record >= 0:
        end = record + len(files["record"])
        skills, heading, acts = system[end:].partition(ACTS)
        add(out, "the list of its skills", skills)
        add(out, "the list of its acts", heading + acts)
        system = system[:end]
    for name in FILES:
        text = files[name]
        if text in system:
            add(out, f"{name}.md", text)
            system = system.replace(text, "\0", 1)
    # What is left of the opening: the character somebody wished, what memory gives, or, where a file isn't found, that file and the lists too.
    for rest in system.split("\0"):
        if rest.strip():
            what = "memory: the earlier page" if "Your most recent earlier page" in rest else "memory: what they asked, or a character wished"
            add(out, what, rest)
    if len(users) > 2:
        add(out, "the time so far", users[0])
    if len(users) > 1:
        newest, _, notes = users[-2].partition("\nYour notes from your last step:")
        add(out, "the newest entry", newest)
        add(out, "its notes from the last step", notes)
    name = None
    for line in users[-1].splitlines() if users else ():
        # What is indented belongs to the line above it.
        if name is None or not line[:1].isspace():
            name = kind_of(line)
        add(out, name, line)
    return out


def thoughts(record, since, until):
    parts, asked, answered = {}, {}, {}
    for row in with_me.rows(record):
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("what") == "part":
            parts[row["is"]] = row.get("text") or ""
        elif row.get("by") != "stream" or facts.get("round", 1) != 1 or not name:
            continue
        elif row.get("what") == "asked" and facts.get("cause") in ("clock", "change") and since <= row["at_ms"] < until:
            asked.setdefault(name, (row["at_ms"], with_me.of(row, "words", "messages") or []))
        elif row.get("what") == "answered" and facts.get("ended") == "whole":
            answered.setdefault(name, with_me.of(row, "words", "text") or "")

    def text(content):
        if isinstance(content, dict):
            return parts[content["part"]] if "part" in content else content.get("text") or ""
        return content or "" if isinstance(content, str) or not content else "\n".join(map(text, content))
    out, missing = [], 0
    for name, (at, messages) in sorted(asked.items(), key=lambda one: one[1][0]):
        if name not in answered or not messages:
            continue
        try:
            out.append(([text(one.get("content")) for one in messages], answered[name]))
        except KeyError:
            missing += 1
    return out, missing


def tell(found, missing, files):
    if len(found) < 100:
        print(f"{len(found)} whole thoughts: too few to say")
        return None
    seen = collections.defaultdict(lambda: {"in": 0, "letters": 0, "other": 0, "taken": 0})
    before, every, some = {}, 0, 0
    for messages, answer in found:
        parts = parts_of(messages, files)
        said = set(WORD.findall(re.sub(r"(?m)^[\w ]+:", " ", answer).lower()))
        words = {name: set(WORD.findall(text.lower())) for name, text in parts.items()}
        of = collections.Counter(word for its in words.values() for word in its)
        any_one = False
        for name, text in parts.items():
            one = seen[name]
            one["in"] += 1
            one["letters"] += len(text)
            one["other"] += before.get(name) != text
            taken = any(of[word] == 1 for word in said & words[name])
            one["taken"] += taken
            any_one |= taken
        some += any_one
        every += sum(map(len, parts.values()))
        before = parts
    n = len(found)
    print(f"{n} whole thoughts, {every / n:,.0f} letters each, about {every / n / A_TOKEN:,.0f} tokens without the pictures; {missing} left out, as a part of theirs is missing; in {some} the answer takes up something of the page\n")
    missed = [name for name in FILES if f"{name}.md" not in seen]
    if missed:
        print(f"*Not found as they are in this checkout: {', '.join(missed)}. They stand under \"memory\" then: run it on the lamp's build.*\n")
    print("| part | letters, over all thoughts | tokens, about | of 100 of the page | in, of 100 | other than before, of 100 | taken up, of 100 |\n|---|---:|---:|---:|---:|---:|---:|")
    small = {"in": 0, "letters": 0}
    lists = {name: set(NAME.findall(before[name])) for name in ("the list of its acts", "the list of its skills") if name in before}
    for name, one in sorted(seen.items(), key=lambda item: -item[1]["letters"]):
        share = 100 * one["letters"] / every
        if share < 0.3:
            small["in"] += 1
            small["letters"] += one["letters"]
            continue
        print(f"| {name} | {one['letters'] / n:,.0f} | {one['letters'] / n / A_TOKEN:,.0f} | {share:.1f} | {100 * one['in'] / n:.0f} | {100 * one['other'] / one['in']:.0f} | {100 * one['taken'] / one['in']:.0f} |")
    if small["in"]:
        print(f"| *{small['in']} kinds of line under 0.3 of 100 each* | {small['letters'] / n:,.0f} | {small['letters'] / n / A_TOKEN:,.0f} | {100 * small['letters'] / every:.1f} | | | |")
    for name, names in lists.items():
        used = {one for one in names if any(re.search(rf"(?<![\w.]){re.escape(one)}(?!\w)", answer) for _, answer in found)}
        print(f"\n- {name}: {len(names)} names, {len(used)} of them stand in any of the {n} answers")
        seen[name]["names"] = (len(names), len(used))
    return seen


def the_files(root=OS):
    return {name: (root / f"deploy/robots/lamp/thought/{name}.md").read_text(encoding="utf-8").strip() for name in FILES}


def test():
    files = the_files()
    opening = "\n\n".join([files["character"], files["steps"], files["manners"], "What somebody here asked of you, and it holds: quietly please", files["record"], "Skills:\n- sip-of-water: drink", "Your acts, by name, and what each shows:\nact.nod: yes\nact.shake: no\nact.bow: hello"]) + "\n\nYour page of what was, from 9:00 to 10:00:\nsomebody watered the geraniums"
    found = []
    for n in range(120):
        moment = f"A new moment (clock).\nIt is 14:{n % 60:02d} on Tuesday.\nZanzibar whispered something private.\n  - and more of it"
        found.append(([opening, "Your time so far, oldest first:\nAt 9:00: a kettle", f"At 9:{n}: a newcomer\nYour notes from your last step: \"umbrella\"", moment], "seeing: a desk\nthought: those geraniums" if n % 2 else "thought: an umbrella, zanzibar\nactions: act.nod"))
    import contextlib, io  # noqa: E401
    told = io.StringIO()
    with contextlib.redirect_stdout(told):
        seen = tell(found, 0, files)
    text = told.getvalue()
    assert "anzibar" not in text and "geranium" not in text.lower() and "umbrella" not in text, "a word of somebody's is printed"
    assert {f"{name}.md" for name in FILES} <= set(seen) and seen["the page of what was"]["taken"] == 60 and seen["its notes from the last step"]["taken"] == 60, dict(seen)
    assert seen["the moment: words of its own"]["taken"] == 60 and seen["manners.md"]["other"] == 1 and seen["the newest entry"]["other"] == 120
    assert any(name.startswith("the moment: A new moment") for name in seen) and "memory: what they asked, or a character wished" in seen
    assert seen["the list of its acts"]["names"] == (3, 1) and "names" in seen["the list of its skills"], (seen["the list of its acts"], seen["the list of its skills"])
    # Every letter of the page is in one part and no more.
    whole = sum(len(re.sub(r"\s", "", one)) for one in found[0][0]) - len(re.sub(r"\s", "", "\nYour notes from your last step:"))
    assert sum(len(re.sub(r"\s", "", one)) for one in parts_of(found[0][0], files).values()) == whole
    assert tell(found[:20], 0, files) is None
    rows = [{"what": "part", "is": "p", "text": "x"}, {"by": "stream", "id": "a", "at_ms": 5, "what": "asked", "facts": {"cause": "clock"}, "words": {"messages": [{"content": {"part": "p"}}, {"content": [{"text": "A new moment"}]}]}}, {"by": "stream", "id": "a", "at_ms": 6, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": "y"}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        assert thoughts(folder, 0, 10) == ([(["x", "A new moment"], "y")], 0)
    print(text + "\ntest: green")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        since, until = sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00")
        root = pathlib.Path(sys.argv[sys.argv.index("--files") + 1]) if "--files" in sys.argv else OS
        tell(*thoughts(sys.argv[1], since, until), the_files(root))
