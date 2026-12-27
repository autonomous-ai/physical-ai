"""Offline tests for among.py. No provider, no key."""

import io
import json
import re
from collections import Counter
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


if __name__ == "__main__":
    check()
    test_runner()
