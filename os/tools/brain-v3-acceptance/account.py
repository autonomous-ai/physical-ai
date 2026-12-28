"""An invented calendar behind the real `pai-services`, beside a scene: `stand_in` of `crates/services/examples`, its days those of the scene.

argv: the lamp's folder, the `pai-bus` beside the other programs, the invented account's file (`crates/sim/scenes`)."""
import datetime
import json
import os
import sys

folder, bus, name = sys.argv[1:4]
here = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(here, "..", "..", "crates", "sim", "scenes", name)) as file:
    invented = json.load(file)
with open(os.path.join(folder, "scene-clock")) as file:
    _, unix_ms = file.read().split()[:2]
ahead = (datetime.datetime.fromtimestamp(int(unix_ms) / 1e3).date() - datetime.date.today()).days
for event in invented["events"]:
    event["day"] = "+%d" % (ahead + {"today": 0, "tomorrow": 1}[event["day"]])
store = os.path.join(folder, "account")
os.makedirs(store, mode=0o700, exist_ok=True)
file = os.path.join(store, "invented.json")
with open(file, "w") as out:
    json.dump(invented, out)
program = os.path.join(os.path.dirname(bus), "pai-stand-in-account")
os.execv(program, [program, "--store", store, "--run", store, "--invented", file, "--for-skills"])
