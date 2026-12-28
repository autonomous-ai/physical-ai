async def sit(robot):
    """Sits down low and stays so, until somebody asks for another height: "sit down"."""
    await robot.gesture("stand", share=30)
