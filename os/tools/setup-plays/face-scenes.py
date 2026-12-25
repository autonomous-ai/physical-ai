"""Face learning, 201–240. The first question is the one on the phone."""
from random import Random

NAMES = """Ava Blake Cora Devon Emma Finn Grace Hana Irene Jade
Kira Liam Mae Noah Owen Pia Quinn Rosa Sam Theo
Uma Vera Will Yara Zane Alice Bruno Celia Dalia Eli
Freya Greta Hugo Iris Jane Ken Luca Milo Nora Olive""".split()


def person(n):
    return NAMES[n-201], ("direct", "far", "pair", "later")[(n-201)//10]


def scenario(n, handoff):
    name, kind = person(n)
    draw = Random(n)
    now = draw.randint(14, 17)
    events = [(2, "camera open"), (draw.randint(4, 7), draw.choice(("arrive", "arrive left", "arrive right"))), (9, "sit")]
    turns = [dict(when="Heard of the lamp's words", again=True, first_ms=200, say="yes")]
    expected = []
    if kind == "later":
        events += [(now, "say Hey Lamp, I will do that later."), (now+7, "leave"),
                   (now+30, "face new"), (now+32, "arrive"), (now+34, "sit")]
        turns.append(dict(when="do that later", say="Of course."))
        expected.append("Of course.")
        now += 40
    elif kind == "far":
        events.append((now-4, "far"))
    elif kind == "pair":
        events.append((now-4, "another arrives"))

    assert handoff["n"] == n and handoff["saved"] == name and handoff["kind"] == kind
    words = handoff["request"].removeprefix("Hey Lamp, ")
    assert words == f"my name is {name}. Please remember my face."
    turns += [dict(role="user", when="please remember my face", again=True, first_ms=draw.randint(350, 700),
                   calls=[dict(name="remember_face", arguments=dict(name=name, said=words))]),
              dict(role="tool", when="too_far", say="Come closer and ask again."),
              dict(role="tool", when="two_faces", say="Please face me on your own and ask again."),
              dict(role="tool", when=name, say=f"I remember you {name}."),
              dict(role="tool", say="I could not save that."),
              dict(when="I am back at the desk", say="Welcome back."),
              dict(again=True, say="Okay.")]
    events.append((now, f"say Hey Lamp, {words}"))
    if kind in ("far", "pair"):
        expected.append("Come closer and ask again." if kind == "far" else "Please face me on your own and ask again.")
        events.append((now+11, "near" if kind == "far" else "another leaves"))
        now += draw.randint(15, 17)
        events.append((now, f"say Hey Lamp, {words}"))
    expected += [f"I remember you {name}.", "Welcome back."]
    events += [(now+12, "leave"), (now+25, "face new"), (now+31, "arrive"), (now+33, "sit"),
               (now+39, "say Hey Lamp, I am back at the desk."), (now+48, "end")]
    return events, turns, [dict(name=name, group=kind, expected=expected, phone=handoff)]


if __name__ == "__main__":
    import json
    print(json.dumps({n: person(n) for n in range(201,241)}))
