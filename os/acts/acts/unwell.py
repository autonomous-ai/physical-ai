# The droop is the designer's `sleepy`, slower. One pale breath goes over it: a creature that is under the weather, and no warning light.
from pai_act.flow import Flow, breathe, glow

SLOWER = 0.6
BREATH_S = 10


async def unwell(robot, size=1.0, speed=1.0):
    """Droops slowly while its light goes pale and low and breathes once: something in me isn't working, I'm a little unwell."""
    droops = robot.play("sleepy", size=size, speed=SLOWER * speed)
    # The light alone of a flow whose body stands still: a beat is a second.
    pale = Flow(
        body=[(BREATH_S, {})],
        light=[(0, glow("white", 0.04)), (0.1, breathe("white", 0.04, 0.16, BREATH_S), 1.5)],
        beat=1 / speed,
    )
    step_ms = 100
    frames = [pale.ring(i * step_ms / 1000 * speed) for i in range(round(BREATH_S / speed * 1000 / step_ms) + 1)]
    robot.light("white", frames=frames[:101], step_ms=step_ms, beside=droops)
    await droops
