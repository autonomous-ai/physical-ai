STAYS = True


async def stand_tall(robot):
    """Its whole body stands up to its full height and stays so: "stand up", "back to your normal height"."""
    await robot.gesture("stand", share=100)
