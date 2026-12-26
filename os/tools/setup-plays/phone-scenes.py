"""Fictional setup accounts. A first call, alone or with someone beside you."""
from random import Random

NAMES = """Ava Blake Cora Devon Emma Finn Grace Hana Irene Jade
Kira Liam Mae Noah Owen Pia Quinn Rosa Sam Theo
Uma Vera Will Yara Zane Alice Bruno Celia Dalia Eli
Freya Greta Hugo Iris Jane Ken Luca Milo Nora Olive
Ravi Sol Tara Vincent Wendy Zoe Arlo Bea Cory Dana
Evan Fran Gus Hope Isla Jack Leo Max Nina Opal""".split()


KINDS = ("plain", "wrong", "slow", "close-joining", "close-connected", "wrong-slow",
         "sleep", "sleep", "power", "power", "second", "second")


def person(n):
    return NAMES[(n-301) % len(NAMES)], KINDS[(n-301)//10]


def scenario(n, handoff):
    name, kind = person(n)
    assert (handoff["n"], handoff["saved"], handoff["kind"]) == (n, name, kind)
    draw = Random(n)
    hello = draw.randint(13, 16)
    question = (n-301) % 4 >= 2
    line = "Hey Lamp, can you hear me?" if question else "Hey Lamp"
    answer = "I can hear you." if question else "Hello there."
    events = [(2, "camera open"), (draw.randint(4, 7), draw.choice(("arrive", "arrive left", "arrive right"))),
              (9, "sit"), (hello, "say " + line), (hello+10, "end")]
    if kind == "second":
        events.extend([(hello-2, "another arrives"), (hello+5, "another leaves")])
    turns = [dict(when="Heard of the lamp's words", again=True, first_ms=200, say="yes"),
             dict(role="user", first_ms=draw.randint(300, 650), again=True, say=answer),
             dict(again=True, say="Okay.")]
    return events, turns, [dict(phone=handoff, line=line, answer=answer)]


if __name__ == "__main__":
    import json
    print(json.dumps({n: person(n) for n in range(301,421)}))
