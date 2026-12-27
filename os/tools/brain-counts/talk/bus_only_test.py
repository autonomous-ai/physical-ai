"""python3 -B bus_only_test.py"""

from bus_only import compare
from second_look_test import world


def test():
    final = {
        "line": "x",
        "words": "reply",
        "final": True,
        "sound": {"for_ms": 1000},
        "start_us": 5000000,
    }
    verdict = {"settled": True, "at_us": 9801000}
    times = (250, 400)
    worlds = [world(t) for t in [6200, 6300, 9400, 9500]]

    def show(pause=6501000, v=verdict, prior=None):
        return compare(
            (prior or []) + [final], worlds, pause, v, times, [(5100000, 5300000)]
        )

    assert show() == "play-overlap span=stable wait~3401ms near=no-sampled-change"
    assert show(None) == "play-overlap span=stable wait~3401ms"
    assert "noise-note" in show(prior=[dict(final, person_sure=0)])
    assert show(v=None) == "no-settlement"
    v = dict(verdict, score=0.58)
    assert "name-only-at-verdict" in show(v=v)
    for w in worlds[2:]:
        w["signals"]["name"] = {"began_us": 5200000, "sure_percent": 58}
        w["signals"]["faces"]["faces"].append({})
    assert (
        "name-later-sample" in show(v=v)
        and "span=view" in show()
        and "near=view" in show()
    )
    worlds[0]["signals"]["name"] = worlds[2]["signals"]["name"]
    assert "name-by-first" in show(v=v)


if __name__ == "__main__":
    test()
