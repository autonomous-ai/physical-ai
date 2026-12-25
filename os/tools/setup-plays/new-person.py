"""First talk with a second arrival, or a request to learn a face and a return."""
import random


def scenario(seed):
    draw = random.Random(f"setup-{seed}")
    name = "Alia Bea Cleo Dina Ella Faye Gwen Hana Iris Jules Kira Luca Milo Nora Ola Pete Quin Rina Sam Theo".split()[(seed-1) % 20]
    start = draw.randint(13, 17)
    join = seed <= 100
    events = [(2, "camera open"), (draw.randint(4, 6), draw.choice(("arrive left", "arrive right", "arrive"))), (9, "sit")]
    turns = [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "yes"}]
    lines = []

    def line(at, words, answer, first=True, call=None):
        events.append((at, f"say Hey Lamp, {words}."))
        lines.append(dict(words=words, answer=answer, first_talk=first))
        turn = dict(when=words, first_ms=draw.randint(300, 700))
        if call:
            turn["calls"] = [call]
        else:
            turn["say"] = answer
        turns.append(turn)

    if join:
        line(start, "this is our first day together", "Hello there.")
        at = start + draw.randint(8, 10)
        events.append((at, "another arrives"))
        line(at+5, f"I am {name} and I just joined", f"Welcome {name}.")
        events.append((at+14, "another leaves"))
        line(at+40, "it is just me again", "Welcome back.", False)
    else:
        at = start
        words = f"my name is {name}, please remember my face"
        line(at, words, f"I remember you {name}.", call=dict(name="remember_face", arguments=dict(name=name, said=words)))
        turns.extend([dict(role="tool", when=name, say=f"I remember you {name}."),
                      dict(role="tool", say="I could not save that.")])
        events += [(at+13, "leave"), (at+24, "face new"), (at+31, "arrive"), (at+34, "sit")]
        line(at+40, "I am back at the desk", "Good to see you.", False)
    events.append((at+51, "end"))
    turns.append(dict(again=True, say="Okay."))
    return events, turns, [dict(lines=lines, name=name, setup_kind="join" if join else "face")]
