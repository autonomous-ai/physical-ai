"""Synthetic bus messages only. Run beside voices.py."""
from voices import trace


def example():
    first = {"line": "first", "words": "example", "sound": {"voice": 123}}
    second = {"line": "second", "words": "more", "sound": {"voice": 456}}
    history = [{"ref": "first", "heard": {**first, "face": "old"}},
               {"ref": "first", "judged": {"open": False}},
               {"ref": "second", "heard": second}]
    world = {"happened": {"entries": history}, "people": [{"track": "new", "ids": ["old"]}]}
    yield "world/state", world
    current = {"line": "third", "words": "question"}
    yield "hearing/line", {**current, "since_name": True, "until_us": 1}
    yield "hearing/line", {**current, "until_us": 2}
    history = history + [{"ref": "second", "judged": {"open": True, "why": "for_me"}},
                         {"said": {"text": "reply"}}, {"ref": "third", "heard": current}]
    yield "world/state", {**world, "happened": {"entries": history}}
    yield "hearing/line", {**current, "sound": {"voice": 123}, "final": True}
    yield "call/verdict", {"line": "third", "settled": True, "called": {"open": False}}
    yield "world/state", world
    yield "hearing/line", {**current, "final": True, "again": "better"}
    yield "hearing/line", {"line": "fourth", "words": "yes", "face": "new", "final": True}


if __name__ == "__main__":
    assert list(trace(example())) == [
        (1, "A- B? /?", "A- BG + /A", "-"),
        (2, ".", "A- B? /A", "?"),
    ]
