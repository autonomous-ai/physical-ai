"""Six small moves, one after the other."""
import pai

with pai.connect() as robot:
    for move in ("happy_wiggle", "look_left", "look_right", "bob", "nod", "stand"):
        print(move, robot.call("body/mood", {"gesture": move}))
