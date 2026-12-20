"""The scripted Brain v3 story (`pai sim --brain-demo`) keeps the contract's shapes (os/docs/brain-v3-contract.md, 0.1)."""

import json
from contextlib import closing
from pathlib import Path

import pytest

import pai
from pai import sim_brain, testing

OPENS = {"away", "busy", "settled", "arrived", "paused", "to_me"}
ACTORS = {"voice", "body", "light", "actions", "skills", "tasks"}
OUTCOMES = {"did", "dropped", "failed", "cut"}
FIXTURES = Path(__file__).with_name("brain_feed_fixtures.json")
WORDS = {"text", "words", "name", "said_text", "transcript"}  # no topic here carries a person's words or a name


def story(n=0, base=1_000_000):
    return sim_brain.events(n, base)


def test_an_outcome_has_the_contracts_fields():
    found = [m for _, topic, m in story() if topic == "robot/outcome"]
    assert found
    for m in found:
        assert set(m) == {"ask", "cause", "who", "what", "outcome", "why", "by", "at_us", "took_ms"}
        assert m["who"] in ACTORS and m["outcome"] in OUTCOMES
        assert isinstance(m["at_us"], int) and isinstance(m["took_ms"], int)
        assert (m["outcome"] in ("cut", "dropped")) == (m["by"] is not None) or m["outcome"] == "failed"


def test_a_policy_decision_has_the_contracts_fields():
    found = [m for _, topic, m in story() if topic == "policy/decisions"]
    assert {m["verdict"] for m in found} == {"wait", "go", "dropped"}
    for m in found:
        assert set(m) == {"impulse", "verdict", "why", "to", "opening", "deadline_ms"}
        assert m["to"] in ("skill", "mind", None) and m["opening"] in OPENS


def test_a_mind_decision_has_the_contracts_fields():
    found = [m for _, topic, m in story() if topic == "mind/decision"]
    assert found
    for m in found:
        assert set(m) - {"quiet"} == {"id", "cause", "cause_id", "acts", "said"} and m.get("quiet") is None  # `quiet` is left out when it spoke, as pai-mind does
        assert m["cause"] in ("line", "moment", "repair") and isinstance(m["said"], bool)
        assert all(set(act) == {"actor", "verb", "setting"} and act["actor"] in ACTORS for act in m["acts"])


def test_an_impulse_has_the_contracts_fields():
    held = sim_brain.impulses(0, 12, 0)["impulses"]
    for each in held:
        assert set(each) == {"id", "skill", "kind", "words", "plain", "person", "since_us", "until_us", "facts"}
        assert each["kind"] in ("owed", "moment", "own") and each["until_us"] > each["since_us"]
        assert all(isinstance(v, (int, float, str, bool)) for v in each["facts"].values())  # numbers and states only
    assert sim_brain.impulses(0, 30, 0) is None


def test_body_posture_has_the_contracts_fields():
    for t in range(0, 60):
        m = sim_brain.posture(0, t, 0)
        assert set(m) == {"stand", "share", "aim", "moving", "at_us"} and set(m["aim"]) == {"yaw_rad", "pitch_rad"}
        assert m["stand"] in ("folded", "rising", "standing", "folding") and isinstance(m["moving"], bool)


def test_the_world_views_self_and_open_have_the_contracts_fields():
    for t in range(0, 60):
        w = sim_brain.world(0, t, 0)
        assert w["open"] in OPENS
        me = w["self"]
        assert set(me) == {"doing", "last", "mood", "needs", "health", "posture", "waiting"}
        assert len(me["last"]) <= 8
        assert me["posture"]["stand"] in ("folded", "rising", "standing", "folding") and 0 <= me["posture"]["share"] <= 100
        assert all(set(each) == {"ask", "cause", "act", "outcome", "why"} and each["outcome"] in OUTCOMES for each in me["last"])
        assert all(set(each) == {"who", "what", "since_us"} for each in me["doing"])
        assert all(set(each) == {"kind", "since_us"} for each in me["waiting"])


def test_the_story_has_no_words_and_every_outcome_follows_a_cause():
    seen = {m["id"] for _, topic, m in story() if topic == "mind/decision"}
    for _, topic, m in story():
        assert WORDS.isdisjoint(m), topic
        if topic == "robot/outcome" and m["cause"]:
            assert m["cause"] in seen


def test_two_loops_do_not_share_an_id():
    ids = lambda n: {m.get("id") or m.get("ask") for _, _, m in story(n)} - {None}
    assert ids(0) and not ids(0) & ids(1)


def test_the_fixtures_are_the_story():
    """One message per topic and the story's timeline, for a panel to copy from; run this file with --regen to rewrite them."""
    made = {
        "contract": "os/docs/brain-v3-contract.md 0.1",
        "length_s": sim_brain.LENGTH,
        "events": [{"at_s": s, "topic": t, "message": m} for s, t, m in story(0, 0)],
        "skills/impulses": sim_brain.impulses(0, 12, 0),
        "world/state": {str(t): sim_brain.world(0, t, 0) for t in (0, 6, 12, 19, 33, 45, 56)},
    }
    if not FIXTURES.exists():
        FIXTURES.write_text(json.dumps(made, indent=1) + "\n")
    assert json.loads(FIXTURES.read_text()) == json.loads(json.dumps(made)), "regenerate: delete the file and run this test"


class Clock:
    now = 0.0

    def __call__(self):
        return self.now


def test_a_feed_plays_the_story_on_a_bridge():
    with closing(testing.lamp_bridge(fast=True)) as bridge:
        said = []
        emit = bridge.emit
        bridge.emit = lambda topic, payload, **kw: (said.append((topic, payload)), emit(topic, payload, **kw))[1]
        clock = Clock()
        feed = sim_brain.Feed(bridge, clock=clock)
        for second in range(0, 61):
            clock.now = float(second)
            feed.step()
        topics = [topic for topic, _ in said]
        assert topics.count("robot/outcome") == 5 and topics.count("policy/decisions") == 3
        assert topics.count("mind/decision") == 2
        assert topics.count("world/state") >= 55  # each second, and when the story changes it
        assert bridge.kept["world/state"]["open"] in OPENS
        assert bridge.kept["world/state"]["self"]["posture"]["stand"] == "folded"
        assert bridge.kept["skills/impulses"] == {"impulses": []}
        clock.now = 61.0 + 12  # the next loop: new ids
        feed.step()
        held = [each for topic, each in said if topic == "skills/impulses" and each["impulses"]]
        assert held[-1]["impulses"][0]["id"].startswith("L1-")


def test_the_mirror_fake_bridge_plays_the_same_story():
    """sdk/apps/mirror/dev/fake_bridge.py --brain-demo loads sim_brain.py, so its page and pai sim's see one story."""
    pytest.importorskip("PIL")  # the fake bridge's test camera
    import importlib.util

    source = Path(__file__).resolve().parents[2] / "apps" / "mirror" / "dev" / "fake_bridge.py"
    spec = importlib.util.spec_from_file_location("fake_bridge_for_brain", source)
    fake = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fake)
    bridge = fake.Bridge(Path("."))
    assert bridge.brain is None  # nothing is played unless asked
    bridge.brain_demo()
    said = []
    publish = bridge.publish
    bridge.publish = lambda topic, message, **kw: (said.append((topic, message)), publish(topic, message, **kw))[1]
    steps = {step.__name__: step for _, step in bridge.others()}
    clock = Clock()
    bridge.brain.clock, bridge.brain.started = clock, 0.0
    for second in range(0, 61):
        clock.now = float(second)
        steps["world"](0)  # its own fields
        steps["brain"](0)  # the story
    topics = [topic for topic, _ in said]
    assert topics.count("robot/outcome") == 5 and topics.count("policy/decisions") == 3 and topics.count("mind/decision") == 2
    world = [m for topic, m in said if topic == "world/state"]
    assert world and all("self" in m and m["open"] in OPENS and "person" in m for m in world)
