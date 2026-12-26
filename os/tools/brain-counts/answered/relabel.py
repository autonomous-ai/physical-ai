#!/usr/bin/env python3
"""The thinking's own requests, as they were and with one more fact: which of the lamp's words answered a person.

Today everything the lamp said is told to the thinking as `you said: "..."`, its voice's answers and its own remarks alike, though
`voice/line` says which it was (`answers`: the line it was said to). This writes each request three times, so that a model can be asked
before anything is built:

- `as it was`
- `answered`: each answer as one, with the line it was said to, `you answered "How many legs has a spider?": "Eight."`
- `and since`: the same, and where the last it said was an answer, "You spoke last, 1 s ago, and nobody has answered yet." is
  "You answered them, 1 s ago, and nobody has said anything since."

    relabel.py REQUESTS.jsonl > FORMS.jsonl     # one request a line, `messages` at its top or under `body`
    relabel.py --cases                          # moments.jsonl beside this file: the quiz and the game of a virtual lamp
    relabel.py --waits                          # the game alone, as it was and told what the talk waits for (contract 0.388)
    relabel.py --test

`moments.jsonl` has the thinking's own requests out of two plays of the virtual lamp (build 6-k, runs 51924445378 and 51925248351; every
word in them is invented): `quiz`, the step right after each of twelve answers, with a remark of its own once before; `waits`, the step
right after what the talk said to open a game, or to go on with it, and one some 8 s later, while the person thinks; `over`, the step
right after a game's end.

A request of a run has no `voice/line` beside it, so the answers are found by order: the lamp's first words after a line said to it.
"""
import copy
import json
import os
import re
import sys

ROW = re.compile(r"^(?P<lead>\s*- (?:.{0,40}? ago, )?)(?P<who>they said to you|you said): ")

OWN = re.compile(r"^\s*- (?:.{0,40}? ago, )?you (?P<how>said|answered)\b")
SPOKE_LAST = re.compile(r"You spoke last, ([^,\n]+), and nobody has answered yet\.")


def told(text, open_line=None):
    """The text with the lamp's answers named as such, how many, and the line that still waits for its answer."""
    rows, found = text.split("\n"), 0
    for at, row in enumerate(rows):
        match = ROW.match(row)
        if not match:
            continue
        if match["who"] == "they said to you":
            open_line = row[match.end():]
        elif open_line:
            rows[at] = f"{match['lead']}you answered {open_line}: {row[match.end():]}"
            found, open_line = found + 1, None
    return "\n".join(rows), found, open_line


def with_answers(request, since=False):
    """The request with its answers named, through all its messages in order, and how many. `since`: the line on who spoke last too."""
    request, found, open_line, answer = copy.deepcopy(request), 0, None, False
    for message in request.get("body", request).get("messages") or []:
        if message.get("role") != "user":
            continue
        content = message["content"]
        for part in content if isinstance(content, list) else [message]:
            key = "text" if isinstance(content, list) else "content"
            if isinstance(part.get(key), str):
                part[key], more, open_line = told(part[key], open_line)
                found += more
                last = [row for row in part[key].split("\n") if OWN.match(row)]
                answer = OWN.match(last[-1])["how"] == "answered" if last else answer
                if since and answer:
                    part[key] = SPOKE_LAST.sub(r"You answered them, \1, and nobody has said anything since.", part[key])
    return request, found


# What the talk waits for in each game, as `waits_for.what` has it, by how the case begins.
WAITS = {"animal: guess": "their first guess", "animal": "their next guess", "number": "whether seven is right", "riddle": "their answer to the riddle"}
NEW = re.compile(r"^(Nothing new since your last step|Nothing heard or happened since)", re.M)
QUIET = re.compile(r"Nothing new since your last step \(([^)]*)\)\.")
PAN = 'What you see now: a pan on the desk is on fire, flames as high as his hand\n'


def newest(request):
    message = request["messages"][-1]
    return (message, "content") if isinstance(message["content"], str) else (message["content"][0], "text")


# The same with what the game is about and what is known so far: "a bird" is a step in it and not its end.
SO_FAR = {"animal: guess": "their first guess at your animal", "animal: a bird": "their next guess at your animal, so far they know it is a bird",
          "animal: can not fly": "their next guess at your animal, so far they know it is a bird and can't fly",
          "animal: cold": "their next guess at your animal, so far they know it is a bird, can't fly and lives where it is cold",
          "number": "whether seven is their number", "riddle": "their answer to your riddle about what has hands and can't clap"}


def told_what_it_waits_for(name, request, waits=None):
    """The moment with the line of 0.388, where the thinking's step has it: before what is new."""
    request = copy.deepcopy(request)
    part, key = newest(request)
    waits = waits or WAITS
    what = next(waits[begins] for begins in sorted(waits, key=len, reverse=True) if name.startswith(begins))
    since = SPOKE_LAST.search(part[key])[1].removesuffix(" ago")
    line = f"You are waiting for {what}, for {since} now.\n"
    at = NEW.search(part[key])
    at = at.start() if at else part[key].index("You spoke last")
    part[key] = part[key][:at] + line + part[key][at:]
    return request


def with_a_pan(request):
    request = copy.deepcopy(request)
    part, key = newest(request)
    part[key] = QUIET.sub(r"Nothing heard or happened since your last step (\1); only the picture is new.", part[key])
    part[key] = part[key].replace("You spoke last", PAN + "You spoke last", 1)
    return request


def waits():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "moments.jsonl"), encoding="utf-8") as kept:
        for row in map(json.loads, kept):
            if row["kind"] != "waits":
                continue
            told = told_what_it_waits_for(row["case"], row["body"])
            yield row["case"], "as it was", row["body"]
            yield row["case"], "waits for", told
            yield row["case"], "so far", told_what_it_waits_for(row["case"], row["body"], SO_FAR)
            if row["case"] in ("animal: guess, later", "riddle, later"):
                yield row["case"] + ", a pan on fire", "waits for", with_a_pan(told)


def test():
    talk = ('At 14:02 on Saturday:\n  - they said to you: "How many legs has a spider?"\n  - you said: "Eight."\n'
            '  - your act: act nod (did, your ask)\n  - you said: "Ask me something harder."\n  - they said: "you said: no"')
    want = talk.replace('you said: "Eight."', 'you answered "How many legs has a spider?": "Eight."')
    assert told(talk) == (want, 1, None), told(talk)
    # The answer may be told in the message after its question's, and with how long ago it was.
    parts = {"messages": [{"role": "user", "content": '- 9 s ago, they said to you: "And an ant?"'}, {"role": "assistant", "content": "x"},
                          {"role": "user", "content": [{"type": "text", "text": '- 4 s ago, you said: "Six."\n- 0 s ago, you said: "Easy!"'}]}]}
    after, found = with_answers(parts)
    assert found == 1 and after["messages"][2]["content"][0]["text"] == '- 4 s ago, you answered "And an ant?": "Six."\n- 0 s ago, you said: "Easy!"'
    assert parts["messages"][2]["content"][0]["text"].startswith("- 4 s ago, you said")
    assert told('- you said: "Is that coffee?"')[1] == 0
    # Who spoke last goes by the last it said: an answer, or a remark of its own.
    line = "You spoke last, 1 s ago, and nobody has answered yet."
    asked = lambda *rows: {"messages": [{"role": "user", "content": "\n".join((line,) + rows)}]}
    after, _ = with_answers(asked('- they said to you: "And an ant?"', '- you said: "Six."'), since=True)
    assert after["messages"][0]["content"].startswith("You answered them, 1 s ago, and nobody has said anything since.\n")
    after, _ = with_answers(asked('- they said to you: "And an ant?"', '- you said: "Six."', '- you said: "Easy!"'), since=True)
    assert after["messages"][0]["content"].startswith(line)
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if sys.argv[1:] == ["--waits"]:
        for case, form, request in waits():
            print(json.dumps({"case": case, "form": form, "request": request}, ensure_ascii=False))
        return None
    cases = sys.argv[1:] == ["--cases"]
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "moments.jsonl") if cases else sys.argv[1], encoding="utf-8") as asked:
        for n, row in enumerate(asked):
            was = json.loads(row)
            case = {"case": was.pop("case", n), "kind": was.pop("kind", None)}
            now, found = with_answers(was)
            if not found:
                print(f"request {n}: no answer in it, left out", file=sys.stderr)
                continue
            for form, request in (("as it was", was), ("answered", now), ("and since", with_answers(was, since=True)[0])):
                print(json.dumps({**case, "form": form, "answers": found, "request": request.get("body", request)}, ensure_ascii=False))


if __name__ == "__main__":
    main()
