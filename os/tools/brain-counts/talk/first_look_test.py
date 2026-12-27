"""No model. Run with python3 -B first_look_test.py."""

from first_look import trace
from second_look_test import world


def test_first():
    def event(t, b):
        return {"t": t, "at": 6400, "b": b}

    w = world(6200)
    line = {
        "line": "x",
        "start_us": 5000000,
        "sound": {"voice": 1},
        "words": "reply",
        "final": True,
    }
    prior = event(
        "call/verdict", {"line": "y", "settled": True, "called": {"open": False}}
    )
    verdict = event(
        "call/verdict",
        {"line": "x", "settled": True, "called": {"open": True, "why": "for_me"}},
    )
    rows = [
        prior,
        event("world/state", w),
        event("hearing/line", dict(line, final=False, until_us=6100000, sound={})),
        event("hearing/line", line),
        verdict,
        verdict,
    ]
    cases = [(6, 5200, 6300, "Reply!")]
    assert list(trace(rows, cases)) == [
        ("6", "for_me", "A-(2) /? view=1 ?", "A-(2) /B view=1 ?")
    ]
    assert next(trace(rows, cases * 2))[0] == "?"
    assert next(trace(rows, [(6, 5200, 6300, "different")]))[0] == "6*"
    assert not list(trace(rows[:-2], cases))


if __name__ == "__main__":
    test_first()
