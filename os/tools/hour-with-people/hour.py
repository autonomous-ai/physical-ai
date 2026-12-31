#!/usr/bin/env python3
"""An hour with people at the lamp (os/docs/hour-with-people.md): shows one step at a time, keeps when it began, and counts afterwards.

    hour.py steps.json [--from 21] [--to 26]       # the screen, in the browser: Enter goes on, A again, S skips
    hour.py steps.json --count REC.jsonl           # one line for each step, from `pai-bus record-all`

The steps are the page's own table, so the two never differ. It prints numbers and kinds, never a word that was said.
The computer's clock and the lamp's must agree to a second: both take theirs from the net."""

import argparse
import base64
import http.server
import json
import os
import re
import threading
import time
import webbrowser

HERE = os.path.dirname(os.path.abspath(__file__))
PAGE = os.path.join(HERE, "..", "..", "docs", "hour-with-people.md")


# Step 12 says NOW by itself, so many seconds after it began, each time for so long; and what they read meanwhile.
NOWS, NOW_S = {12: (15, 35, 55)}, 3
READ = ("Tea was a medicine long before it was a drink. People chewed the leaves, or boiled them with onion, ginger and orange peel. "
        "Only when somebody left all of that out did it become what we know. For a long time the leaves were pressed into bricks, so that they "
        "could be carried over the mountains, and in some places a brick of tea was as good as money. Green and black tea come from the same bush. "
        "For the black one the leaves are rolled and left to stand in the air, until they turn dark by themselves, as a cut apple does. "
        "How long it should stand in the cup is a question over which families have fallen out.")


def steps():
    out = []
    with open(PAGE, encoding="utf-8") as page:
        lines = page.read().splitlines()
    for line in lines:
        cells = [cell.strip().replace("**", "") for cell in line.strip().strip("|").split("|")]
        if len(cells) == 7 and cells[0].isdigit():
            minute, second = cells[1].split(":")
            out.append(dict(n=int(cells[0]), at_s=int(minute) * 60 + int(second), who=cells[2], do=cells[3], say=cells[4], right=cells[5],
                            row=cells[6]))
    return out


def eyes():
    """What somebody has to look at, as nothing the lamp says shows it: the page's second table."""
    with open(PAGE, encoding="utf-8") as page:
        cells = [[cell.strip() for cell in line.strip("| ").split("|")] for line in page.read().splitlines() if line.startswith("| ")]
    return {int(two[0]): two[1] for two in cells if len(two) == 2 and two[0].isdigit()}


def lines(say):
    """The words to say, one by one, each with who says it (`you`, `friend`)."""
    out, now = [], "you"
    for speaker, words in re.findall(r'(you|friend):|"([^"]+)"', say):
        now = speaker or now
        if words:
            out.append({"who": now, "words": words})
    return out


class Hour:
    """Where the hour is: each step's begin, kept in the file at once, so that it goes on there if it is started again. `first`, if
    somebody gave it, is where it begins now, whatever is in the file; `last`, where it ends."""

    def __init__(self, path, first=None, last=None):
        self.path, self.plan, self.lock = path, steps(), threading.Lock()
        self.first, self.last, self.log = first, last or len(self.plan), []
        if os.path.exists(path):
            with open(path) as kept:
                self.log = json.load(kept)["log"]
        # Before its first key: an hour that was over when it was opened is somebody else's, and says so.
        self.opened = first is not None or not self.log
        self.was_over = first is None and self.step() is None

    def write(self):
        with open(self.path + ".new", "w") as out:
            json.dump({"log": self.log}, out)
        os.replace(self.path + ".new", self.path)

    def keep(self, step, what):
        self.log.append({"step": step, "what": what, "at": round(time.time() * 1000)})
        self.write()

    def step(self):
        """The step that is on: 0 before the first, None once all is over."""
        if self.opened:
            return 0
        return None if self.log[-1]["what"] == "end" else self.log[-1]["step"]

    def anew(self):
        """A new hour in this file. The one in it is kept beside it."""
        n = 1
        while os.path.exists(f"{self.path}.{n}"):
            n += 1
        os.replace(self.path, f"{self.path}.{n}")
        self.log, self.opened, self.was_over = [], True, False

    def press(self, key, on):
        """`on`: the step the key was pressed at. A second press for the same one does nothing."""
        with self.lock:
            step = self.step()
            if key == "new" and step is None:
                return self.anew()
            if step is None or str(step) != str(on):
                return
            if key == "again" and step:
                self.keep(step, "begin")
            elif key in ("next", "skip"):
                if key == "skip" and step:
                    self.keep(step, "skip")
                after = step + 1 if step else self.first or 1
                self.opened = False
                over = after > self.last
                self.keep(step if over else after, "end" if over else "begin")

    def screen(self):
        step = self.step()
        if step is None:
            return {"step": "over", "was_over": self.was_over}
        if step == 0:
            return {"step": 0, "first": self.first or 1}
        now, ran = self.plan[step - 1], time.time() - self.log[-1]["at"] / 1000
        after = self.plan[step]["at_s"] if step < len(self.plan) else 61 * 60 + 45
        looks = any(0 <= ran - at < NOW_S for at in NOWS.get(step, ()))
        return {"step": step, "of": self.last, "who": now["who"], "do": now["do"], "say": lines(now["say"]), "ran": round(ran),
                "takes": after - now["at_s"], "now": looks, "read": READ if step in NOWS else None}


class Door(http.server.BaseHTTPRequestHandler):
    hour = None

    def answer(self, body, kind):
        self.send_response(200)
        self.send_header("Content-Type", kind + "; charset=utf-8")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body.encode())

    def do_GET(self):
        if self.path == "/screen":
            return self.answer(json.dumps(self.hour.screen()), "application/json")
        with open(os.path.join(HERE, "screen.html"), encoding="utf-8") as page:
            self.answer(page.read(), "text/html")

    def do_POST(self):
        # A page from elsewhere can't set this header here, so none can press a key.
        if self.headers.get("X-Hour") != "1":
            return self.send_error(403)
        _, key, on = (self.path + "//").split("/")[:3]
        self.hour.press(key, on)
        self.answer(json.dumps(self.hour.screen()), "application/json")

    def log_message(self, *_):
        pass


def show(path, first, last, port, browser):
    Door.hour = Hour(path, first, last)
    door = http.server.ThreadingHTTPServer(("127.0.0.1", port), Door)
    at = f"http://127.0.0.1:{door.server_address[1]}/"
    print(f"The screen: {at}   Enter goes on, A does it again, S skips it. Ctrl-C ends the program, not the hour.", flush=True)
    if Door.hour.was_over:
        print(f"The hour in {path} is over. N on the screen begins a new one; this one is kept beside it.", flush=True)
    if browser:
        webbrowser.open(at)
    try:
        door.serve_forever()
    except KeyboardInterrupt:
        pass


def windows(log):
    """From when to when each step went: its last begin, up to whatever came next. One that was skipped has none."""
    out = {}
    for one, after in zip(log, log[1:] + [None]):
        if one["what"] == "begin":
            out[one["step"]] = (one["at"], after["at"] if after else one["at"] + 600_000)
        elif one["what"] == "skip":
            out.pop(one["step"], None)
    return out


TOPICS = {"world/state", "world/events", "voice/state", "voice/line", "hearing/line", "call/verdict", "controls/touch", "controls/pet", "act/request", "act/progress",
          "body/posture", "gate/senses", "gate/muted"}


def read(path):
    rows = []
    with open(path, encoding="utf-8") as lines:
        for line in lines:
            try:
                entry = json.loads(line)
                head = entry["header"]
                if head["topic"] in TOPICS:
                    rows.append((head["at_unix_ms"], head["topic"], json.loads(base64.b64decode(entry["payload_b64"]) or b"null") or {}))
            except (ValueError, KeyError, TypeError):
                continue  # a notice, a topic without its words, or the last line cut
    return sorted(rows, key=lambda row: row[0])


def first_heard(rows):
    """When each line was first heard, by the line. That says in which step it was said, for whatever is told of it later."""
    asked = {}
    for at, topic, body in rows:
        if topic in ("hearing/line", "call/verdict") and body.get("line"):
            asked.setdefault(body["line"], at)
    return asked


def answered(rows):
    """Each answer of the lamp's: when its question was first heard, when the answer was told, and the question's line. A long answer
    is told when it is over, and somebody may have gone on to the next step by then."""
    asked = first_heard(rows)
    return [(asked.get(b["answers"], at), at, b["answers"]) for at, topic, b in rows
            if topic == "voice/line" and b.get("by") not in (None, "person") and b.get("answers")]


class Step:
    def __init__(self, rows, begins, ends):
        self.rows, self.begins, self.ends = [row for row in rows if begins <= row[0] < ends], begins, ends
        self.answered = [(at, line) for asked, at, line in answered(rows) if begins <= asked < ends]

    def on(self, topic):
        return [(at, body) for at, kind, body in self.rows if kind == topic]

    def lines(self, answers):
        """What the lamp said: answers to what was asked in this step, or by itself. A remark of its own is told as by a skill."""
        if answers:
            return [at for at, _ in self.answered]
        return [at for at, b in self.on("voice/line") if b.get("by") not in (None, "person") and not b.get("answers")]

    def stops(self):
        """When each was said, or the hand laid on: not when the lamp had made up its mind. One "Stop." is told twice, from its
        sound and then from its word; the second has nothing left to end."""
        out = []
        for at, b in self.on("act/request"):
            if (b.get("action") or {}).get("kind") == "stop":
                said = at - (b.get("at_us", 0) - b.get("said_us", b.get("at_us", 0))) / 1000
                if not (out and said - out[-1] < 3000):
                    out.append(said)
        return out

    def quiet_after(self, at):
        rest = [when for when, b in self.on("voice/state") if b.get("state") == "resting" and when >= at]
        return rest[0] - at if rest else None

    def moves(self, status):
        return [at for at, b in self.on("act/progress") if b.get("kind") == "move" and b.get("status") == status]

    def events(self, kind):
        return [at for at, b in self.on("world/events") if b.get("kind") == kind]

    def people(self):
        return max([len(b.get("people") or []) for _, b in self.on("world/state")] or [0])

    def seconds(self, at):
        return f"{(at - self.begins) / 1000:.1f} s"


def ms(times):
    return ", ".join("never" if at is None else f"{at:.0f} ms" for at in times) or "-"


def count(rows, log):
    of = {n: Step(rows, *window) for n, window in windows(log).items()}
    out = []

    def row(n, right, told):
        if n in of:
            how = "SHOW" if right is None else "right" if right else "WRONG"
            out.append((n, how, told) if of[n].rows else (n, "WRONG", "nothing was recorded"))

    def own(n):
        return of[n].lines(False)

    def answers(n, least, most=None):
        """So many answers, and that somebody must have heard whether they were right."""
        if n in of:
            many = len(of[n].lines(True))
            fits = many >= least and (most is None or many <= most)
            row(n, None if fits else False, f"{many} answers to {least}, {len(own(n))} lines of its own, {of[n].people()} people at most")

    def stopped(n, least, within):
        """Its words end so soon after each stop."""
        if n in of:
            stops = of[n].stops()
            took = [of[n].quiet_after(at) for at in stops]
            hm = [1 for _, b in of[n].on("act/request") if (b.get("action") or {}).get("what") == "hm"]
            row(n, len(stops) == least and not hm and all(at is not None and at < within for at in took),
                f"{len(stops)} stops of {least}, silent after {ms(took)}, {len(hm)} 'hm' of 0")

    def came_back(n):
        if n in of:
            told, known = len(own(n)), any(one.get("person") for _, b in of[n].on("world/state") for one in b.get("people") or [])
            left, came = len(of[n].events("left")), len(of[n].events("arrived"))
            row(n, None if known and told and left and came else False,
                f"left {left}, arrived {came}, {'known' if known else 'not known'}, {told} lines of its own at {', '.join(map(of[n].seconds, own(n))) or 'no time'}, "
                f"{len(of[n].lines(True))} answers")

    def moved(n, least):
        if n in of:
            row(n, None, f"{len(of[n].lines(True))} answers to {least}, {len(of[n].moves('done'))} moves done, see the film")

    if 1 in of:
        came = of[1].events("arrived")
        row(1, len(came) == 1 and len(own(1)) <= 1, f"arrived {len(came)} times of 1, {len(own(1))} lines of its own, one at most")
    answers(2, 3)
    if 3 in of:
        row(3, None if len(own(3)) == 2 else False, f"{len(own(3))} timers told of 2, at {', '.join(map(of[3].seconds, own(3))) or 'no time'}")
    if 4 in of:
        kinds = [b.get("gesture") for _, b in of[4].on("controls/touch") if b.get("source") == "head"]
        hm = [1 for _, b in of[4].on("act/request") if (b.get("action") or {}).get("what") == "hm"]
        row(4, (kinds.count("tap"), kinds.count("stroke"), len(hm)) == (3, 2, 3) and not of[4].stops(),
            f"{kinds.count('tap')} taps of 3, {kinds.count('stroke')} strokes of 2, {len(hm)} 'hm' of 3")
    stopped(5, 3, 2000)
    stopped(6, 2, 1000)
    answers(7, 2)
    came_back(8)
    answers(9, 1)
    answers(10, 1)
    if 11 in of:
        turned = len(of[11].events("facing"))
        row(11, turned == 3 and not own(11), f"{turned} of 3 seen, {len(own(11))} lines of its own of 0")
    if 12 in of:
        seen, looks = of[12].events("facing"), [of[12].begins + after * 1000 for after in NOWS[12]]
        hit = sum(any(0 <= at - look < 4000 for at in seen) for look in looks)
        false = sum(not any(0 <= at - look < 4000 for look in looks) for at in seen)
        row(12, hit == len(looks) == 3 and not false, f"{hit} looks of {len(looks)} seen, {false} seen that were none")
    answers(13, 6)
    answers(14, 10)
    came_back(15)
    came_back(16)
    if 17 in of:
        told, answered = len(own(17)), len(of[17].lines(True))
        row(17, (told, answered) == (1, 1), f"told {told} times of 1, {answered} answers of 1")
    answers(18, 5, 6)
    answers(19, 5)
    answers(20, 4)
    if 21 in of:
        # Silent is right only if it heard them on the phone and took it for theirs, for good: a first guess is none, and a
        # stop or a "wait" was said to the lamp.
        heard = len({b["line"] for _, b in of[21].on("call/verdict") if b.get("line") and b.get("settled")
                     and (b.get("called") or {}).get("open") is False and b.get("kind") not in ("stop", "pause")})
        said = len(own(21)) + len(of[21].lines(True))
        row(21, heard >= 3 and said == 0, f"{said} lines of 0, {heard} of theirs heard and left alone, three at least")
    if 22 in of:
        shut = [at for at, b in of[22].on("gate/senses") if b.get("why") == "slide"]
        early = [at for at in of[22].lines(True) + own(22) if shut and shut[0] <= at <= shut[-1]]
        fits = shut and not early and not own(22) and of[22].lines(True)
        row(22, None if fits else False, f"{'shut' if shut else 'never shut'}, {len(early)} lines while shut, {len(own(22))} hellos of 0, "
            f"{len(of[22].lines(True))} answers of 1")
    if 23 in of:
        asleep = [at for at, b in of[23].on("gate/muted") if b.get("reason") == "sleep"]
        ears = [at for at, b in of[23].on("gate/senses") if b.get("why") == "touched"]
        acts = [at for at, b in of[23].on("act/request") if (b.get("action") or {}).get("kind") == "act" and asleep and at > asleep[0]]
        woke = [at for at, b in of[23].on("gate/muted") if asleep and at > asleep[0] and not b.get("muted")]
        row(23, None if asleep and woke else False, f"{'slept' if asleep else 'never slept'}, a touch "
            f"{'opened its ears' if ears else 'woke it' if woke else 'did nothing'}, {len(acts)} acts after that, "
            f"{len(of[23].lines(True))} answers")
    if 24 in of:
        breaths = [at for at, b in of[24].on("act/request") if (b.get("action") or {}).get("what") == "falling_asleep"]
        slept, was = 0, False
        for _, b in of[24].on("gate/muted"):
            now = b.get("reason") == "sleep"
            slept, was = slept + (now and not was), now
        muted = [(at, b.get("reason") == "sleep") for at, b in of[24].on("gate/muted")]
        woke = [at for (_, slept_on), (at, sleeps) in zip(muted, muted[1:]) if slept_on and not sleeps]
        pressed = [at for at, b in of[24].on("controls/touch") if b.get("source") == "primary"]
        # The button is what woke it: a press right before the moment the sleep ended, once.
        by_button = len(woke) == 1 and any(0 <= woke[0] - at < 1000 for at in pressed)
        fits = len(breaths) == 4 and slept == 1 and by_button
        row(24, None if fits else False, f"{len(breaths)} breaths of 4, slept {slept} times of 1, "
            f"{'the button woke it' if by_button else 'no button that woke it'}, {'asleep' if was else 'awake'} at the end")
    answers(25, 2)
    answers(26, 6)
    moved(28, 6)
    if 29 in of:
        stops, cut = of[29].stops(), of[29].moves("stopped")
        took = [min((at - stop for at in cut if at >= stop), default=None) for stop in stops]
        row(29, len(stops) == 3 and all(at is not None and at < 2000 for at in took), f"{len(stops)} stops of 3, still after {ms(took)}")
    moved(30, 4)
    if 31 in of:
        # What it met is the body's to say (`hand_on`): a move that ended by it says only that it was interrupted.
        met, ends = of[31].events("hand_on"), of[31].moves("stopped")
        gave_way = sum(any(-500 <= end - at < 2000 for end in ends) for at in met)
        folds = [b.get("stand") for _, b in of[31].on("body/posture")].count("folded")
        row(31, len(met) >= 6 and gave_way == len(met) and not folds,
            f"met something {len(met)} times of 6, gave way {gave_way} times, {'it sat down' if folds else 'it never sat down'}")
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("steps", help="the file that keeps when each step began")
    parser.add_argument("--count", metavar="REC.jsonl")
    parser.add_argument("--from", dest="first", type=int, metavar="N", help="begin at this step, whatever the file says")
    parser.add_argument("--to", dest="last", type=int, metavar="N", help="end after this step: 26 is the last without the arm")
    parser.add_argument("--port", type=int, default=0)
    parser.add_argument("--no-browser", action="store_true")
    args = parser.parse_args()
    if not args.count:
        return show(args.steps, args.first, args.last, args.port, not args.no_browser)
    with open(args.steps) as kept:
        log = json.load(kept)["log"]
    told(read(args.count), log)


def told(rows, log, only=lambda n: True):
    names, watch = {step["n"]: step["row"] for step in steps()}, eyes()
    for n, how, what in count(rows, log):
        if only(n):
            print(f"ROW | step {n} | {names[n]} | {how} | {what}" + (f" | BY EYE: {watch[n]}" if n in watch else ""))
    for n in sorted({one["step"] for one in log if one["what"] == "skip"} - set(windows(log))):
        print(f"ROW | step {n} | {names[n]} | SKIPPED |")


if __name__ == "__main__":
    main()
