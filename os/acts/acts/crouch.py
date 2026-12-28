STAYS = True


async def crouch(robot):
    """Its whole body gets a little less tall and stays so, not all the way down: "get lower"."""
    await robot.gesture("stand", share=60)
