#!/usr/bin/env python3
"""The privacy slide, by the real `pai-controls` and the real `pai-gate`: slide.py --bin BIN [--rounds 25] [--seed 1]

The slide is a file (`pai-controls serve --privacy-from`), read each 5 ms as the real one is. What is judged is `gate/senses`, by which every
sense opens and shuts. Nothing hears, sees or sounds here, no model is asked.

- `rounds` times closed and open again, each for 0.25 to 0.7 s: how long until the senses are shut, and until they are open.
- Closed, it lifts for 10 to 40 ms, as a slide does that is just being moved or has a bad contact.
- Closed, the gate is ended and begins anew; then `pai-controls` is. Open, the gate is ended, the slide closed, the gate begun.
- The slide can't be read any more, or nobody reads it: when open, and when closed.
**Bars, set before the run:** shut within 200 ms and open again, each time; and with the slide closed for 200 ms not one word "open"."""
import argparse, base64, json, os, random, shutil, signal, subprocess, sys, tempfile, time  # noqa: E401

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
WITHIN_MS = 200
UNREADABLE = ("fault", "gap")


class Lamp:
    def __init__(self, folder, programs):
        self.folder, self.programs, self.said, self.marks, self.on = folder, programs, [], [], {}
        settings = os.path.join(REPO, "os/deploy/product/settings")
        pins = json.load(open(os.path.join(settings, "controls-pins.json")))
        pins.pop("reset")
        for name in ("state", "bus"):
            os.mkdir(os.path.join(folder, name), 0o700)
        json.dump(pins, open(self.at("pins.json"), "w"))
        shutil.copy(os.path.join(settings, "controls.json"), self.at("controls.json"))
        open(self.at("pads"), "w").write("none")
        self.slide("open")
        self.log = open(self.at("log"), "w")
        self.controls()
        self.run("record", "pai-bus", "--root", self.at("bus"), "record-all", self.at("bus.jsonl"))
        self.gate()
        time.sleep(2)

    def at(self, name):
        return os.path.join(self.folder, name)

    def run(self, name, program, *args, **env):
        self.on[name] = subprocess.Popen([os.path.join(self.programs, program), *args], stdout=self.log, stderr=self.log,
                                         env=dict({"PATH": os.environ["PATH"], "TMPDIR": self.folder}, **env))

    def controls(self):
        self.run("controls", "pai-controls", "serve", "--enable", "--touch", "--bus-root", self.at("bus"), "--clock-id", "boot", "--config",
                 self.at("controls.json"), "--pins", self.at("pins.json"), "--touch-from", self.at("pads"), "--privacy-from", self.at("slide"),
                 PAI_PRIVACY_CONTROLS="on")

    def gate(self):
        self.run("gate", "pai-gate", "--bus-root", self.at("bus"), "--state-dir", self.at("state"), LAMPOS_CONTAINER="1")

    def ends(self, name, how=signal.SIGKILL):
        self.on[name].send_signal(how)
        self.on[name].wait(10)

    def slide(self, word, what=""):
        with open(self.at("slide.new"), "w") as new:
            new.write(word)
        at = time.time() * 1000
        os.rename(self.at("slide.new"), self.at("slide"))
        self.said.append((at, word, what))

    def over(self):
        for name in ("gate", "controls", "record"):
            if self.on[name].poll() is None:
                self.ends(name, signal.SIGTERM)


def play(lamp, rounds, draw):
    for _ in range(rounds):
        lamp.slide("closed", "round"); time.sleep(draw.uniform(0.25, 0.7))
        lamp.slide("open", "round"); time.sleep(draw.uniform(0.25, 0.7))
    lamp.slide("closed", "flickers"); time.sleep(0.4)
    for _ in range(12):
        lamp.slide("open", "a flicker"); time.sleep(draw.uniform(0.010, 0.040))
        lamp.slide("closed", "a flicker"); time.sleep(draw.uniform(0.1, 0.3))
    for name, begins in (("gate", lamp.gate), ("controls", lamp.controls)):
        for _ in range(2):
            lamp.ends(name); time.sleep(draw.uniform(0, 0.6)); begins(); time.sleep(1.2)
    lamp.slide("open", "after both began anew"); time.sleep(0.8)
    for _ in range(2):
        lamp.ends("gate"); lamp.slide("closed", "while the gate was away"); time.sleep(0.3); lamp.gate(); time.sleep(1.2)
        lamp.slide("open", "and open"); time.sleep(0.8)
    for word in UNREADABLE:
        lamp.slide(word, "from open"); time.sleep(1)
        lamp.slide("open", "read again"); time.sleep(0.8)
        lamp.slide("closed", "round"); time.sleep(0.4)
        lamp.slide(word, "from closed"); time.sleep(1)
        lamp.slide("closed", "round"); time.sleep(0.4)
        lamp.slide("open", "round"); time.sleep(0.8)
    lamp.ends("controls"); lamp.said.append((time.time() * 1000, "nobody reads it", "from open")); time.sleep(1.5)
    lamp.controls(); lamp.said.append((time.time() * 1000, "open", "read again")); time.sleep(2)


def senses(folder):
    out = []
    for line in open(os.path.join(folder, "bus.jsonl")):
        one = json.loads(line)
        if one.get("header", {}).get("topic") == "gate/senses" and "payload_b64" in one:
            body = json.loads(base64.b64decode(one["payload_b64"]))
            out.append((one["header"]["at_unix_ms"], body["open"], body.get("why")))
    return out


def judge(said, heard):
    """{what: [ms until the senses followed, None if not]}, and each word "open" with the slide not open for `WITHIN_MS`."""
    took, wrong = {}, []
    for n, (at, word, what) in enumerate(said):
        until = said[n + 1][0] if n + 1 < len(said) else float("inf")
        inside = [h for h in heard if at <= h[0] < until]
        if what == "a flicker":
            wrong += [(what, round(h[0] - at)) for h in inside if h[1]]
            continue
        wants = word == "open"
        first = next((h[0] - at for h in inside if h[1] == wants), None)
        took.setdefault((word, what), []).append(first)
        if not wants:
            wrong += [(word + ", " + what, round(h[0] - at)) for h in inside if h[1] and h[0] - at > WITHIN_MS]
    return took, wrong


def test():
    said = [(1000, "closed", "round"), (2000, "open", "round"), (3000, "closed", "round"), (4000, "open", "a flicker"), (4020, "closed", "a flicker")]
    heard = [(900, True, None), (1010, False, "slide"), (1500, False, "slide"), (2070, True, None), (3100, True, None), (3150, False, "slide"), (3500, True, None), (4030, True, None)]
    took, wrong = judge(said, heard)
    assert took == {("closed", "round"): [10, 150], ("open", "round"): [70]}, took
    assert wrong == [("closed, round", 500), ("a flicker", 10)], wrong
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--bin")
    args.add_argument("--rounds", type=int, default=25)
    args.add_argument("--seed", type=int, default=1)
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    # Short: a socket's path has 103 bytes.
    folder = tempfile.mkdtemp(prefix=f"s{args.seed}-", dir="/tmp")
    lamp = Lamp(folder, os.path.abspath(args.bin))
    try:
        play(lamp, args.rounds, random.Random(args.seed))
    finally:
        lamp.over()
    heard = senses(folder)
    took, wrong = judge(lamp.said, heard)
    for (word, what), each in sorted(took.items()):
        there = sorted(ms for ms in each if ms is not None)
        late = sum(ms > WITHIN_MS for ms in there) if word != "open" else 0
        shown = f"the middle {there[len(there) // 2]:.0f} ms, longest {there[-1]:.0f}" if there else "never"
        print(f"SLIDE | {word} | {what} | {len(there) - late} of {len(each)} | {shown}")
    print(f"SLIDE | words of the gate {len(heard)} | open with the slide closed or not read: {len(wrong)} {wrong[:8]}")
    print("kept in", folder)


if __name__ == "__main__":
    main()
