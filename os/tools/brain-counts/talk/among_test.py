"""Offline tests for among.py. No provider, no key."""

import io
import json
import re
from collections import Counter
from contextlib import redirect_stdout
from types import SimpleNamespace
from unittest.mock import patch

import among


def check():
    rows = list(among.cases())
    assert len(rows) == 60 and len({case[0] for case in rows}) == 60
    assert sum(len(set(among.forms(case))) for case in rows) == 144
    for case in rows:
        a, b, c = among.forms(case)
        assert re.sub(r" \(You (?:thought|took|heard).*?\)", "", b) == a
        assert (
            "\n".join(
                line
                for line in c.splitlines()
                if not line.startswith("Since your last reply,")
            )
            == b
        )
        assert a.splitlines()[-1] == c.splitlines()[-1]
        assert c.count("Since your last reply,") == int(
            any(x[0] == "you" for x in case[2])
        )
    prefix = among.forms(rows[6])[2]
    assert "another person" in prefix and "Since your last reply," not in prefix
    assert "you saw no one" in among.forms(rows[22])[2]
    assert "saw someone turn" in among.forms(rows[51])[2]


def test_looks():
    rows = list(among.prompts("looks"))
    assert len(rows) == 10
    assert len({text for _, _, group in rows for text in group}) == 50
    for _, _, (solo, start, late, pair, other) in rows:
        assert solo.startswith("In view: one person.") and "- nothing" in solo
        assert pair.startswith("In view: two people.") and "4 s ago, voice A" in pair
        for base, new, turn in [
            (solo, start, "as they began."),
            (solo, late, "400 ms after they began."),
            (pair, other, "1000 ms after they began."),
        ]:
            assert "looking" not in base and "as they began." in base
            assert new.splitlines()[1] == (
                "250 ms before speaking, the speaker was looking elsewhere."
            )
            assert new.splitlines()[2] == "The one who spoke turned to you " + turn
            assert base.splitlines()[2:] == new.splitlines()[3:]
        assert solo.split("said: ")[-1] == pair.split("said: ")[-1]
        assert "Just now, voice A" in solo and "Just now, voice B" in pair


class Stub:
    def __init__(self, fail):
        self.calls = 0
        self.fail = fail

    def open(self, request, timeout):
        self.calls += 1
        assert 0 < timeout <= 20 and json.loads(request.data)["max_tokens"] == 8
        if self.fail:
            raise TimeoutError
        return io.StringIO(
            json.dumps(
                {
                    "choices": [{"message": {"content": "Lamp."}}],
                    "usage": {
                        "prompt_tokens": 300,
                        "completion_tokens": 1,
                        "prompt_tokens_details": {"cached_tokens": 180},
                    },
                }
            )
        )


def test_runner():
    for fail in (True, False):
        stub = Stub(fail)
        usage = Counter()
        with patch("among.signal.setitimer") as timer:
            try:
                assert (
                    among.ask(
                        stub,
                        "https://example.invalid",
                        "unused",
                        among.payload("test", "x", "y"),
                        10,
                        usage,
                    )
                    == "lamp"
                )
                assert not fail
                assert usage == {"new": 120, "cached": 180, "output": 1, "calls": 1}
            except TimeoutError:
                assert fail
            assert timer.call_args[0][1] == 0
        assert stub.calls == 1


def test_extension():
    original = list(among.prompts("original"))
    repeat = list(among.prompts("repeat"))
    extra = list(among.prompts("extra"))
    assert repeat[:60] == [(i, group, variants[:2]) for i, group, variants in original]
    assert repeat[60:] == extra
    assert [
        sum(len(set(row[2])) for row in group) for group in (original, repeat, extra)
    ] == [144, 122, 6]
    for i, _, (base, marked) in extra:
        assert base.startswith("In view: nobody.")
        assert marked.replace(" (You heard your name.)", "") == base
        assert "You heard your name." in marked
        assert ("while you yourself were saying" in base) == (i != 63)
        assert "Since your last reply" not in marked
    assert "your bite a little brighter" in extra[0][2][0]
    assert "Hey, ma'am." in extra[1][2][0]
    timer = extra[2][2][0]
    assert timer.index("you said:") < timer.index("No thanks, I'll watch it myself.")


def test_slot():
    args = SimpleNamespace(url="https://example.invalid", model="unused")
    data = [(1, "same", ["a", "a"]), (2, "two", ["b", "c"])]
    for failures in (
        [],
        [TimeoutError],
        [TimeoutError, TimeoutError],
        [ConnectionRefusedError],
    ):
        check_slot(args, data, failures)


def check_slot(args, data, failures):
    usage = Counter()
    output = io.StringIO()
    seconds = []

    def send(*params):
        seconds.append(params[-2])
        usage["calls"] += 1
        if len(seconds) <= len(failures):
            raise failures[len(seconds) - 1]
        return "lamp"

    with (
        patch("among.ask", side_effect=send),
        patch("among.time.sleep") as wait,
        redirect_stdout(output),
    ):
        try:
            among.count(
                data,
                None,
                args,
                "unused",
                "question",
                among.time.monotonic() + 200,
                usage,
            )
            assert len(failures) <= 1 and ConnectionRefusedError not in failures
            assert "two taken 1 1 of 1" in output.getvalue()
            if failures:
                assert "same taken 0 0 of 0" in output.getvalue()
            else:
                assert "same taken 1 1 of 1" in output.getvalue()
        except (TimeoutError, ConnectionRefusedError) as exc:
            assert type(exc) == failures[-1] and len(seconds) == len(failures)
        assert seconds == [60] + [20] * (len(seconds) - 1)
        assert usage["timeouts"] == failures.count(TimeoutError)
        if TimeoutError in failures:
            wait.assert_called_once_with(60)
            assert usage["probes"] == 1
        else:
            wait.assert_not_called()


if __name__ == "__main__":
    check()
    test_runner()
    test_extension()
    test_slot()
    test_looks()
