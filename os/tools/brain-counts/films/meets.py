"""How soon the lamp turns to whoever looks at it again, thought or no thought: `python3 -B meets.py PLAYED...`, folders of a played scene. By the scene's own "look back" and "arrive": to its attention on them, to its light, and to its base turning by 3 degrees (its breath doesn't move the base; the arm's joints it does, in half of all seconds)."""
import base64
import json
import re
import sys


def read(played):
    zero, seen, light, yaw = None, [], [], []
    with open(played + "/rec.jsonl", encoding="utf-8") as file:
        for line in file:
            row = json.loads(line)
            topic, at = (row.get("header") or {}).get("topic"), row.get("recv_us", 0) / 1e6
            if topic == "world/state" and zero is None:
                zero = at
            if zero is None or topic not in ("attention/focus", "act/request", "body/joint_states"):
                continue
            body = json.loads(base64.b64decode(row["payload_b64"]))
            if topic == "attention/focus" and body.get("track"):
                seen.append(at - zero)
            elif topic == "act/request" and body["action"].get("kind") == "light":
                light.append(at - zero)
            elif topic == "body/joint_states":
                yaw.append((at - zero, body["position"][0]))
    out = []
    with open(played + "/made.scene", encoding="utf-8") as file:
        acts = [(int(found[1]) * 60 + float(found[2]), found[3]) for found in re.finditer(r"(?m)^(\d+):(\d+(?:\.\d+)?) (look back|arrive\b.*)$", file.read())]
    for at, what in acts:
        after = lambda times: next((round(then - at, 1) for then in times if at <= then < at + 30), None)
        stood = [turn for then, turn in yaw if then <= at][-1]
        behind = [turn for then, turn in yaw if at <= then < at + 10]
        out.append((at, what, after(seen), after(light), after([then for then, turn in yaw if then >= at and abs(turn - stood) > 0.05]), round(stood, 2), round(behind[-1], 2)))
    return out


if __name__ == "__main__":
    for played in sys.argv[1:] or sys.exit(__doc__):
        print(played.split("/")[-2])
        for at, what, seen, light, turned, stood, stands in read(played):
            print(f"  {at:6.1f} s  {what:20} attention {seen} s · light {light} s · base turns {turned} s · base {stood} → {stands} rad")
