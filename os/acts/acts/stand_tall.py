async def stand_tall(robot):
    """Stands up to its full height, as tall as it goes, and stays so: "stand up", "stand up straight", "back to your normal height"."""
    await robot.gesture("stand", share=100)
