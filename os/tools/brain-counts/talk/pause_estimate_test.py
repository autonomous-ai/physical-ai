"""python3 -B pause_estimate_test.py"""
from pause_estimate import first_sound, measure


def pause(at, line, until, pending=True, **extra):
    return at, "hearing/line", dict(line=line, until_us=until, words="ok",
                                   sound={"person_pending": pending}, **extra)


def final(at, line, **extra):
    return at, "hearing/line", dict(line=line, final=True, **extra)


def test():
    counts, times, pairs = measure([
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
    assert pairs == []
    assert times == {"estimate": [10], "no estimate": [4],
                     "final with score": [5], "final without score": [9]}
    assert counts == {"pending": 7, "resumed": 1, "superseded": 1, "incomplete": 1,
                      "no score or flag": 1, "available at pause": 1, "malformed": 1}
    assert not measure([pause(1, "i", 1, False), final(8, "i", person_sure=98)])[1]


def test_pairing():
    def answer(at, line, until, finished="yes", **extra):
        return at, "call/pause", dict(line=line, until_us=until, finished=finished, **extra)

    _, _, pairs = measure([
        pause(10, "a", 1), answer(11, "a", 1, "asked"), answer(12, "a", 1, to_others=False),
        answer(13, "a", 1, theirs=[0, 1]), answer(14, "a", 2), answer(15, "b", 1),
        answer(20, "a", 1, "no"), answer(25, "a", 1), pause(30, "a", 1, False),
        pause(40, "b", 2), pause(45, "b", 2, False), answer(68, "b", 2),
        pause(70, "c", 3), answer(74, "c", 3, "not_known"), final(75, "c"),
    ])
    assert pairs == [(20, 10), (5, 28)]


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
    test_pairing()
    test_playback()
