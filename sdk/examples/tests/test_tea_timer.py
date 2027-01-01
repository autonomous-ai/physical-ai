"""Run the tea timer with the real client: it waits for a quiet moment, and lets no tea go cold."""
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


@pytest.mark.parametrize("table, waits, words", [
    ([(99, False)], 0.9, "Your tea is ready."),
    ([(1.0, True), (99, False)], 1.9, "Your tea is ready."),
    # A pause between two sentences is not the end of the talk, nor is a moment in which the robot can't tell.
    ([(0.5, True), (1.0, False), (1.5, True), (99, False)], 2.4, "Your tea is ready."),
    ([(0.6, False), (1.0, "unknown"), (99, False)], 1.9, "Your tea is ready."),
    ([(99, True)], 4.0, "Excuse me, your tea is ready."),
])
def test_it_speaks_once_it_has_been_quiet_or_when_the_wait_is_over(tea, monkeypatch, table, waits, words):
    module, bridge = tea
    assert module.QUIET_S == 3
    monkeypatch.setattr(module, "QUIET_S", 1)
    ended = threading.Event()
    feed = threading.Thread(target=talking, args=(bridge, table, ended), daemon=True)
    feed.start()
    began = time.monotonic()
    try:
        module.main(minutes=0, patience=4)
    finally:
        ended.set()
        feed.join()
    assert time.monotonic() - began >= waits
    assert said(bridge) == [words]


def test_a_robot_that_says_nothing_of_the_room_is_not_a_quiet_one(tea):
    module, bridge = tea
    began = time.monotonic()
    module.main(minutes=0, patience=3.5)
    assert time.monotonic() - began >= 3.5
    assert said(bridge) == ["Excuse me, your tea is ready."]
