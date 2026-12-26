#!/usr/bin/env python3
"""What keeps the question for the name open? The laptop team's seven real requests (an invented room, 26 Dec),
as they were and with one place at a time in which the program itself leaves it open taken out.

    real.py > requests.jsonl     # {"at", "variant", "body"}, the variants of a moment in turn

- `as it was`
- `who`:  "somebody", without "who it is isn't known just now" (`who.rs`), in all seven
- `page`: the day's page without its open name (it is asked for "what is still owed", `stream.rs`), in four
- `both`: the two together, in the same four
- `kept`: what the lamp had itself decided at second 214 still told, in the two moments after it

Its own earlier questions, its notes, and the page's "I asked their name" stay in each of them."""
import copy, json, pathlib

UNKNOWN = "somebody; who it is isn't known just now,"
PAGE = {
    110.6: ("\n\nStill owed: their name. They haven't given it yet.", ""),
    195.9: (" I still don't know theirs.", ""),
    223.9: (" I still don't know theirs.", ""),
    373.6: ('Still owed: their name. Who "him" is, about the tickets.', 'Still owed: who "him" is, about the tickets.'),
}
DECIDED = "asked name 4 times, no answer; they keep facing me; stop asking, just stay"
KEPT = {223.9: "10 s ago", 373.6: "2 min ago"}


def once(text, old, new):
    assert text.count(old) == 1, (text.count(old), old)
    return text.replace(old, new)


def who(at, messages):
    messages[-1]["content"] = once(messages[-1]["content"], UNKNOWN, "somebody,")


def page(at, messages):
    messages[0]["content"] = once(messages[0]["content"], *PAGE[at])


def both(at, messages):
    who(at, messages)
    page(at, messages)


def kept(at, messages):
    messages[-2]["content"] += f'\nWhat you decided {KEPT[at]}, and still holds: "{DECIDED}"'


if __name__ == "__main__":
    for one in json.load(open(pathlib.Path(__file__).parent / "real.json")):
        at = one["at"]
        for name, change, where in (("as it was", None, None), ("who", who, None), ("page", page, PAGE), ("both", both, PAGE), ("kept", kept, KEPT)):
            if where is None or at in where:
                body = copy.deepcopy(one["body"])
                if change:
                    change(at, body["messages"])
                print(json.dumps({"at": at, "variant": name, "body": body}, ensure_ascii=False))
