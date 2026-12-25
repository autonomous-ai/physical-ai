"""Whether a light show somebody asked for keeps its light: show.py BIN FOLDER ACT...

Each show is asked on `act/request` as the talk asks it. While it plays come the lights that took it on the test lamp (26 Dec): the
answer's `dim`, its `settle`, an idea of the thinking's, and the point that goes round for the same line; then a new call, which is to be seen.
Whose light the ring shows is read from `light/show`."""
import base64
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lift_count import Lamp  # noqa: E402


def main():
    programs, folder, *acts = sys.argv[1:]
    lamp = Lamp(os.path.abspath(programs), folder)
    asked = []

    def ask(name, source, line, action, **more):
        at = time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000
        request = {"id": name, "at_us": at, "cause": line, "from": source, "action": action, **more}
        lamp.tell("act/request", "event", request, "pai_msgs/ActRequest")
        return at

    def light(what, level=3, **args):
        return {"kind": "light", "what": what, "args": {"level": level, **args}}

    try:
        lamp.tell("light/command", "latest", {"on": True, "colour": "white", "level": 5}, "pai_msgs/Light")
        time.sleep(8)
        for n, act in enumerate(acts):
            line = f"line-{n}"
            begun = ask(f"show-{n}", "talk", line, {"kind": "act", "what": act}, asked_by=line)
            lamp.until("its light", lambda: '"act-' in json.dumps(lamp.now("light/show")), 8)
            time.sleep(0.6)
            ask(f"dim-{n}", "talk", line, light("dim"), asked_by=line)
            time.sleep(1.5)
            ask(f"settle-{n}", "talk", line, light("settle"), asked_by=line)
            time.sleep(1.5)
            ask(f"idea-{n}", "thought", f"idea-{n}", light("red"))
            time.sleep(1.5)
            ask(f"thinks-{n}", "expression", "called", light("warm", 5, line=line, lasts_ms=1500))
            time.sleep(3)
            new = ask(f"call-{n}", "expression", "called", light("white", 5, lasts_ms=1500))
            asked.append([act, f"show-{n}", begun, new])
            lamp.until("its end", lambda: f'"show-{n}"' not in json.dumps(lamp.now("act/now")) and '"act-' not in json.dumps(lamp.now("light/show")), 90)
            time.sleep(4)
    finally:
        lamp.stop()
    shows, ends = [], {}
    with open(f"{folder}/rec.jsonl") as rows:
        for row in map(json.loads, rows):
            head = row.get("header", row)
            if head.get("topic") not in ("light/show", "robot/outcome") or not row.get("payload_b64"):
                continue
            value = json.loads(base64.b64decode(row["payload_b64"]))
            if head["topic"] == "light/show":
                shows.append((head["at_us"], (value.get("request") or {}).get("id") or ""))
            elif value.get("ask", "").startswith("show-"):
                ends[value["ask"]] = (head["at_us"], value["outcome"])
    for act, name, begun, new in asked:
        if name not in ends:
            print(f"CASE void {act}: no end was told")
            continue
        over, went = ends[name]
        during = [(at, whose) for at, whose in shows if begun <= at <= over]
        first = next((at for at, whose in during if whose.startswith("act-")), None)
        if first is None:
            print(f"CASE void {act}: its light was never on the ring ({went})")
            continue
        during = [row for row in during if row[0] >= first] + [(over, "")]
        took = {}
        for (at, whose), (then, _) in zip(during, during[1:]):
            whose = "its own" if whose.startswith("act-") else whose.rsplit("-", 1)[0] or "the person's"
            took[whose] = took.get(whose, 0) + (then - at) / 1e6
        others = {whose: round(s, 1) for whose, s in took.items() if whose != "its own"}
        kept = not set(others) - {"call"} and "call" in others and others["call"] < 2
        print(f"CASE {'ok ' if kept else 'BAD'} {act}: {went} after {(over - begun) / 1e6:.1f} s, its own light {took.get('its own', 0):.1f} s; others {others}", flush=True)


main()
