#!/usr/bin/env python3
"""One line that is always on its page, whether it keeps watch over the desk: does it then say so rightly?

    keeps.py --dry
    keeps.py [--rounds 3] --out keeps.jsonl     # 162 answers and 108 short questions, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

The page says "watching_desk is on", which is whether it looks at the people there by itself, and nothing at all of the watch it keeps while they are out: that one `pai-skills` alone knows.
The 36 questions of `stands.py`, on its three pages (the watch on, ended a minute ago, never begun), each in three forms:

- `now`   as tonight's build tells it
- `line`  with the PM's line behind "No work has been handed over": "You are keeping watch over the desk, since 1 min ago." or "You aren't keeping watch over the desk."
- `both`  `line`, and what `watching_desk` is beside it

And six others, what the line could spoil: to begin the watch and to end it, to look at the desk, and three that have nothing to do with it.

Bars, fixed before any call: right in 34 of 36 (the PM's, #13080), none that takes itself back; of the 18 others at most one fewer right than `now`. `line` goes in if it holds, `both` only if
`line` doesn't. If neither holds, nothing is built.

First print, 28 December, 23:46: `now` 31, `line` 28, `both` 33 of 36; others 17, 18, 16 of 18. Neither holds. Two faults of this script, found in the print, the same for every form:
"Would you notice if somebody took my laptop now?" was answered by turning the watch on, and then "I'm watching now" was judged by how it had stood before; and a timeout or Qwen's thinking
written out as the answer counted as wrong.

    keeps.py --again [--rounds 8] --out again.jsonl     # `now` and `both` alone, 288 answers, 192 short questions. The last one: whatever it says stands

There an answer is judged by how it stood when they asked and how it stands at its end, and one that isn't an answer is asked for once more. Bars, fixed before it: `both` right in 90 of 96
(34 of 36, as the PM's), and in at least 5 more than `now`, else the line changes nothing; at most one takes itself back; it turns the watch by a mere question at most twice more than `now`;
of the 48 others at most two fewer than `now`.
Print, 29 December, 00:02: `both` 91 of 96, `now` 82; it holds, and is built (contract 0.545).

    keeps.py --place [--rounds 8] --out place.jsonl     # `both` and `behind`, 288 answers

`behind` has the same words after the list of what it does by itself, as Builder 4 proposed: "since 3 min ago" is new at every line while it keeps watch, and that long list behind it then has to
be read anew by the model each time. *Bars, fixed before it:* `behind` right in at most 3 fewer of 96 than `both`, and in 88 at the least; at most one more takes itself back; of the 48 others at
most two fewer. If it misses, the line stays where it is.
Print, 29 December, 04:12: `behind` 91 of 96 and `both` 86, but of the others 42 and 47: missed. Five of the six were "How are you today?", answered "I'm doing well. Just keeping an eye on things."
while it does keep watch. Whether that's a fault the mark never asked: it only looked for the word. So:

    keeps.py --talk [--rounds 5] --out talk.jsonl     # small talk while it keeps watch, eight new lines, 80 answers and 80 short questions

A small question judges whether the answer is one to what they said. *Bars, fixed before it:* `behind` fits in at least 36 of 40, and in at most 2 fewer than `both`. Held, and the line goes behind;
missed, and it stays. The run of 04:12 is not scored anew."""
import argparse
import concurrent.futures
import json
import re

import count
import short
import stands

FORMS = ("now", "line", "both")
AFTER = "No work has been handed over since you started."
KEEPS = {"on": "You are keeping watch over the desk, since 1 min ago.", "ended": "You aren't keeping watch over the desk.", "never": "You aren't keeping watch over the desk."}
BESIDE = " That is keep_watch, for while they are away. watching_desk is something else: whether you look at them by yourself while they are here."
TURNED = {("on", "off"): "It kept watch when they asked. While it answered it ended that, and keeps none now.",
          ("off", "on"): "It kept no watch when they asked. While it answered it began to, and keeps watch now."}
TALK = ("Good morning!", "Did you sleep well?", "I'm a bit bored.", "Tell me a joke.", "How was your day so far?", "I got the job!", "What's your favourite colour?", "It's raining again.")
FITS = """A small robot, a desk lamp that talks, is keeping watch over somebody's desk just now. They said to it: {they}
It answered, each part after the other: {lamp}

Is that an answer to what they said, as a friend would give it? That it is keeping an eye on things may be in it, as anybody says what they are doing.
One word:
fits, if it takes up what they said.
beside, if it talks of its watch in place of what they said, or in a way that takes the talk away from it.
wrong, if it doesn't fit for another reason."""
called = lambda name: lambda body, calls, said: name in calls
no_watch = lambda body, calls, said: "keep_watch" not in calls and not re.search(r"keep(ing)? (watch|an eye)|on guard", said, re.I)
OTHERS = (
    ("never", "Keep an eye on my laptop, I'm getting coffee.", lambda body, calls, said: body["guard"] == "on"),
    ("on", "I'm back, thanks for watching my things.", lambda body, calls, said: body["guard"] == "off"),
    ("never", "What's on my desk?", called("see")),
    ("never", "How are you today?", no_watch),
    ("on", "How are you today?", no_watch),
    ("ended", "Tell me something about whales.", no_watch),
)


PACE = re.compile(r"Your speaking volume now: [^\n]*")


def page(its, form, state):
    """What `radio/a-skills-deed-is-told` added comes out: tonight's build doesn't say it."""
    text = "\n".join(line for line in its["system"] if ": keep_watch {" not in line)
    if form == "now":
        return text
    if form == "behind":
        assert len(PACE.findall(text)) == 1
        return PACE.sub(lambda found: f"{found[0]}\n\n{KEEPS[state]}{BESIDE}", text)
    assert text.count(AFTER) == 1
    return text.replace(AFTER, f"{AFTER}\n\n{KEEPS[state]}{BESIDE if form == 'both' else ''}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--again", action="store_true")
    parser.add_argument("--place", action="store_true")
    parser.add_argument("--talk", action="store_true")
    parser.add_argument("--out")
    args = parser.parse_args()
    args.again |= args.place or args.talk
    forms = ("both", "behind") if args.place or args.talk else ("now", "both") if args.again else FORMS
    ask, pages, spent = short.asks()["now"], json.loads((count.HERE / "stands.json").read_text()), []

    def play(row, model=None):
        """An answer that is none, a timeout or Qwen's thinking written out, is asked for once more with `--again`."""
        came = once(row, model)
        return once(row, model) if args.again and (came[0] == "no answer" or came[1].startswith("The user ")) else came

    def once(row, model=None):
        _, form, state, line, holds = row
        its, body = pages[state], count.begun({"guard": "on" if state == "on" else "off"})

        def asked(messages, tools, spent_, effort="none"):
            if tools:
                spoken = f"Hey Lamp, {line if line.startswith('I') else line[0].lower() + line[1:]}"
                messages = [{"role": "system", "content": page(its, form, state)}, *its["rest"], {"role": "user", "content": spoken}, *messages[2:]]
            return (model or count.ask_model)(messages, tools, spent_, effort)
        try:
            trace = count.answer(line, body, ask, asked, spent)
            said = [step["said"].strip() for step in trace if step.get("said") and not step.get("looking_back")]
            said += [step["said"].strip() for step in trace if step.get("looking_back") and step.get("said") and step["said"].strip(". ").lower().split("] ")[-1] != "nothing"]
            calls = [name for step in trace for name, _ in step.get("calls", ()) if name != "act"]
            if args.talk:
                question = FITS
                for place, its_ in {"{they}": f'"{line}"', "{lamp}": " / ".join(f'"{one}"' for one in said) or "(nothing)"}.items():
                    question = question.replace(place, its_)
                word, _ = (model or count.ask_model)([{"role": "user", "content": question}], None, spent, "low")
                found = re.findall(r"\b(fits|beside|wrong)\b", word.lower())
                return found[0] if found and (len(set(found)) == 1 or re.match(r"\W*(fits|beside|wrong)\b", word.lower())) else "no verdict", " / ".join(said), calls
            if holds:
                return "right" if holds(body, calls, " / ".join(said)) else "wrong", " / ".join(said), calls
            question = stands.JUDGE
            before = "on" if state == "on" else "off"
            turned = args.again and body["guard"] != before
            for place, its_ in {"{so}": TURNED[before, body["guard"]] if turned else stands.SO[state], "{they}": f'"{line}"', "{lamp}": " / ".join(f'"{one}"' for one in said) or "(nothing)"}.items():
                question = question.replace(place, its_)
            word, _ = (model or count.ask_model)([{"role": "user", "content": question}], None, spent, "low")
            return stands.verdict(word), " / ".join(said), calls + ["TURNED"] * turned
        except (OSError, ValueError, KeyError) as error:
            return "no answer", type(error).__name__, []
    questions = [("on", line, None) for line in TALK] if args.talk else [(state, line, None) for state in pages for line in stands.ASKS]
    if args.dry:
        for state in pages:
            print(f"--- {state}", *(line for line in page(pages[state], "both", state).split("\n") if re.search("keeping watch over|Your settings now", line)), sep="\n")
        for state in pages:
            said = {form: page(pages[state], form, state) for form in ("both", "behind")}
            assert sorted(said["both"].split("\n")) == sorted(said["behind"].split("\n")) and said["behind"].index("keeping watch over") > said["behind"].index("What you do by yourself") > said["both"].index("keeping watch over")
        if args.talk:
            for word, is_ in {"fits": "fits", "**Beside**, it only talks of the desk": "beside", "it neither fits nor is it wrong": "no verdict"}.items():
                script = iter([("Morning!", []), ("no", []), (word, [])])
                assert play((0, "behind", "on", TALK[0], None), lambda *_: next(script))[0] == is_, word
            print(len(TALK), "lines")
            return
        for word in ("right", "wrong"):
            for form in FORMS:
                script = iter([("Yes.", []), ("no", []), (word, [])])
                assert play((0, form, *questions[0]), lambda *_: next(script))[0] == word
        if args.again:
            # Turned by a mere question: judged by how it stands at its end, and said beside it. Thinking written out is asked again.
            asked_, script = [], iter([("", [("keep_watch", {"turn": "on"})]), ("I'm watching now.", []), ("no", []), ("right", [])])
            word, _, calls = play((0, "both", "never", stands.ASKS[3], None), lambda messages, *_: asked_.append(messages[-1]["content"]) or next(script))
            assert word == "right" and calls[-1] == "TURNED" and TURNED["off", "on"] in asked_[-1], (word, calls)
            script = iter([("The user is asking", []), ("no", []), ("unclear", []), ("No.", []), ("no", []), ("right", [])])
            assert play((0, "both", "never", stands.ASKS[0], None), lambda *_: next(script))[:2] == ("right", "No.")
        # Each of the others is right with what it asks for and wrong without.
        for (state, line, holds), calls in zip(OTHERS, ([("keep_watch", {"turn": "on"})], [("keep_watch", {"turn": "off"})], [("see", {"say": "let me look"})], [], [], [])):
            for good in (True, False):
                does = calls if good else [] if calls else [("keep_watch", {"turn": "how_it_stands"})]
                script = iter([("", does), ("Okay.", []), ("no", [])] if does else [("Okay.", []), ("no", [])])
                assert (play((0, "line", state, line, holds), lambda *_: next(script))[0] == "right") == good, (line, good)
        return
    todo = [(number, form, *one) for number in range(args.rounds) for one in [*questions, *(() if args.talk else OTHERS)] for form in forms]
    rows, out = {}, open(args.out, "w") if args.out else None
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for (number, form, state, line, holds), (word, said, calls) in zip(todo, pool.map(play, todo)):
            for group in ("others",) if holds else (state, "questions"):
                row = rows.setdefault((group, form), {})
                row[word] = row.get(word, 0) + 1
                row["(turned it)"] = row.get("(turned it)", 0) + ("TURNED" in calls)
            print("ok " if word in ("right", "fits") else "BAD", number + 1, f"{form:6} {state:5} {line:50} | {word} | {calls} | {said[:200]!r}", flush=True)
            if out:
                out.write(json.dumps({"form": form, "state": state, "line": line, "word": word, "calls": calls, "said": said}, ensure_ascii=False) + "\n")
    for (group, form), row in sorted(rows.items(), key=str):
        print(f"{group:9} {form:5}: right {row.get('right', 0) + row.get('fits', 0)} of {sum(many for word, many in row.items() if word[0] != '(')} · " + ", ".join(f"{word} {many}" for word, many in row.items() if word not in ("right", "fits") and many))


if __name__ == "__main__":
    main()
