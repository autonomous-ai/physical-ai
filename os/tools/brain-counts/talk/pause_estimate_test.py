"""python3 -B pause_estimate_test.py"""
from pause_estimate import measure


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


if __name__ == "__main__":
    test()
