"""Fictional setup accounts. First talk, consent, leave, return on a new track."""
from random import Random

NAMES = """Ava Blake Cora Devon Emma Finn Grace Hana Irene Jade
Kira Liam Mae Noah Owen Pia Quinn Rosa Sam Theo
Uma Vera Will Yara Zane Alice Bruno Celia Dalia Eli
Freya Greta Hugo Iris Jane Ken Luca Milo Nora Olive
Ravi Sol Tara Vincent Wendy Zoe Arlo Bea Cory Dana
Evan Fran Gus Hope Isla Jack Leo Max Nina Opal""".split()

KINDS = ("plain", "wrong", "slow", "close-joining", "close-connected", "wrong-slow")


def person(n):
    return NAMES[n-301], KINDS[(n-301)//10]


def scenario(n, handoff):
    name, kind = person(n)
    assert (handoff["n"], handoff["saved"], handoff["kind"]) == (n, name, kind)
    draw = Random(n)
    hello = draw.randint(13, 16)
    now = hello + 10
    words = f"my name is {name}. Please remember my face."
    events = [
        (2, "camera open"), (draw.randint(4, 7), draw.choice(("arrive", "arrive left", "arrive right"))),
        (9, "sit"), (hello, "say Hey Lamp, can you hear me?"), (now, f"say Hey Lamp, {words}"),
        (now+12, "leave"), (now+25, "face new"), (now+31, "arrive"), (now+33, "sit"),
        (now+39, "say Hey Lamp, I am back at the desk."), (now+48, "end"),
    ]
    # The script asks for consent. Only a real remember_face result can unlock the positive reply.
    expected = ["I can hear you.", f"I remember you {name}.", "Welcome back."]
    turns = [
        dict(when="Heard of the lamp's words", again=True, first_ms=200, say="yes"),
        dict(role="user", when="can you hear me", first_ms=300, say=expected[0]+" May I remember your face?"),
        dict(role="user", when="please remember my face", again=True, first_ms=draw.randint(350,700),
             calls=[dict(name="remember_face", arguments=dict(name=name, said=words))]),
        dict(role="tool", when=name, say=expected[1]),
        dict(role="tool", say="I could not save that."),
        dict(when="I am back at the desk", say=expected[2]),
        dict(again=True, say="Okay."),
    ]
    return events, turns, [dict(name=name, group=kind, expected=expected, phone=handoff)]


if __name__ == "__main__":
    import json
    print(json.dumps({n: person(n) for n in range(301,361)}))
