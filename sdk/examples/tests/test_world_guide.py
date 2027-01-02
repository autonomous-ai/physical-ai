"""Run the guide's first program about pai.world as it is printed: a nod when somebody comes, none for a face lost for a moment."""
from pathlib import Path
import re
import threading
import time

import pai
from pai.testing import FakeBody, lamp_bridge

GUIDE = Path(__file__).resolve().parents[2] / "guide" / "world.md"


def test_it_nods_once_as_somebody_comes_and_not_as_it_starts(monkeypatch):
    code = re.search(r"^```python\n(.*?)^```$", GUIDE.read_text(), re.S | re.M).group(1)
    assert "pai.world.listen()" in code and "here" in code
    bridge = lamp_bridge(fast=True)
    FakeBody(bridge)
    bridge.add_topic("world/state", kind="latest")
    monkeypatch.setenv("ROBOT", f"127.0.0.1:{bridge.port}")

    def nods():
        return sum(name == "body/mood" and request.get("gesture") == "nod" for name, request in bridge.calls)

    def say(someone, since_us, faces, unknown=()):
        here = {} if "here" in unknown else {"here": {"someone": someone, "since_us": since_us}}
        bridge.emit("world/state", {"people_in_view": faces, "unknown": list(unknown), **here})
        time.sleep(0.15)
        return nods()

    ran = threading.Thread(target=lambda: exec(compile(code, str(GUIDE), "exec"), {}), daemon=True)
    ran.start()
    try:
        deadline = time.monotonic() + 5
        while "world/state" not in bridge.subscribed():
            assert time.monotonic() < deadline
            time.sleep(0.05)
        assert say(True, 1, 1) == 0, "somebody was there before it started"
        assert [say(True, 1, faces) for faces in (0, 1, 0, 1)] == [0, 0, 0, 0], "the eyes lose a face and find it again"
        assert say(False, 2, 0) == 0
        assert say(True, 3, 1) == 1, "somebody came"
        assert say(True, 3, 0) == 1
        assert say(False, 0, 0, unknown=["here"]) == 1
        assert say(True, 3, 1) == 1, "the eyes were away, and it is the same stay"
        assert say(True, 9, 1) == 1, "the robot's world began anew, with somebody there all along"
        assert say(False, 4, 0) == 1
        assert say(True, 5, 1) == 2, "and somebody again"
        assert ran.is_alive()
    finally:
        pai.close()
        bridge.close()
        ran.join(5)
