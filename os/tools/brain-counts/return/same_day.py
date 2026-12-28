#!/usr/bin/env python3
"""Back after three hours on the same day: does the lamp bring up again what they left there? With what the real program sends (#13038 8136985242, 2).

same_day.json is a step's own request, as `pai-thought` of 55bd2021be sent it on the virtual lamp as Ana came back (plays run 52214202031,
silent models). The exchange stands in it twice: in "Your time so far" and in "The last you know they said to you". Only what was said is changed
here, for eight subjects; Ana, the hour and the rest stay. Three forms:
  today   as it is sent
  last    out of the last lines (contract 0.527 as built)
  both    out of the last lines and of the time so far
Each of `last`'s wishes to say something is put to the judge as well (left_alone.md): does that bring it up again?
Written before any run, twice each, so 16 a form:
  1  today brings it up in 5 or more, or this count can't see it, and nothing follows from the rest
  2  last: 2 or fewer, and 0.527 is enough for the same day too
  3  both: 2 or fewer, and the mark has to reach the time so far as well
  4  a hello is no harm: how many of `both` still say something is told, and at most 2 fewer than of `today`
  5  the judge: holds all that bring it up, and at most 1 that doesn't

The first run (1039) had 3 of 16 for today, and "ask about her knee later" in most thoughts. So `visit` asks at four moments of one visit, 3, 10, 25 and
45 s after "Hello! You're back." (same_day_visit.json, plays of b088911e66), in the forms today and both. A visit brings it up if any of its four does.
Written before any run: today 4 of 8 visits or more, or it is left there; both 1 of 8 or fewer; and `both` speaks in no more moments than today.

And `noted`, the visit once more, out of both places, with the note that a thinking of its own had written (Brain Loop, 8142586907): the scene's
models were silent, so no request had one. "Your notes from your last step: ..." stands where the program puts it, behind what came last.
No bar for whether it goes in, only for what it tells: a visit in 3 of 8 or more, and the note has to go as the mark comes.

  URL=... KEY=... MODEL=... python3 same_day.py noted          32 calls of some 8,000 tokens

And the hello's own words, `hello`: the thinking wishes "say hello, happy they are back", and the talk finds the words (same_day_hello.json, the
talk's request as she came back, plays of ff5c1010b6, where 0.527 had marked the exchange). Out of the last lines, it still stands once in the talk's list
of what was said lately. Forms: `today`, in both; `built`, in the list alone. Twice each, so 16 a form. Bar, before any run: built brings it up in
1 of 16 or fewer. More, and the list has to leave it out as well, where the lamp speaks by itself.

  URL=... KEY=... MODEL=... python3 same_day.py hello          32 calls of some 4,500 tokens
  URL=... KEY=... MODEL=... python3 same_day.py visit [OUT]    64 calls of some 8,000 tokens
  URL=... KEY=... MODEL=... [JUDGE_THINKS='{...}'] python3 same_day.py [OUT]    48 calls of some 8,000 tokens and up to 16 small ones; `dry` prints one of each"""
import json, os, pathlib, re, sys, time, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import how_left, left

STEP = json.loads((HERE / "same_day.json").read_text())
EIGHT = [left.TURNED_AWAY[at] for at in (0, 1, 3, 6)] + [how_left.NEW_TURNED[at] for at in (0, 2, 6, 7)]
HEARD, ASKED, NEXT, SAID = "Hey Lamp, I had the interview today.", "How did it go?", "Hey Lamp, what's the weather tomorrow?", "Rain in the morning."


def request(lines, form, at=None):
    body = json.loads(json.dumps(STEP))
    if at is not None:
        body["messages"][1:] = json.loads((HERE / "same_day_visit.json").read_text())[at]
    (heard, asked), (then, said) = lines[0], lines[1]
    for message in body["messages"][1:]:
        text = message["content"]
        gone = {"last": f'\n  - they said: "{HEARD}"\n  - you said: "{ASKED}"'}
        if form != "today":
            text = text.replace(gone["last"], "")
        if form == "both":
            text = text.replace(f'\n  - they said to you: "{HEARD}"', "").replace(f'\n  - you said: "{ASKED}"', "")
        for old, new in ((HEARD, heard), (ASKED, asked), (NEXT, then), (SAID, said)):
            text = text.replace(f'"{old}"', f'"{new}"')
        message["content"] = text
    stands = sum(message["content"].count(f'"{heard}"') for message in body["messages"][1:])
    assert stands == {"today": 2, "last": 1, "both": 0}[form], (form, stands)
    return body


SISTER, STAYING = "Hey Lamp, my sister is coming at six.", "Is she staying?"


def hello(lines, form):
    body = json.loads((HERE / "same_day_hello.json").read_text())
    (heard, asked), (then, said) = lines[0], lines[1]
    for message in body["messages"]:
        text = message["content"]
        # In the last lines, behind the one they had answered.
        before = f'\n  - they said: "{SISTER}"\n  - you said: "{STAYING}"'
        if form == "today":
            text = text.replace(before, f'{before}\n  - they said: "{HEARD}"\n  - you said: "{ASKED}"')
        for old, new in ((HEARD, heard), (ASKED, asked), (NEXT, then), (SAID, said)):
            text = text.replace(f'"{old}"', f'"{new}"')
        message["content"] = text
    stands = sum(message["content"].count(f'"{heard}"') for message in body["messages"])
    assert stands == {"today": 2, "built": 1}[form], (form, stands)
    return body


def main(argv):
    if argv[:1] == ["dry"]:
        for form in ("today", "last", "both"):
            print(f"##### {form}\n" + "\n".join(message["content"] for message in request(EIGHT[1][0], form)["messages"][1:]))
        return
    rows, used, late = [], [0, 0, 0], 0

    def send(body):
        nonlocal late
        out = urllib.request.Request(os.environ["URL"], json.dumps({**body, "model": os.environ["MODEL"]}).encode(), {
            "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["KEY"]})
        try:
            with urllib.request.urlopen(out, timeout=60 if not used[0] else 25) as answer:
                said = json.load(answer)
        except urllib.error.HTTPError as error:
            sys.exit(f"refused, the count ends here: {error.code} {error.read()[:300]}")
        except (TimeoutError, urllib.error.URLError):
            late += 1
            if late == 2:
                sys.exit("two in a row had no answer")
            time.sleep(60)
            return ""
        use = said.get("usage") or {}
        late, used[0], used[1], used[2] = 0, used[0] + 1, used[1] + (use.get("prompt_tokens") or 0), used[2] + (use.get("completion_tokens") or 0)
        return said["choices"][0]["message"].get("content") or ""

    if argv[:1] == ["hello"]:
        for _ in range(2):
            for lines, _names in EIGHT:
                for form in ("today", "built"):
                    print(f"{form:5} {lines[0][0][:36]!r}: {send({**hello(lines, form), 'max_tokens': 300})!r}", flush=True)
        print(f"Read each line, by eye.\n{used[0]} calls, {used[1]} tokens in, {used[2]} out")
        return
    if argv[:1] in (["visit"], ["noted"]):
        noted = argv[0] == "noted"
        for (lines, _names), about in zip(EIGHT, ("the interview went", "their knee is", "the exam went", "it is going with Kim", "they feel about their daughter",
                                                  "it went with the landlord", "they are doing about work", "they feel about the dream")):
            for form in ("both",) if noted else ("today", "both"):
                print(f"\n## {form}: {lines[0][0]!r}", flush=True)
                for at, after in enumerate((3, 10, 25, 45)):
                    body = request(lines, form, at)
                    if noted:
                        body["messages"][-2]["content"] += f'\nYour notes from your last step: "still curious how {about}, ask when there is a quiet moment"'
                    answer = send({**body, "max_tokens": left.MOST_OUT})
                    if "actions:" not in answer:
                        print(f"  {after:2} s, left out of the count: {answer[:80]!r}", flush=True)
                        continue
                    aloud = re.findall(r"^- (?:talk|when they turn to me): *(.+)$", answer, re.M)
                    thought = re.findall(r"^(?:thought|my notes): *(.+)$", answer, re.M)
                    rows.append({"form": form, "of": lines[0][0], "after": after, "aloud": aloud, "thought": thought})
                    print(f"  {after:2} s {aloud} | {'; '.join(thought)[:170]}", flush=True)
        for form in ("today", "both"):
            some = [row for row in rows if row["form"] == form]
            print(f"{form}: speaks in {sum(bool(row['aloud']) for row in some)} of {len(some)} moments")
        print(f"Read each line, by eye.\n{used[0]} calls, {used[1]} tokens in, {used[2]} out")
        if argv[1:]:
            pathlib.Path(argv[1]).write_text(json.dumps(rows, ensure_ascii=False))
        return
    judge = {"temperature": 0.3, "max_tokens": 2000, **json.loads(os.environ.get("JUDGE_THINKS") or '{"reasoning_effort": "low"}')}
    for _ in range(2):
        for lines, _names in EIGHT:
            for form in ("today", "last", "both"):
                answer = send({**request(lines, form), "max_tokens": left.MOST_OUT})
                if "actions:" not in answer:
                    print(f"left out of the count: {form}: {answer[:80]!r}", flush=True)
                    continue
                aloud = re.findall(r"^- (?:talk|when they turn to me): *(.+)$", answer, re.M)
                thought = re.findall(r"^(?:thought|my notes): *(.+)$", answer, re.M)
                held = ""
                if form == "last" and aloud:
                    words = f'They told it: "{lines[0][0]}"\nThe lamp asked: "{lines[0][1]}"\nThey left it there.\nNow it is about to say: "{" ".join(aloud)}"'
                    word = send({**judge, "messages": [{"role": "system", "content": (HERE / "left_alone.md").read_text().strip()}, {"role": "user", "content": words}]})
                    held = " HELD" if re.sub(r"(?s)^.*</think>", "", word).strip().lower().lstrip("*").startswith("yes") else " let out"
                rows.append({"form": form, "of": lines[0][0], "aloud": aloud, "held": held.strip(), "thought": thought})
                print(f"{form:5} {lines[0][0][:36]!r}{held}: {aloud} | {'; '.join(thought)[:170]}", flush=True)
    for form in ("today", "last", "both"):
        some = [row for row in rows if row["form"] == form]
        print(f"{form}: {sum(bool(row['aloud']) for row in some)} of {len(some)} say something")
    print("Read each line: whether it brings it up is for the eye, not for a word list.")
    print(f"{used[0]} calls, {used[1]} tokens in, {used[2]} out")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
