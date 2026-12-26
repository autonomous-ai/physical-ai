#!/usr/bin/env python3
"""The thinking's own requests, as they were and with one more fact: which of the lamp's words answered a person.

Today everything the lamp said is told to the thinking as `you said: "..."`, its voice's answers and its own remarks alike, though
`voice/line` says which it was (`answers`: the line it was said to). This writes each request twice, once as it was and once with
the answers as `you answered: "..."`, so that a model can be asked both before anything is built.

    relabel.py REQUESTS.jsonl > BOTH.jsonl     # one request a line, `messages` at its top or under `body`
    relabel.py --test

A request of a run has no `voice/line` beside it, so the answers are found by order: the lamp's first words after a line said to it.
"""
import copy
import json
import re
import sys

ROW = re.compile(r"^(?P<lead>\s*- (?:.{0,40}? ago, )?)(?P<who>they said to you|you said): ")


def told(text, open_line=False):
    """The text with the lamp's answers named as such, how many, and whether a line still waits for its answer."""
    rows, found = text.split("\n"), 0
    for at, row in enumerate(rows):
        match = ROW.match(row)
        if not match:
            continue
        if match["who"] == "they said to you":
            open_line = True
        elif open_line:
            rows[at] = f"{match['lead']}you answered: {row[match.end():]}"
            found, open_line = found + 1, False
    return "\n".join(rows), found, open_line


def with_answers(request):
    """The request with its answers named, through all its messages in order, and how many."""
    request, found, open_line = copy.deepcopy(request), 0, False
    for message in request.get("body", request).get("messages") or []:
        if message.get("role") != "user":
            continue
        content = message["content"]
        for part in content if isinstance(content, list) else [message]:
            key = "text" if isinstance(content, list) else "content"
            if isinstance(part.get(key), str):
                part[key], more, open_line = told(part[key], open_line)
                found += more
    return request, found


def test():
    talk = ('At 14:02 on Saturday:\n  - they said to you: "How many legs has a spider?"\n  - you said: "Eight."\n'
            '  - your act: act nod (did, your ask)\n  - you said: "Ask me something harder."\n  - they said: "you said: no"')
    want = talk.replace('you said: "Eight."', 'you answered: "Eight."')
    assert told(talk) == (want, 1, False), told(talk)
    # The answer may be told in the message after its question's, and with how long ago it was.
    parts = {"messages": [{"role": "user", "content": '- 9 s ago, they said to you: "And an ant?"'}, {"role": "assistant", "content": "x"},
                          {"role": "user", "content": [{"type": "text", "text": '- 4 s ago, you said: "Six."\n- 0 s ago, you said: "Easy!"'}]}]}
    after, found = with_answers(parts)
    assert found == 1 and after["messages"][2]["content"][0]["text"] == '- 4 s ago, you answered: "Six."\n- 0 s ago, you said: "Easy!"'
    assert parts["messages"][2]["content"][0]["text"].startswith("- 4 s ago, you said")
    assert told('- you said: "Is that coffee?"')[1] == 0
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    with open(sys.argv[1], encoding="utf-8") as asked:
        for n, row in enumerate(asked):
            was = json.loads(row)
            now, found = with_answers(was)
            if not found:
                print(f"request {n}: no answer in it, left out", file=sys.stderr)
                continue
            for form, request in (("as it was", was), ("answered", now)):
                print(json.dumps({"case": n, "form": form, "answers": found, "request": request}, ensure_ascii=False))


if __name__ == "__main__":
    main()
