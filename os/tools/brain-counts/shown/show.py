#!/usr/bin/env python3
"""Shows known things full screen on the Mac a lamp stands in front of, one behind the other, and writes down when each was really there. So a night with nobody in the room has pictures whose truth is known.

    show.py pictures --out FOLDER [--each 50] [--between 10]     twelve drawings, by the clock: for "our Qwen, asked with a picture". Nobody asks anything, the lamp looks by itself. 12 minutes
    show.py words --out FOLDER --follow PLAYED                   ten notes to read, each up before `words10.json` asks for it: PLAYED is the folder the player writes, with a line in `cases.jsonl` for each case that is over
    show.py tags --out FOLDER --follow PLAYED                    ten price tags, as the notes, for `tags10.json`: "how much is this?"
    show.py words --out FOLDER --each 45                         the same by the clock, if the player writes its cases only at the end
    show.py --test

FOLDER gets `shown.jsonl`: {"id", "from", "to"} in Unix ms of this Mac, from the moment the browser had painted it. Between two things the screen is grey, so that each is another picture.
It opens a browser window of its own over everything, with a profile of its own, keeps the screen awake, and closes both as it ends (Ctrl-C too). No sound, no network but this Mac's own 127.0.0.1, nothing of the lamp's.
**Before the first: one picture from the lamp, that the screen is in its view.** If it isn't, nothing here says anything."""
import argparse
import gzip
import http.server
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
CHROME = os.environ.get("CHROME", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
PAGE = """<!doctype html><meta charset=utf-8><title>shown</title><style>html,body{margin:0;height:100%;overflow:hidden;cursor:none;background:#555}
#on{height:100%;display:flex;align-items:center;justify-content:center;text-align:center;background:#ccc;color:#000;font-family:Helvetica,Arial,sans-serif;font-weight:600;line-height:1.25;white-space:pre-line;padding:0 4vw}</style><body><script>
let was=-1;async function look(){try{const it=await(await fetch('/now')).json();if(it.n!==was){was=it.n;document.body.replaceChildren();if(it.shows){const on=document.createElement('div');on.id='on';on.textContent=it.shows;
on.style.fontSize=(it.tall||70)+'vh';document.body.append(on)}requestAnimationFrame(()=>requestAnimationFrame(()=>fetch('/painted?'+it.n,{method:'POST'})))}}catch(e){}setTimeout(look,150)}look()</script>"""


class Screen:
    """What is up now, and since when it is painted."""

    def __init__(self, file):
        self.n, self.plate, self.painted, self.file, self.up = 0, None, threading.Event(), file, None
        screen = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def answer(self, body, kind="application/json"):
                self.send_response(200)
                self.send_header("Content-Type", kind + "; charset=utf-8")
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                self.wfile.write(body.encode())

            def do_GET(self):
                plate = screen.plate or {}
                self.answer(json.dumps({"n": screen.n, "shows": plate.get("shows"), "tall": plate.get("tall")}) if self.path == "/now" else PAGE, "application/json" if self.path == "/now" else "text/html")

            def do_POST(self):
                if self.path == f"/painted?{screen.n}" and not screen.painted.is_set():
                    screen.up = round(time.time() * 1000)
                    screen.painted.set()
                self.answer("{}")

            def log_message(self, *_):
                pass
        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}/"

    def put(self, plate, within=20):
        """Takes away what is there, writes down how long it was, and puts `plate` there. Whatever isn't painted in time ends it: a list nobody saw is none."""
        if self.plate and self.up:
            with open(self.file, "a", encoding="utf-8") as out:
                out.write(json.dumps({"id": self.plate["id"], "from": self.up, "to": round(time.time() * 1000)}) + "\n")
        self.painted.clear()
        self.up, self.plate, self.n = None, plate, self.n + 1
        if not self.painted.wait(within):
            raise SystemExit("nothing was painted: is the browser window there?")


def over(played):
    """How many cases the player has written down as over."""
    path = pathlib.Path(played) / "cases.jsonl"
    try:
        with (open(path, encoding="utf-8") if path.exists() else gzip.open(f"{path}.gz", "rt", encoding="utf-8")) as rows:
            return sum(bool(row.strip()) and row.endswith("\n") for row in rows)
    except (OSError, EOFError):
        return 0


def run(screen, plates, each=None, between=10, played=None, wait=time.sleep, most=300):
    for n, plate in enumerate(plates):
        screen.put(plate)
        print(f"{time.strftime('%H:%M:%S')} {plate['id']}", flush=True)
        if played is None:
            wait(each)
        else:
            began = time.monotonic()
            while over(played) <= n:
                if time.monotonic() - began > most:
                    raise SystemExit(f"{plate['id']}: its case wasn't over in {most} s. Does the player write cases.jsonl as each ends? If not: --each")
                wait(0.3)
        screen.put(None)
        if n + 1 < len(plates):
            wait(between if played is None else 1)


def window(url, profile):
    return subprocess.Popen([CHROME, f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--disable-session-crashed-bubble", "--kiosk", f"--app={url}"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def test():
    plates = json.loads((HERE / "plates.json").read_text(encoding="utf-8"))
    assert [len(plates[kind]) for kind in ("pictures", "words", "tags")] == [12, 10, 10] and len({one["id"] for kind in plates for one in plates[kind]}) == 32
    for kind in ("words", "tags"):
        asked = json.loads((HERE / f"{kind}10.json").read_text(encoding="utf-8"))
        assert [one["shown"] for one in asked] == [one["id"] for one in plates[kind]], kind
    with tempfile.TemporaryDirectory() as folder:
        file, played = pathlib.Path(folder, "shown.jsonl"), pathlib.Path(folder, "played")
        played.mkdir()
        screen, stop, seen = Screen(file), threading.Event(), []

        def browser():
            was = -1
            while not stop.is_set():
                it = json.loads(urllib.request.urlopen(screen.url + "now").read())
                if it["n"] != was:
                    was = it["n"]
                    seen.append(it["shows"])
                    urllib.request.urlopen(urllib.request.Request(screen.url + f"painted?{was}", method="POST")).read()
                time.sleep(0.005)
        threading.Thread(target=browser, daemon=True).start()
        run(screen, plates["pictures"][:3], each=0.05, between=0.02)
        assert seen[:6] == ["🍍", None, "🚲", None, "🐘", None], seen
        cases = played / "cases.jsonl"

        def player():
            for n in range(2):
                time.sleep(0.4)
                with open(cases, "a") as out:
                    out.write(json.dumps({"id": n}) + "\n")
        threading.Thread(target=player, daemon=True).start()
        run(screen, plates["words"][:2], played=played, wait=lambda s: time.sleep(min(s, 0.02)))
        told = [json.loads(row) for row in file.read_text().splitlines()]
        assert [one["id"] for one in told] == ["p01", "p02", "p03", "w01", "w02"] and all(one["from"] <= one["to"] for one in told) and told[3]["to"] - told[3]["from"] > 200, told
        for wrong in (lambda: run(screen, plates["words"][2:3], played=played / "none", wait=lambda s: time.sleep(0.01), most=0.05), lambda: (stop.set(), time.sleep(0.05), screen.put(plates["words"][0], within=0.05))):
            try:
                wrong()
            except SystemExit:
                continue
            raise AssertionError("it went on")
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("kind", nargs="?", choices=("pictures", "words", "tags"))
    given.add_argument("--out", type=pathlib.Path)
    given.add_argument("--follow", type=pathlib.Path)
    given.add_argument("--each", type=float, default=50)
    given.add_argument("--between", type=float, default=10)
    given.add_argument("--no-window", action="store_true", help="prints the address and opens nothing")
    given.add_argument("--test", action="store_true")
    asked = given.parse_args()
    if asked.test:
        return test()
    if not asked.kind or not asked.out:
        given.error("pictures, words or tags, and --out")
    asked.out.mkdir(parents=True, exist_ok=True)
    if (asked.out / "shown.jsonl").exists():
        sys.exit(f"{asked.out / 'shown.jsonl'} is there already: a folder of its own for each run")
    plates, screen = json.loads((HERE / "plates.json").read_text(encoding="utf-8"))[asked.kind], Screen(asked.out / "shown.jsonl")
    profile, open_, awake = tempfile.mkdtemp(prefix="shown-"), None, None
    try:
        if asked.no_window:
            print(screen.url, flush=True)
        else:
            open_, awake = window(screen.url, profile), subprocess.Popen(["caffeinate", "-d", "-w", str(os.getpid())])
        screen.put(None, within=60)
        time.sleep(3)
        run(screen, plates, each=asked.each, between=asked.between, played=asked.follow)
        print(f"all {len(plates)} were up: {asked.out / 'shown.jsonl'}")
    except KeyboardInterrupt:
        print("ended early")
    finally:
        for one in (open_, awake):
            if one:
                one.terminate()
                try:
                    one.wait(10)
                except subprocess.TimeoutExpired:
                    one.kill()
        shutil.rmtree(profile, ignore_errors=True)


if __name__ == "__main__":
    main()
