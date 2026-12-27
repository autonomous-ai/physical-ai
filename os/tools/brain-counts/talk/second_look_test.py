"""No model, no clips. Run with python3 -B second_look_test.py."""

import json

from judges58 import journal
from second_look import compare, evidence, pairs, start


def message(t, text):
    return json.dumps({"MESSAGE": text, "__MONOTONIC_TIMESTAMP": str(t * 1000)})


def test_pairing():
    a = message(6500, "pai-mind: an ask: told 1187 bytes, functions 0, lines 100;")
    b = message(6501, "pai-call: line k was said to: Person (asked, 250 ms)")
    c = message(9800, "pai-mind: an ask: told 1187 bytes, functions 0, lines 134;")
    d = message(
        9801,
        "pai-call: line k was said to: Lamp (nobody had answered it: asked again, 400 ms)",
    )
    e = message(6900, "pai-call: line k settled: no")
    for lines in ([a, b, c, d], [a, b, b, c, d], [a, b, e, c, d], [d], [a, a, b, c, d]):
        assert (
            len(list(pairs(lines))) == journal(lines)["single prior before settlement"]
        )
    _, old, new, x, y, t, u = next(pairs([a, b, c, d]))
    assert (old, new) == ("Person", "Lamp") and compare(x, y) == "talk->talk delta=34"
    assert (start(t), start(u)) == (6251000, 9401000)
    assert next(pairs([a, a, b, c, d]))[3] is None


def world(at, extra=None):
    event = {
        "n": 3,
        "at_us": 3900000,
        "ref": "y",
        "kind": "heard",
        "heard": {"face": "a", "words": "earlier"},
    }
    return {
        "at_ms": at,
        "signals": {"camera": True, "faces": {"faces": [{}]}},
        "happened": {"entries": [event] + (extra or [])},
    }


def test_evidence():
    line = {
        "line": "x",
        "start_us": 5000000,
        "sound": {"voice": 2, "for_ms": 1000},
        "words": "reply",
        "final": True,
    }

    def delta(*later, early=None):
        return evidence(
            (early or []) + [line],
            [world(6200), world(6300), *later],
            6000000,
            6251000,
            9401000,
        )

    assert delta() == "missing-world-bracket"
    assert delta(world(9400), world(9500)) == "no-sampled-change"
    late = {
        "n": 4,
        "at_us": 6200000,
        "ref": "x",
        "kind": "heard",
        "heard": {"face": "a", "words": "reply"},
    }
    assert delta(world(9400, [late]), world(9500, [late])) == "who"
    assert delta(world(9400), world(9500, [late])) == "who?"
    said = {"n": 4, "at_us": 5999999, "kind": "said", "said": {"text": "question"}}
    assert delta(world(9400, [said]), world(9500, [said])) == "history-new-lamp"
    said["at_us"] = 6000001
    assert delta(world(9400, [said]), world(9500, [said])) == "no-sampled-change"
    assert (
        delta(world(9400), world(9500), early=[dict(line, person_sure=10)]) == "noise?"
    )


if __name__ == "__main__":
    test_pairing()
    test_evidence()
