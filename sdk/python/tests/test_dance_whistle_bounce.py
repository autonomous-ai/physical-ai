"""The wheel swings evenly, holds high, then blows steam on a single downward pull."""

import pytest

from pai_act.__main__ import acts
from pai_act.motion import Library
from test_acts import LAMP, Script, fits_every_lamp, taken_by_the_body


@pytest.mark.parametrize(("size", "speed"), [(1, 1), (0.5, 2), (2, 0.5), (2, 2)])
def test_dance_whistle_bounce(size, speed):
    name = "dance_whistle_bounce"
    names = {entry["name"] for entry in acts(Library(LAMP))}
    assert name in names and "whistle_bounce" not in names
    with Script(LAMP, act=name, args={"size": size, "speed": speed}) as script:
        light, move = script.hear(), script.hear()
        assert light["with"] == move["id"]
        script.say({"id": move["id"], "went": "did"})
        assert script.hear() == {"done": True}
    frames, step = move["drawn"]["frames"], move["drawn"]["step_ms"]
    taken_by_the_body(frames, step)
    fits_every_lamp(frames)
    duration = (len(frames) - 1) * step
    assert 8000 <= duration <= 15000
    assert all(frame[1] == 0 for frame in frames)

    def pose(beat):
        return frames[round(beat / 22.1 * (len(frames) - 1))]

    turns = [pose(1.5 + 3 * i)[2] for i in range(5)]
    assert all(a * b < 0 for a, b in zip(turns, turns[1:]))
    assert min(map(abs, turns)) > 100 and max(map(abs, turns)) - min(map(abs, turns)) < 5
    assert pose(16.3) == pose(17)
    assert pose(17)[4] > 100 and pose(19.3)[4] < 0
    ring = light["drawn"]
    white = max(range(len(ring["frames"])), key=lambda i: sum(map(min, ring["frames"][i])))
    assert min(map(min, ring["frames"][white])) > 105
    assert 17.8 < white * ring["step_ms"] / duration * 22.1 < 18.8
