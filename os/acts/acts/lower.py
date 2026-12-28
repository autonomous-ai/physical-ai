async def lower(robot):
    """Gets a bit lower and stays so, until somebody asks for another height: "get lower", "you're too tall"."""
    await robot.gesture("stand", share=60)
