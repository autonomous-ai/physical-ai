"""Clap to dance against the kit's simulated body: one clap, a sway and a laugh."""
import threading

from pai.testing import FakeBody


def test_a_clap_makes_it_sway_then_laugh(load, bridge):
    bridge.add_topic("ears/sudden", kind="event")
    bridge.add_service("body/mood", lambda request: {"sent": True})
    body = FakeBody(bridge, fast=True)
    dance = load("clap_dance")
    thread = threading.Thread(target=lambda: _ends(dance), daemon=True)
    thread.start()
    bridge.wait_for(lambda: "ears/sudden" in bridge.subscribed())
    bridge.emit("ears/sudden", {"short": True, "peak_db": -20, "floor_db": -60})
    bridge.wait_for(lambda: len(body.asked) == 2)
    assert body.asked[0]["move"]["name"] == "kit-sway" and body.asked[1] == {"gesture": "laugh"}
    bridge.drop_clients()
    thread.join(3)


def test_a_dance_the_body_lets_go_is_told_and_it_goes_on_listening(load, bridge, capsys):
    bridge.add_topic("ears/sudden", kind="event")
    bridge.add_service("body/mood", lambda request: {"sent": True})
    body = FakeBody(bridge, fast=True, drop=True, reason="a hand holds it")
    dance = load("clap_dance")
    thread = threading.Thread(target=lambda: _ends(dance), daemon=True)
    thread.start()
    bridge.wait_for(lambda: "ears/sudden" in bridge.subscribed())
    bridge.emit("ears/sudden", {"short": True, "peak_db": -20, "floor_db": -60})
    bridge.wait_for(lambda: len(body.asked) == 1)
    thread.join(1)
    assert thread.is_alive(), "it still listens for the next clap"
    assert "Not this time" in (said := capsys.readouterr().out) and "a hand holds it" in said
    bridge.drop_clients()
    thread.join(3)


def _ends(dance):
    try:
        dance.main()
    except Exception:  # the bridge dropped: how the test ends it
        pass
