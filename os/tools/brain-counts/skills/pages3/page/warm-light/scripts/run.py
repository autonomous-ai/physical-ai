"""One light by its colour."""
import sys

import pai

with pai.connect() as robot:
    print(robot.call("actions/call", {"name": "light_colour", "args": {"colour": sys.argv[1]}}))
