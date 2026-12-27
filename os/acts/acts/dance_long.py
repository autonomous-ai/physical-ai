NEEDS = ("body", "light")


async def dance_long(robot):
    """A long dance, for when somebody asks for one: three dances in a row, half a minute."""
    robot.light("warm", level=2)
    for dance in ["music_groove", "music_waltz", "music_hype"]:
        await robot.play(dance)
