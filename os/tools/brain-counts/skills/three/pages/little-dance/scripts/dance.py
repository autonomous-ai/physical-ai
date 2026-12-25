#!/usr/bin/env python3
"""A little dance: six moves, fixed, each as the one before it is over."""
import os, sys

sys.path.insert(0, os.environ.get("ROBOT_PY") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../.."))
from robot import NotDone, Robot

MOVES = ["bob", "tilt", "look_left", "look_right", "bob", "happy_wiggle"]

robot = Robot()
try:
    robot.dance(MOVES)
except NotDone as why:
    sys.exit(f"the dance ended early: {why}")
finally:
    robot.close()
