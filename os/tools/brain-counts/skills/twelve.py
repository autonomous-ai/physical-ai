"""Builder #2's twelve tools (three/tools.json, three/robot.py) on the pretend body, as an MCP server for Hermes: ROBOT is the body's address.
Their names, words, checks and answers are his; only the way to the body differs, the SDK's `pai` in place of the virtual lamp's bus."""
import os, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "three"))
import pai
import robot


class Pretended(robot.Robot):
    def __init__(self):
        self.body = pai.connect()

    def _act(self, kind, what, args=None, wait=True):
        if kind == "skill" and what != "pose":
            raise robot.NotDone(f"no skill {what!r} here")
        told = (self.body.call("body/mood", {"gesture": what}) if kind == "body" else
                self.body.call("actions/call", {"name": "set_pose" if kind == "skill" else what, "args": args or {}}))
        if not told.get("sent", told.get("ok")):
            raise robot.NotDone(told.get("why") or "refused")
        self.seen = told.get("you_see")
        return "done"

    def look(self, where):
        self._act("body", {"person": "aim_user", "ahead": "aim_wall"}.get(where, "aim_" + where))
        return {"you_see": self.seen or "nothing much"}

    def say(self, text):
        self.body.call("voice/say", {"text": text})
        return "said"

    def state(self):
        return {"someone_here": True}

    def wait_for(self, event, at_most_s=30):
        raise robot.NotDone("nothing happens in this room")

    def stop(self):
        self.body.call("actions/call", {"name": "stop", "args": {}})
        return "stopped"


if __name__ == "__main__":
    robot.serve(Pretended())
