import importlib.util
import json
import re
from pathlib import Path

import pai
import pai.api
from pai._catalog import catalog

SDK = Path(__file__).resolve().parents[2]
RELEASED = json.loads((SDK / "reference/released.json").read_text())
SPEC = importlib.util.spec_from_file_location("released_names", SDK / "reference/released_names.py")
released_names = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(released_names)


def missing(names) -> None:
    lost = list(names)
    assert not lost, f"{len(lost)} released names are missing: {', '.join(lost)}"


def attribute(name: str) -> str:
    return re.sub(r"[^a-z0-9]+", "_", name.lower()).strip("_")


def test_every_released_name_is_in_the_libraries():
    js = (SDK / "js/src/api.js").read_text()
    for kind, group in (("topics", pai.api.topics), ("services", pai.api.services)):
        assert RELEASED[kind]
        assert [n for n in RELEASED[kind] if not hasattr(group, attribute(n))] == []
        assert [n for n in RELEASED[kind] if not re.search(r"\b%s\b" % attribute(n), js)] == []


def test_every_released_name_still_says_what_it_is():
    # Rebrand, 29 Dec: .info of a topic no longer sent ended a program in KeyError, and the robot began it again.
    live = catalog()
    for kind, group in (("topics", pai.api.topics), ("services", pai.api.services)):
        shape = set(next(iter(live[kind].values()))) - {"refused"}
        silent = []
        for name in RELEASED[kind]:
            try:
                said = getattr(group, attribute(name)).info
            except KeyError:
                silent.append(name)
                continue
            assert shape <= set(said) and (said["summary"] or name in live[kind]), f"{name}: {said}"
        assert not silent, f"{len(silent)} of {len(RELEASED[kind])} {kind} have no .info: {', '.join(silent)}"


def test_a_name_no_longer_sent_says_what_replaced_it_and_stays_out_of_the_catalog():
    assert pai.api.topics.voice_activity.info["summary"].startswith("No longer sent: read voice/state")
    assert "voice/activity" not in catalog()["topics"]


def test_a_released_name_that_is_still_made_says_how_it_comes():
    for topic, type_ in ((pai.api.topics.mood_state, "pai_msgs/MoodState"), (pai.api.topics.humans_seems, "pai_msgs/HumanSeems")):
        assert (topic.info["kind"], topic.info["type"]) == ("latest", type_)
        assert topic.name not in catalog()["topics"]
    assert pai.api.topics.voice_activity.info["kind"] == "unknown"


def test_every_released_name_of_pai_is_still_there():
    assert RELEASED["pai"]
    assert [n for n in RELEASED["pai"] if not hasattr(pai, n)] == []


def test_every_module_still_has_its_released_names_and_they_take_what_they_took():
    now = released_names.python_names(SDK / "python/src")
    assert len(RELEASED["python"]) > 500
    missing(name for name in RELEASED["python"] if name not in now)
    missing(f"{name}({arg})" for name, args in RELEASED["python"].items() for arg in args if arg not in now[name])


def test_pai_still_takes_every_released_command_and_option():
    now = released_names.commands(SDK / "python/src")
    assert len(RELEASED["commands"]) > 200
    missing(one for one in RELEASED["commands"] if one not in now)


def test_javascript_still_exports_every_released_name():
    now = released_names.javascript_names(SDK / "js/src")
    assert len(RELEASED["javascript"]) > 300
    missing(name for name in RELEASED["javascript"] if name not in now)


def test_a_released_type_still_has_every_field_and_a_topic_its_type():
    """A released TypeScript program that reads a field, or a message of a topic that is gone, still compiles."""
    declared = (SDK / "js/src/api.d.ts").read_text()
    now, topics = released_names.types(declared), released_names.topic_types(declared)
    assert len(RELEASED["types"]) > 250
    missing(f"{name}: {one}" for name, shape in RELEASED["types"].items() if name in now
            for one in sorted(released_names.within(shape) - released_names.within(now[name])))
    missing(f"{topic}: {type_}" for topic, type_ in RELEASED["topic_types"].items()
            if type_ != "unknown" and topics.get(topic, "unknown") == "unknown")
