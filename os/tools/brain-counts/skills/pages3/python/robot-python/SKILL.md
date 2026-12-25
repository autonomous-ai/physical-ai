---
name: robot-python
description: Someone asks the robot to do something with its body or its light. You write a short Python program for it.
---

# Move the robot with a short Python program

Write the program and run it in the terminal with the robot's Python: `@PYTHON@ - <<'EOF'`, your lines, `EOF`.

```python
import pai

with pai.connect() as robot:
    done = robot.call("body/mood", {"gesture": "nod"})     # one move; it returns when the move is made
    print(done.get("you_see"))                             # what your eyes see after it
    robot.call("actions/call", {"name": "light_colour", "args": {"colour": "blue"}})
```

Print what you need to know: what is printed comes back to you, and nothing else does.

- **Moves:** @MOVES@.
- **Lights:** `light_on`, `light_off`, `light_brighter`, `light_dimmer`, and `light_colour` with white, warm, orange, yellow, red, pink,
  purple, blue, cyan or green.
