"""Six small moves, one after the other."""
import pai

with pai.connect() as robot:
    for move in ("bob", "tilt", "look_left", "look_right", "nod", "happy_wiggle"):
        print(move, robot.call("body/mood", {"gesture": move}))
