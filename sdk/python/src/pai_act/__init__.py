"""Acts: what a robot does by name, each a Python function in a file of its own.

An act is ``acts/<name>.py`` in the robot's library, with one function of the same name::

    async def shy(robot):
        \"\"\"It sinks back, looks up from under and glows pink.\"\"\"
        robot.light("pink")
        await robot.move("small", {"pose": "peek_far", "left": 20})

The first line under the function says what it shows: that line is what the robot's minds read.
A new file is a new act, with nothing to build or start again.

``python3 -m pai_act`` runs one for ``pai-act``, which gives each thing it asks its turn. It loads
nothing of the rest of the SDK, as a person waits while it starts.
"""

from .motion import Library
from .robot import End, Robot

__all__ = ["End", "Library", "Robot"]
