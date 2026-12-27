"""python3 -B pause_estimate_test.py"""
from pause_estimate import first_sound, measure


def pause(at, line, until, pending=True, **extra):
    return at, "hearing/line", dict(line=line, until_us=until, words="ok",
                                   sound={"person_pending": pending}, **extra)


def final(at, line, **extra):
    return at, "hearing/line", dict(line=line, final=True, **extra)


def test():
    counts, times = measure([
        pause(10, "a", 1), pause(12, "a", 1, again="better"),
        pause(14, "a", 1, False, since_name=True),
        pause(20, "a", 1, False, person_sure=0), final(22, "a"),
        pause(23, "b", 2), pause(27, "b", 2, False),
        pause(28, "c", 3), final(33, "c", person_sure=95),
        pause(40, "d", 4), pause(41, "d", 5),
        pause(43, "d", 4, False, person_sure=90), final(50, "d"),
        pause(51, "e", 6), (52, "hearing/turn", {"line": "e", "state": "resumed"}),
        final(57, "e"), pause(58, "f", 7), pause(60, "g", 8, False),
        pause(62, "h", 9, False, person_sure=100), (None, None, None),
    ])
    assert times == {"estimate": [10], "no estimate": [4],
                     "final with score": [5], "final without score": [9]}
    assert counts == {"pending": 7, "resumed": 1, "superseded": 1, "incomplete": 1,
                      "no score or flag": 1, "available at pause": 1, "malformed": 1}
    assert not measure([pause(1, "i", 1, False), final(8, "i", person_sure=98)])[1]


def test_playback():
    def verdict(line, why="for_me", confirmed=False, settled=True):
        return 0, "call/verdict", dict(line=line, settled=settled, name_confirmed=confirmed,
                                       called={"open": True, "why": why})

    def play(ask, us, samples=20):
        return 0, "speaker/played", {"of": ask, "start_us": us, "from": 0, "to": samples}

    def answer(line, ask):
        return 0, "voice/line", {"answers": line, "ask": ask}

    def end(line):
        return final(90, line, start_us=100_000, sound={"for_ms": 50})

    counts, waits = first_sound([
        verdict("a"), verdict("a"), end("a"), play("other", 151_000),
        play("x", 152_000, 0), play("x", 220_000), play("x", 210_000),
        answer("a", "x"), answer("a", "y"), play("y", 180_000),
        verdict("b"), end("b"), answer("b", "z"), play("z", 140_000),
        verdict("c"), verdict("d"), end("d"), verdict("e"), end("e"), answer("e", "silent"),
        verdict("f", "name"), verdict("g", confirmed=True), verdict("h", settled=False),
    ])
    assert counts == {"accepted without name": 5, "missing speech end": 1, "no linked reply": 1,
                      "no linked playback": 1, "overlap": 1}
    assert waits == [-10, 30]


if __name__ == "__main__":
    test()
    test_playback()
