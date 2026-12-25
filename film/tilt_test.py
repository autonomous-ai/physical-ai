async def tilt_test(robot):
    """A test: the head's roll alone, held two seconds, then the base's turn alone, as far and as long."""
    await robot.move({"tilt": 16}, hold=2)
    await robot.move({"turn": 16}, hold=2)
