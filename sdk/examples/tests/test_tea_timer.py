"""Run the tea timer with the real client: it speaks into a quiet moment only."""
import importlib.util
from pathlib import Path
import threading
import time

import pai
from pai.testing import FakeBody, FakeRing, lamp_bridge
import pytest

SOURCE = Path(__file__).resolve().parents[1] / "tea_timer.py"


@pytest.fixture
def tea(monkeypatch):
    spec = importlib.util.spec_from_file_location("tea_timer", SOURCE)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    bridge = lamp_bridge(fast=True)
    FakeBody(bridge)
    FakeRing(bridge)
    bridge.add_topic("world/state", kind="latest")
    monkeypatch.setenv("ROBOT", f"127.0.0.1:{bridge.port}")
    yield module, bridge
    pai.close()
    bridge.close()


def said(bridge):
    return [request["text"] for name, request in bridge.calls if name == "voice/say"]


def talking(bridge, table, ended):
    """world/state every 100 ms: ``someone_talking`` by the second since the start."""
    began = time.monotonic()
    while not ended.wait(0.1):
        at = time.monotonic() - began
        bridge.emit("world/state", {"someone_talking": next(v for until, v in table if at < until)})


@pytest.mark.parametrize("table, waits, speaks", [
    ([(99, False)], 0.0, True),
    ([(1.0, True), (99, False)], 0.8, True),
    ([(99, True)], 2.0, False),
])
def test_it_speaks_once_nobody_talks(tea, table, waits, speaks):
    module, bridge = tea
    ended = threading.Event()
    feed = threading.Thread(target=talking, args=(bridge, table, ended), daemon=True)
    feed.start()
    began = time.monotonic()
    try:
        assert module.main(minutes=0, patience=2) is speaks
    finally:
        ended.set()
        feed.join()
    assert time.monotonic() - began >= waits
    assert said(bridge) == (["Your tea is ready."] if speaks else [])


def test_a_robot_that_says_nothing_of_the_room_is_not_a_quiet_one(tea):
    module, bridge = tea
    assert module.main(minutes=0, patience=3.5) is False
    assert said(bridge) == []
