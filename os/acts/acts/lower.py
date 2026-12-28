async def lower(robot):
    """Its whole body gets a little less tall and stays so, not all the way down: "get lower". Its light and its voice have their own ways."""
    await robot.gesture("stand", share=60)
