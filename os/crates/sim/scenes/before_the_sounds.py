from pai_act.flow import Flow


async def before_the_sounds(robot, size=1.0, speed=1.0):
    """A slow look aside and back that always lasts 5.5 s: the time before `four_sounds` that the act-sounds scenes' lines count on."""
    await Flow(
        body=[(1.4, {"turn": 6, "nod": 3}), (3.4, {"turn": 6, "nod": 3}), (5.1, {})],
        beat=1 / speed,
        size=size,
    ).play(robot)
