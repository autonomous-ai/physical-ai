"""pai.world: the moment by parts, with "unknown" for what the robot can't tell."""

from __future__ import annotations

import json
import os
import threading
import time
from pathlib import Path

import pytest

import pai
from pai import _world
from pai.testing import lamp_bridge

UNKNOWN = pai.UNKNOWN
QUIET = {"people_in_view": 0, "facing_lamp": 0, "someone_talking": False, "muted": False, "privacy": "open"}


def say(bridge, topic, value, kind="latest"):
    if topic not in {each["topic"] for each in bridge.channels.values()}:
        bridge.add_topic(topic, kind=kind)
    bridge.emit(topic, value, keep=kind == "latest")


@pytest.fixture
def soon(monkeypatch):
    monkeypatch.setattr(_world, "GOOD_FOR", 0.4)


def test_the_fields_are_those_of_the_reference():
    catalog = json.loads(Path(pai.__file__).with_name("catalog.json").read_text())
    assert [field["name"] for field in catalog["topics"]["world/state"]["fields"]] == list(_world.FIELDS)


def test_now_is_world_state_and_what_it_leaves_out_is_unknown(conn, bridge):
    say(bridge, "world/state", {**QUIET, "here": {"someone": False}})
    bridge.wait_for(lambda: "world/state" in {t["topic"] for t in conn.topics()})
    now = conn.world.now()
    assert now["people_in_view"] == 0 and now["someone_talking"] is False and now["here"] == {"someone": False}
    assert now["touch"] == now["tasks_running"] == now["unknown"] == UNKNOWN
    assert now["lamp_last_spoke_ms_ago"] is None  # it hasn't spoken yet, and says so by leaving it out


def test_a_robot_that_falls_silent_is_unknown_and_never_an_empty_room(conn, bridge, soon):
    say(bridge, "world/state", QUIET)
    bridge.wait_for(lambda: "world/state" in {t["topic"] for t in conn.topics()})
    assert conn.world.now()["people_in_view"] == 0
    time.sleep(0.5)
    now = conn.world.now()
    assert set(now.values()) == {UNKNOWN}
    assert {*_world.FIELDS, *_world.GROUPS} <= set(now)
    bridge.emit("world/state", {**QUIET, "people_in_view": 2})
    bridge.wait_for(lambda: conn.world.now()["people_in_view"] == 2)


def test_a_robot_without_it_is_unknown_and_no_error(conn):
    began = time.monotonic()
    everything = conn.world.get()
    assert time.monotonic() - began < 3
    assert set(everything) == {"me", "can", "people", "today", "happened", "apps", "now"}
    assert everything["people"] == everything["today"] == everything["happened"] == everything["apps"] == UNKNOWN
    assert set(everything["me"].values()) == {UNKNOWN} == set(everything["can"].values()) == set(everything["now"].values())


def test_a_field_named_in_the_robots_list_is_unknown_and_the_others_stand():
    now = _world.told({**QUIET, "air": {"feel": "fresh"}, "unknown": ["people_in_view", "air", "touch"]})
    assert now["people_in_view"] == now["air"] == now["touch"] == UNKNOWN
    assert now["someone_talking"] is False
    # Such a robot says what it can't tell, so what it leaves out besides is empty.
    assert now["focus"] is None and now["hold"] == now["people"] == []


CASES = json.loads(Path(__file__).with_name("world_cases.json").read_text())


@pytest.mark.parametrize("case", CASES, ids=[case["name"] for case in CASES])
def test_the_cases_both_languages_share(case):
    now = _world.told(case["state"])
    assert {name: now[name] for name in case["now"]} == case["now"]


@pytest.mark.parametrize("state", [None, [], "x", 3])
def test_what_is_no_object_tells_nothing(state):
    assert set(_world.told(state).values()) == {UNKNOWN}


def test_no_language_chosen_is_none_and_not_unknown(conn, bridge):
    say(bridge, "setup/language", {"language": None})
    say(bridge, "setup/zone", {"zone": "Asia/Ho_Chi_Minh"})
    bridge.wait_for(lambda: {"setup/language", "setup/zone"} <= {t["topic"] for t in conn.topics()})
    me = conn.world.me()
    assert (me["language"], me["zone"], me["voice"], me["name"]) == (None, "Asia/Ho_Chi_Minh", UNKNOWN, UNKNOWN)


def test_can_lists_the_apps_with_what_they_offer(conn, bridge):
    say(bridge, "apps/installed", {"apps": [{"app": "tea", "title": "Tea", "summary": "Times tea."}, {"app": "chess", "title": "Chess"}]})
    bridge.wait_for(lambda: "apps/installed" in {t["topic"] for t in conn.topics()})
    assert [each["tools"] for each in conn.world.can()["apps"]] == [UNKNOWN, UNKNOWN]
    say(bridge, "apps/tools", {"apps": [{"app": "tea", "tools": [{"name": "start"}]}]})
    bridge.wait_for(lambda: "apps/tools" in {t["topic"] for t in conn.topics()})
    can = conn.world.can()
    assert can["skills"] == UNKNOWN
    assert can["apps"] == [
        {"app": "tea", "title": "Tea", "summary": "Times tea.", "tools": [{"name": "start"}]},
        {"app": "chess", "title": "Chess", "summary": None, "tools": []},
    ]


def test_an_apps_line_lasts_as_long_as_it_said(conn, bridge, monkeypatch):
    bridge.add_topic("apps/context", kind="event")
    assert conn.world.apps() == UNKNOWN
    bridge.wait_for(lambda: "apps/context" in bridge.subscribed())
    bridge.emit("apps/context", {"app": "tea", "name": "Tea timer", "line": "2 minutes left", "for_ms": 300})
    bridge.emit("apps/context", {"app": "chess", "name": "Chess", "line": "Your move", "for_ms": 60000})
    bridge.wait_for(lambda: conn.world.apps() != UNKNOWN and len(conn.world.apps()) == 2)
    tea = conn.world.apps()["tea"]
    assert (tea["title"], tea["line"]) == ("Tea timer", "2 minutes left") and 0 < tea["for_ms"] <= 300
    time.sleep(0.35)
    assert set(conn.world.apps()) == {"chess"}
    bridge.emit("apps/context", {"app": "chess", "name": "", "line": "", "for_ms": 0})
    bridge.wait_for(lambda: conn.world.apps() == UNKNOWN)  # another's older line may still stand
    monkeypatch.setattr(_world, "LINES_MOST", 0.0)
    assert conn.world.apps() == {}


def test_listen_gives_each_one_and_the_silence_once(conn, bridge, soon):
    say(bridge, "world/state", QUIET)
    bridge.wait_for(lambda: "world/state" in {t["topic"] for t in conn.topics()})
    heard = []
    for now in conn.world.listen(seconds=1.6):
        heard.append(now["people_in_view"])
        if len(heard) == 1:
            bridge.emit("world/state", {**QUIET, "people_in_view": 1})
    assert heard == [0, 1, UNKNOWN]


def test_listen_ends_with_the_connection_closed_here_and_says_one_that_was_lost(bridge):
    for close, error in ((lambda conn: conn.close(), None), (lambda conn: bridge.drop_clients(), pai.NotConnected)):
        conn = pai.client.connect("127.0.0.1", bridge.port)
        timer = threading.Timer(0.3, close, (conn,))
        timer.start()
        if error is None:
            assert list(conn.world.listen(seconds=5)) == []
        else:
            with pytest.raises(error):
                list(conn.world.listen(seconds=5))
            with pytest.raises(error):
                conn.world.now()
        timer.join()
        conn.close()


def test_each_robot_has_its_own_and_the_module_reads_the_first(bridge):
    other_bridge = lamp_bridge(fast=True)
    try:
        for each, people in ((bridge, 1), (other_bridge, 2)):
            say(each, "world/state", {**QUIET, "people_in_view": people})
        pai.connect("127.0.0.1", bridge.port)
        other = pai.connect("127.0.0.1", other_bridge.port)
        assert pai.world.now()["people_in_view"] == 1
        assert other.world.now()["people_in_view"] == 2
        other.close()
    finally:
        pai.close()
        other_bridge.close()


def test_a_dict_is_the_programs_own(conn, bridge):
    say(bridge, "world/state", QUIET)
    bridge.wait_for(lambda: "world/state" in {t["topic"] for t in conn.topics()})
    conn.world.now()["people_in_view"] = 99
    assert conn.world.now()["people_in_view"] == 0


def test_a_value_the_program_got_long_ago_is_not_fresh_at_the_first_use(conn, bridge, soon):
    say(bridge, "world/state", QUIET)
    got = threading.Event()
    with conn.subscribe("world/state", lambda _: got.set()):
        assert got.wait(5)
        time.sleep(0.6)
        assert set(conn.world.now().values()) == {UNKNOWN}
        bridge.emit("world/state", {**QUIET, "people_in_view": 2})
        bridge.wait_for(lambda: conn.world.now()["people_in_view"] == 2)


def test_a_list_of_apps_the_robot_stopped_saying_is_unknown(conn, bridge, monkeypatch):
    say(bridge, "apps/installed", {"apps": [{"app": "tea", "title": "Tea"}]})
    got = threading.Event()
    with conn.subscribe("apps/installed", lambda _: got.set()):
        assert got.wait(5)
        assert conn.world.can()["apps"][0]["app"] == "tea"
        monkeypatch.setattr(_world, "LISTS_GOOD_FOR", 0.0)
        assert conn.world.can()["apps"] == UNKNOWN


def test_a_robot_that_tells_no_lines_never_says_there_are_none(conn, bridge, monkeypatch):
    monkeypatch.setattr(_world, "LINES_MOST", 0.2)
    assert conn.world.apps() == UNKNOWN
    time.sleep(0.3)
    assert conn.world.apps() == UNKNOWN
    bridge.add_topic("apps/context", kind="event")
    bridge.wait_for(lambda: "apps/context" in bridge.subscribed())
    assert conn.world.apps() == UNKNOWN  # counted from when the topic is there
    bridge.wait_for(lambda: conn.world.apps() == {})


def test_what_is_within_a_field_is_the_programs_own_too(conn, bridge):
    say(bridge, "world/state", {**QUIET, "people": [{"facing": True}]})
    bridge.wait_for(lambda: "world/state" in {t["topic"] for t in conn.topics()})
    conn.world.now()["people"].clear()
    assert conn.world.now()["people"] == [{"facing": True}]


@pytest.mark.skipif(not hasattr(os, "fork"), reason="no os.fork here")
@pytest.mark.filterwarnings("ignore:.*fork.*:DeprecationWarning")
def test_a_listen_under_way_says_not_connected_in_a_forked_process(conn, bridge):
    say(bridge, "world/state", QUIET)
    bridge.wait_for(lambda: "world/state" in {t["topic"] for t in conn.topics()})
    listening = conn.world.listen(seconds=5)
    next(listening)
    pid = os.fork()
    if pid == 0:
        try:
            next(listening)
        except pai.NotConnected:
            os._exit(7)
        except BaseException:
            os._exit(8)
        os._exit(9)
    assert os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1]) == 7
