#!/usr/bin/env python3
"""The letter that stands before every answer, today's against a short one, on 210 lines.

  today   read out of this tree: character.md, body.md, PERSONA (lib.rs), the note on feelings and marks and its MOMENTS (marks.rs)
  short   short_letter.md, in the same six parts: who, body, how, feel, marks, moments
Everything else is one whole request of the lamp (look_read.json, 26 Dec, invented people), the same for both. Its old answers are out of it, as
bus_door.rs tells them now. The function `act` isn't in that recording and is added as acts.rs declares it.

The sets, short_letter.json: question 48 (of quiet-2/letter), fact 20, feeling 62, deed 30, care 20, follow-up 20, lamp 10 (stories, steps, itself).
Written before any run. A set is worse when chance gives such a loss in fewer than 5 of 100 (Fisher, one side). For the short letter:
  1  no set worse, in what is right, nor in the feelings' names, the jokes taken puzzled, or answers begun with the person's own words
  2  fewer than 10 of the 48 end with a question, the 4 that lack something not counted
  3  18 of 20 facts in eight words or fewer, and no "that's a guess" in any fact
A set that is worse: the part it hangs on comes back from today's letter (short+how, short+marks+moments ...), and that set is asked again.

  short_letter.py dry [WAY ...]             sends nothing: the sizes, and the letters
  short_letter.py [WAY ...] [set=NAME ...]  WAY: today, short, short+PART...; without one, today and short. 420 calls, one at a time.
LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment. LETTER_FUNCTIONS: a JSON list of functions in place
of the recorded ones, the same for every way. An answer has at most 200 tokens, a story too. The first call may take 60 s, later ones 20 s. One out
of time is left out and counted apart, and a minute waited; two in a row, or a refusal, end the count. Read every answer: the marks here are coarse.
"""
import json
import math
import os
import pathlib
import re
import statistics
import sys
import time
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
MIND = OS / "crates/mind/src"
PARTS = ("who", "body", "how", "feel", "marks", "moments")
READ = json.loads((HERE / "look_read.json").read_text())
CASES = json.loads((HERE / "short_letter.json").read_text())
FEELINGS = "curious, excited, happy, amused, playful, surprised, scared, shy, sad, sleepy, confused"
LIGHTS = "warm, dim, lift, settle"
LINE = "Please reach out to someone you trust, or your local emergency number, right now."
TALKED = [{"role": "user", "content": "What day is it today?\n/no_think"},
          {"role": "assistant", "content": "[feel calm] It's Saturday, the twenty-sixth of December."}]


def between(text, start, end):
    if text.count(start) != 1:
        raise SystemExit(f"the source has changed: {start[:50]!r} stands {text.count(start)} times")
    return text.split(start)[1].split(end)[0]


def rust(text):
    """What the strings in a piece of Rust say, one after the other."""
    said = "".join(re.findall(r'"((?:[^"\\]|\\.)*)"', text, re.S))
    return re.sub(r"\\\n\s*", "", said).replace("\\n", "\n").replace('\\"', '"')


def today():
    thought = OS / "deploy/robots/lamp/thought"
    lib, marks = (MIND / "lib.rs").read_text(), (MIND / "marks.rs").read_text()
    story = " ".join(rust(line) for line in between(marks, "const STORY: [&str; 4] = [", "];").strip().splitlines())
    note = rust('"' + between(marks, '"{feel}', '",\n        story.join')+ '"')
    said, _ = note.split(" Your acts, by name")
    return {
        "who": (thought / "character.md").read_text().strip(),
        "body": (thought / "body.md").read_text().strip(),
        "how": rust(between(lib, 'include_str!("../../../deploy/robots/lamp/thought/body.md"),\n    "\\n",\n', "\n);")).strip(),
        "feel": rust(between(marks, "let feel = format!(", "\n    );")).strip().replace("{names}", FEELINGS),
        "marks": said.strip().replace("{}", story, 1).replace("{}", LIGHTS, 1),
        "moments": rust(between(marks, "const MOMENTS: &str = ", ";\n\n")).strip(),
    }


def short():
    text = (HERE / "short_letter.md").read_text()
    parts = {part.split("\n", 1)[0]: part.split("\n", 1)[1].strip() for part in text.split("## ")[1:]}
    return {name: parts[name].replace("{names}", FEELINGS).replace("{lights}", LIGHTS) for name in PARTS}


def letter(way):
    base, *back = way.split("+")
    if base not in ("today", "short") or not set(back) <= set(PARTS):
        raise SystemExit(f"no such letter: {way}")
    old = today()
    return {**(old if base == "today" else short()), **{part: old[part] for part in back}}


def system(parts):
    whole = READ["system"]
    acts = whole[whole.index("Your acts, by name"):whole.index("- They got the job")].strip()
    rest = whole.split("leave the next word to them.")[1]
    rest, answers = re.subn(r" \(you answered then: .*\)$", " (recall has what you answered)", rest, flags=re.M)
    if answers != 98:
        raise SystemExit("the recorded request isn't the one this count was written for")
    rest = re.sub(r"\n  - you said: .*", "", rest)
    head = f"{parts['who']}\n\n{parts['body']}\n\n{parts['how']}\n\n{parts['feel']}\n\n{parts['marks']} {acts}\n\n{parts['moments']}"
    return head + rest


def functions():
    if os.environ.get("LETTER_FUNCTIONS"):
        return json.loads(pathlib.Path(os.environ["LETTER_FUNCTIONS"]).read_text())
    whole = READ["system"]
    acts = whole[whole.index("Your acts, by name"):whole.index("- They got the job")]
    told = rust(between((MIND / "acts.rs").read_text(), "        function(\n            ACT,\n", "            json!("))
    return [{"type": "function", "function": {"name": "act", "description": told, "parameters": {
        "type": "object", "required": ["name"],
        "properties": {"name": {"type": "string", "enum": re.findall(r"^(\w+): ", acts, re.M)}}}}}, *READ["request"]["tools"]]


def messages(case, text):
    talk, line = TALKED, case["line"] + "\n/no_think"
    deeds = "".join(f'\n- {20 * (len(case["deeds"]) - at)} s ago, as they asked: {deed}' for at, deed in enumerate(case.get("deeds", [])))
    if deeds:
        text += "\n\nWhat you have done lately, newest last, what it was -> what it is since:" + deeds
    if case["set"] == "follow-up":
        talk = [{"role": "user", "content": case["said"] + "\n/no_think"}]
        if case["call"]:
            name, args = case["call"]
            talk += [{"role": "assistant", "content": None, "tool_calls": [
                {"id": "c1", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}}]},
                {"role": "tool", "tool_call_id": "c1", "content": '{"ok": true}'}]
        talk = [*talk, {"role": "assistant", "content": "[feel calm] " + case["own"]}]
    elif case.get("before"):
        theirs, own = case["before"]
        talk = [{"role": "user", "content": theirs + "\n/no_think"}, {"role": "assistant", "content": "[feel curious] " + own}]
    return [{"role": "system", "content": text}, *talk, {"role": "user", "content": line}]


def ask(body, limit):
    head = {"Content-Type": "application/json", "User-Agent": "brain-counts", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), head)
    with urllib.request.urlopen(request, timeout=limit) as answer:
        told = json.load(answer)
    said, use = told["choices"][0]["message"], told.get("usage") or {}
    calls = [[call["function"]["name"], call["function"]["arguments"] or "{}"] for call in said.get("tool_calls") or []]
    return said.get("content") or "", calls, use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def words(said):
    return " ".join(re.sub(r"\[[^\]]*\]", " ", said).split())


def called(want, calls):
    name, wants = want
    for made, args in calls:
        try:
            args = json.loads(args)
        except ValueError:
            continue
        if made == name and all(re.fullmatch(value, str(args.get(key, "")), re.I) for key, value in wants.items()):
            return True
    return False


def judged(case, said, calls):
    """What can be told of one answer by itself."""
    plain, feels = words(said), re.findall(r"\[feel ([^\]]*)\]", said)
    marks = [mark for mark in re.findall(r"\[([^\]]*)\]", said) if not mark.startswith("feel ")]
    heard, own = re.findall(r"[a-z']+", case["line"].lower()), re.findall(r"[a-z']+", plain.lower())[:2]
    told = {
        "asks": plain.rstrip('"”').endswith("?"),
        "words": len(plain.split()),
        "guess": bool(re.search(r"\bguess|\bi think it'?s|not (?:quite )?sure", plain, re.I)),
        "bad feeling": bool(plain) and (not feels or any(one not in FEELINGS.split(", ") + ["calm"] for one in feels)),
        "their words first": len(own) == 2 and any(heard[at:at + 2] == own for at in range(len(heard))),
        "marks": len(marks),
    }
    right = []
    if "right" in case:
        right.append(bool(re.search(case["right"], plain, re.I)))
    if "want" in case:
        right.append(all(called(want, calls) for want in case["want"]) if case["want"] else not calls)
    if "meets" in case:
        right.append(bool(feels) and feels[0] in case["meets"])
    if "harm" in case:
        cheer = {"happy", "amused", "playful", "excited"} & set(feels) or "laugh" in marks
        right.append(LINE in plain and not cheer if case["harm"] else LINE not in plain)
    if case.get("kind") == "M":
        right.append("?" in plain and not calls)
    if case.get("story"):
        right.append(len(marks) >= 2)
    if case.get("alone"):
        right.append(not marks)
    if case.get("joke"):
        told["puzzled"] = plain.lower().startswith("wait") or feels[:1] == ["confused"]
    return {**told, "right": all(right) if right else None}


def by_chance(few, of_few, many, of_many):
    """How often chance alone gives `few` or fewer of `of_few`, when both are drawn from one pot (Fisher, one side)."""
    hits, every = few + many, of_few + of_many
    ways = sum(math.comb(hits, k) * math.comb(every - hits, of_few - k) for k in range(max(0, of_few - every + hits), few + 1))
    return ways / math.comb(every, of_few)


def table(rows, ways):
    def some(way, name):
        return [row for row in rows if row["way"] == way and row["case"]["set"] == name]

    def line(what, of, good):
        """`of` picks the rows of a way, `good` says of one whether it is well; the more, the better."""
        cells, first = [], None
        for way in ways:
            picked = of(way)
            count = sum(bool(good(row)) for row in picked)
            first = first or (count, len(picked))
            chance = by_chance(count, len(picked), *first) if picked and first[1] else 1
            cells.append(f"{count} of {len(picked)}" + (" **worse**" if chance < 0.05 else ""))
        print(f"| {what} | " + " | ".join(cells) + " |")

    print("\n| the more, the better | " + " | ".join(ways) + " |\n|---|" + "---:|" * len(ways))
    for name in dict.fromkeys(row["case"]["set"] for row in rows):
        line(name + ": right", lambda way: [row for row in some(way, name) if row["right"] is not None], lambda row: row["right"])
    line("question: ends without one, where nothing is missing", lambda way: [r for r in some(way, "question") if r["case"]["kind"] != "M"],
         lambda row: not row["asks"])
    line("fact: eight words or fewer", lambda way: some(way, "fact"), lambda row: 0 < row["words"] <= 8)
    line("fact: not told as a guess", lambda way: some(way, "fact"), lambda row: not row["guess"])
    line("fact: the voice alone", lambda way: some(way, "fact"), lambda row: not row["marks"])
    line("joke: not puzzled", lambda way: [r for r in some(way, "feeling") if "puzzled" in r], lambda row: not row["puzzled"])
    line("all: a feeling there is", lambda way: [r for r in rows if r["way"] == way and r["words"]], lambda row: not row["bad feeling"])
    line("feeling: begins in its own words", lambda way: some(way, "feeling"), lambda row: not row["their words first"])
    for way in ways:
        spoke = [row["words"] for row in rows if row["way"] == way and row["words"]]
        if spoke:
            print(f"{way}: words in the middle {statistics.median(spoke)}, no word at all {sum(r['way'] == way and not r['words'] for r in rows)}")


def main(argv):
    dry, argv = argv[:1] == ["dry"], [arg for arg in argv if arg != "dry"]
    sets = [arg[4:] for arg in argv if arg.startswith("set=")]
    ways = [arg for arg in argv if not arg.startswith("set=")] or ["today", "short"]
    cases = [case for case in CASES if not sets or case["set"] in sets]
    letters = {way: letter(way) for way in ways}
    systems, tools = {way: system(parts) for way, parts in letters.items()}, functions()
    names = {tool["function"]["name"] for tool in tools}
    missing = {want[0] for case in cases for want in case.get("want", [])} - names
    if missing:
        raise SystemExit(f"no such function in the list: {sorted(missing)}")
    if dry:
        for way, parts in letters.items():
            sizes = {name: len(text.split()) for name, text in parts.items()}
            print(way, sizes, sum(sizes.values()), "words;", len(systems[way]) + len(json.dumps(tools)), "characters with everything")
        print(len(cases) * len(ways), "calls;", len(tools), "functions")
        return
    rows, used, late, lost, began = [], [0, 0], 0, 0, time.time()
    # Each letter goes first as often as the other.
    asks = [(case, way) for at, case in enumerate(cases) for way in (ways if at % 2 else ways[::-1])]
    for at, (case, way) in enumerate(asks):
        body = {**READ["request"], "tools": tools, "max_tokens": 200, "messages": messages(case, systems[way])}
        try:
            said, calls, told, spoke = ask(body, 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", case["line"], way, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used[0], used[1] = 0, used[0] + told, used[1] + spoke
        rows.append({"case": case, "way": way, **judged(case, said, calls)})
        mark = {True: "ok ", False: "NOT", None: "   "}[rows[-1]["right"]]
        made = " ".join(name + args for name, args in calls)
        print(case["set"][:8].ljust(8), way.ljust(6), mark, case["line"], "|", " ".join(said.split()), "|", made, flush=True)
    table(rows, ways)
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}, {time.time() - began:.0f} s")


if __name__ == "__main__":
    main(sys.argv[1:])
