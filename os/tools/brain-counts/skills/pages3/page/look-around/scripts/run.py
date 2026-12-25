"""Looks left, then right, and prints what the eyes see at each."""
import pai

with pai.connect() as robot:
    for side in ("left", "right"):
        print(side + ":", robot.call("body/mood", {"gesture": "aim_" + side}).get("you_see"))
