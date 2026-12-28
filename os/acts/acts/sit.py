STAYS = True


async def sit(robot):
    """Its whole body goes down as low as it can and stays there: "sit down"."""
    await robot.gesture("stand", share=30)
