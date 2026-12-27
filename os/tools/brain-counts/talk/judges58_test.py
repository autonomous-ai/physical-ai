"""Synthetic coverage for the two counters. No model or saved recordings."""

from judges58 import bus, journal


def test_pauses():
    def pause(line, until, **extra):
        return "hearing/line", dict(line=line, start_us=100, until_us=until, words="Yes", **extra)

    def answer(line, until, **extra):
        return "call/pause", dict(line=line, until_us=until, finished="yes", **extra)

    counts = bus(
        [
            pause("a", 200, since_name=True),
            pause("a", 200, person_sure=3),
            pause("a", 200, person_sure=4),
            answer("a", 200, to_others=False),
            answer("a", 200),
            answer("a", 200),
            ("call/verdict", {"line": "a", "settled": True, "score": 0.0}),
            pause("b", 201),
            answer("b", 201, theirs=[0, 1]),
            pause("c", 202),
            answer("c", 203),
            ("voice/saying", dict(of="one", at=0, words="A", **{"from": 60})),
            ("speaker/played", dict(of="one", start_us=120, end_us=220, **{"from": 0, "to": 100})),
        ]
    )
    assert counts["answered pauses"] == 2 and counts["matched"] == 1
    assert counts["name score by settlement"] == counts["noise sentence on 7-u7"] == 1
    assert counts["overlapping quoted speech"] == 1
    assert counts["speech or later name or stop"] == 1


def test_verdicts():
    def label(line, word, again=False):
        why = "nobody had answered it: asked again" if again else "asked"
        return f"pai-call: line {line} was said to: {word} ({why}, 352 ms)"

    counts = journal(
        [
            label("a", "Phone"),
            label("a", "Person", True),
            label("b", "Person"),
            "pai-call: line b settled: not called after 28 ms",
            label("b", "Phone", True),
            label("c", "Person"),
            label("c", "Lamp", True),
            label("d", "Person"),
            label("d", "Person", True),
            label("e", "Phone", True),
            label("f", "Phone"),
            label("f", "Radio"),
            label("f", "Person", True),
        ]
    )
    assert counts["second verdicts"] == 6
    assert counts["changed to phone or person"] == counts["Phone -> Person"] == 1
    assert counts["now lamp"] == counts["after settlement"] == counts["same"] == 1
    assert counts["missing or ambiguous prior"] == 2


if __name__ == "__main__":
    test_pauses()
    test_verdicts()
