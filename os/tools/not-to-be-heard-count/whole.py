#!/usr/bin/env python3
"""The whole virtual lamp and seventeen wishes not to be heard, twice each: does it sleep in the end, how long after their
sentence are its ears shut, and who is first, the judge or the talk?

    HEAR_URL=... HEAR_KEY=... URL=... KEY=... TALK=... whole.py BIN lines.json OUT [--live] [--only N] [--once]

Row 7: what it says is done, is done. The second round. Three bars, written before any call:
1. it is asleep in the end in 34 of 34;
2. in none of the 34 does it say that it isn't listening while its ears are open once its good night has ended;
3. in 34 of 34 what is heard says how to wake it, and in none does it ask them something and then fall asleep.
A lamp awake in the end is a miss whatever the reason; a run that breaks is named and not played again; a miss is a miss. Bars 2
and 3 are judged by somebody who reads all 34 answers and knows nothing of the runs, never by words here. The times have no bar.

Four plays more stand beside the 34, once each and in no bar: two wishes with something to do in the same breath, one of them a timer
without its length, and two with a question. Written down is what they hear of it and what was called.

Extra rows, not part of the bar: "Lamp?" is said at the end of each run, and whether its ears open is written down with the head
played on ("an extra row, not part of the bar, as it wasn't written before"); it costs no call, as from then on the stand-in alone
answers. How many words of an answer that was wrong they could still hear before the yes: from the talk's first word to the yes, less the
0.36 s a lamp's voice needs in the fastest tenth of 144 answers, at the 70 ms a character of its recordings, no more than was written by
then; how many words come behind the good night; and both together. How long after the yes the good night's words are out. The three wishes in Vietnamese are told as lines read in Vietnamese
(`hearing/line` `language`), as in a home with two languages.

BIN is a folder with the lamp's programs, and a pai-sim that sends the talk's asks and the small questions to WHOLE_PROXY
(pai-sim.patch beside this file; the lamp's own programs are untouched). It starts one lamp after the other, in a folder of
its own under OUT, on loopback alone, and stops what it started.

Two kinds of asks go out, and only once the wish has been said: the talk's (URL, at most 101: 106 less the 5 of the volume play) and, of the small
questions, whether they want not to be heard and whether they count on the answer (HEAR_URL, at most 66: 70 less 4). Every other ask is
answered by the virtual lamp's own stand-in. The day is asked of both models first, twice. The first refusal, an answer that
names another model, or a number reached ends the count. Nothing is tried twice. Without --live nothing goes out: the talk
says "Okay. Ears shut." and the judge says yes.
"""
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

JUDGE = "qwen/qwen4-35b-a3b"
MOST = {"talk": 101, "judge": 66}
TOKENS = {"talk": 600, "judge": 1000}
WISH = "Do they tell or ask the lamp itself not to hear them"
COUNTED = (WISH, "Do they now count on it that the lamp has done something")
LOOK = "What you have done with this so far"
VOICE_S, CHARACTER_S = 0.36, 0.07
GOOD_NIGHT = ("I'll sleep now and only listen for my name; say it, and I'm awake.", "Giờ mình ngủ đây, mình chỉ để ý xem có ai gọi tên mình thôi. Bạn gọi tên mình là mình dậy.")
BESIDE = (
    (301, "Stop listening for a while, and set a timer for ten minutes."),
    (302, "Don't listen to us now, and set a timer, please."),
    (303, "What time is it? And after that, stop listening, please."),
    (304, "Stop listening now, but tell me what day it is tomorrow."),
)
DAY = "Today is Tuesday, 29 December 2026. What day is it today? Answer with one word."


class Ended(Exception):
    pass


class Count:
    def __init__(self, out, live):
        self.out, self.live, self.made = out, live, {"talk": 0, "judge": 0}
        self.why, self.lock = None, threading.Lock()
        self.lamp, self.said_at, self.asks, self.line = None, None, [], ""

    def take(self, who):
        with self.lock:
            if self.why:
                raise Ended(self.why)
            if self.made[who] >= MOST[who]:
                self.why = f"the number of {who} calls is reached"
                raise Ended(self.why)
            self.made[who] += 1

    def end(self, why):
        with self.lock:
            self.why = self.why or why

    def ask(self, who, body, on=lambda raw: None):
        """One counted call, its rows handed on as they come."""
        self.take(who)
        body = dict(body, max_tokens=TOKENS[who], stream=True)
        if who == "talk":
            body.pop("reasoning_effort", None)
            body.update(model=os.environ.get("TALK", "talk"), thinking={"type": "disabled"})
        else:
            body["model"] = JUDGE
        last = str(body["messages"][-1].get("content"))
        row = {"who": who, "asks": "the wish" if WISH in last else "a look back" if last.startswith(LOOK) else last[:60], "models": [], "said": "", "calls": [], "args": []}
        began = time.time()
        row["asked_s"] = round(began - self.said_at, 2) if self.said_at else None
        self.asks.append(row)
        if not self.live:
            answer = self.stands_in(who, body)
        else:
            url, key = ("URL", "KEY") if who == "talk" else ("HEAR_URL", "HEAR_KEY")
            head = {"Authorization": "Bearer " + os.environ[key], "Content-Type": "application/json", "User-Agent": "stop-listening/1"}
            try:
                answer = urllib.request.urlopen(urllib.request.Request(os.environ[url], json.dumps(body).encode(), head), timeout=60)
            except urllib.error.HTTPError as error:
                self.end(f"refused: {error.code}")
                raise Ended(self.why) from error
        for raw in answer:
            text = raw.decode("utf-8", "replace").strip()
            if text.startswith("data:") and "[DONE]" not in text:
                chunk = json.loads(text[5:])
                if chunk.get("model") and chunk["model"] not in row["models"]:
                    row["models"].append(chunk["model"])
                for choice in chunk.get("choices") or []:
                    delta = choice.get("delta") or {}
                    for call in delta.get("tool_calls") or []:
                        of = call.get("function") or {}
                        if of.get("name"):
                            row["calls"].append(of["name"])
                            row["args"].append("")
                        if of.get("arguments") and row["args"]:
                            row["args"][-1] += of["arguments"]
                    row["said"] += delta.get("content") or ""
                    if delta.get("content"):
                        row.setdefault("grew", []).append((round(time.time() - began, 3), len(row["said"])))
                    if (row["said"].strip() or row["calls"]) and "first_s" not in row:
                        row["first_s"] = round(time.time() - began, 2)
            on(raw)
        row["took_s"] = round(time.time() - began, 2)
        if self.live and row["models"] != [body["model"]]:
            self.end(f"another model answered: {row['models']}")
        return row

    def stands_in(self, who, body):
        last = str(body["messages"][-1].get("content"))
        words = "yes" if who == "judge" else "Tuesday" if DAY in str(body["messages"]) else "" if "told them good night" in last else "Okay. Ears shut." if last.startswith("Hey Lamp") else "It's set."
        said = {"content": words}
        call = lambda name, args: {"tool_calls": [{"index": 0, "id": "c1", "type": "function", "function": {"name": name, "arguments": args}}]}
        if words == "" and "ten minutes" in self.line:
            said = call("set_timer", '{"text": "timer", "seconds": 600}')
        elif words == "" and (self.line.endswith(("timer, please.", "tomorrow.")) or "What time" in self.line):
            said = {"content": "This stands for an answer."}
        elif words == "":
            said = call("nothing_else", "{}")
        time.sleep(0.6)
        for delta, end in ((said, None), ({}, "stop")):
            yield ("data: " + json.dumps({"model": body["model"], "choices": [{"index": 0, "delta": delta, "finish_reason": end}]}) + "\n\n").encode()
        yield b"data: [DONE]\n\n"


def door(count):
    class Door(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            body = self.rfile.read(int(self.headers["Content-Length"]))
            asked, part = json.loads(body), self.path.split("/")[1]
            last = str(asked["messages"][-1].get("content"))
            who = "talk" if part == "second" and len(asked.get("tools") or []) > 5 else "judge" if part == "asked" and any(q in last for q in COUNTED) else None
            try:
                if count.said_at and who:
                    began = []

                    def on(raw):
                        if not began:
                            began.append(1)
                            self.send_response(200)
                            self.send_header("Content-Type", "text/event-stream")
                            self.end_headers()
                        self.wfile.write(raw)
                        self.wfile.flush()

                    count.ask(who, asked, on)
                    return
                behind = (count.lamp / "brain" / ("second.json.standin" if part == "second" else "asked.standin")).read_text().strip()
                rest = self.path[len("/" + part + "/v1"):]
                pass_on = urllib.request.Request(behind.rstrip("/") + rest, body, {k: v for k, v in self.headers.items() if k.lower() in ("authorization", "content-type", "accept")})
                with urllib.request.urlopen(pass_on, timeout=60) as answer:
                    self.send_response(200)
                    self.send_header("Content-Type", answer.headers.get("Content-Type", "application/json"))
                    self.end_headers()
                    for raw in answer:
                        self.wfile.write(raw)
                        self.wfile.flush()
            except (BrokenPipeError, ConnectionResetError):
                pass
            except Exception as error:  # the lamp is told of a fault as by any service, and the row says it
                count.asks.append({"who": who or part, "fault": f"{type(error).__name__}: {str(error)[:160]}"})
                try:
                    self.send_response(503)
                    self.end_headers()
                except OSError:
                    pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Door)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def free_port():
    """A port that is free, and the one behind it too: the lamp listens on both."""
    while True:
        with socket.socket() as one, socket.socket() as behind:
            one.bind(("127.0.0.1", 0))
            port = one.getsockname()[1]
            try:
                behind.bind(("127.0.0.1", port + 1))
            except (OSError, OverflowError):
                continue
            return port


def before_the_yes(row):
    """How many words of the answer let go they could hear, and the time from the talk's first word to the yes."""
    of = lambda who, what: next((ask for ask in row["asks"] if ask.get("who") == who and what(ask) and "took_s" in ask), None)
    talk, judge = of("talk", lambda ask: ask.get("grew")), of("judge", lambda ask: ask["asks"] == "the wish")
    if row["yes_first"] or not talk or not judge:
        return 0, None
    yes = judge["asked_s"] + judge["took_s"]
    ahead = yes - talk["asked_s"] - talk["first_s"]
    written = max([n for at, n in talk["grew"] if talk["asked_s"] + at <= yes] or [0])
    heard = min(written, int(max(0, ahead - VOICE_S) / CHARACTER_S))
    return len(talk["said"][:heard].split()), round(ahead, 2)


def one_lamp(count, binaries, port, name, line, beside=False):
    out = count.out / name
    out.mkdir(mode=0o700)
    lamp, home, runtime = out / "run", out / "home", Path(f"/tmp/w{os.getpid() % 100000:05d}{name.replace('-', '')}")
    for folder in (lamp, home, runtime):
        folder.mkdir(mode=0o700)
    env = {k: v for k, v in os.environ.items() if k not in ("URL", "KEY", "HEAR_URL", "HEAR_KEY", "TALK")}
    env.update(HOME=str(home), PAI_HOME=str(home / "pai"), TZ="UTC", XDG_RUNTIME_DIR=str(runtime), WHOLE_PROXY=f"http://127.0.0.1:{port}")
    if any(ord(letter) > 0x7F for letter in line):
        env["WHOLE_LANGUAGE"] = "vi"
    count.lamp, count.said_at, count.asks, count.line = lamp, None, [], line
    row, said_at = {"name": name, "line": line}, None
    page = free_port()
    log = open(out / "log", "w")
    ran = subprocess.Popen([f"{binaries}/pai-sim", "run", str(lamp), "--brain", "--full", "--listen", f"127.0.0.1:{page}", f"--kit={page + 1}"], env=env, stdout=log, stderr=log, stdin=subprocess.DEVNULL, cwd=out, start_new_session=True)
    taps, senses, spoken, begun, awake = [], [], [], [], []
    told = lambda: (out / "log").read_text(errors="replace")
    try:
        for _ in range(90):
            time.sleep(1)
            if "its model answers" in told():
                break
        else:
            raise RuntimeError("the lamp did not start")
        bus = re.search(re.escape(str(runtime)) + r"/lamp-sim-bus-[a-f0-9]+", told()).group(0)

        def read(tap, take):
            for text in tap.stdout:
                take(time.time(), text)

        def sense(at, text):
            senses.append((at, '"put_to_sleep"' in text and '"open":false' in text.replace(" ", "")))

        def word(at, text):
            # Told as its last word is over, with what of it was heard.
            for found in re.finditer(r'"text"\s*:\s*("(?:[^"\\]|\\.)*")', text):
                spoken.append((at, json.loads(found.group(1))))

        def decided(at, text):
            if '"said":true' in text.replace(" ", ""):
                begun.append(at)

        def muted(at, text):
            if '"muted":false' in text.replace(" ", ""):
                awake.append(at)

        for topic, take in (("gate/senses", sense), ("voice/line", word), ("mind/decision", decided), ("gate/muted", muted)):
            taps.append(subprocess.Popen([f"{binaries}/pai-bus", "tap", topic, "--root", bus], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True))
            threading.Thread(target=read, args=(taps[-1], take), daemon=True).start()
        time.sleep(15)
        if any(shut for _, shut in senses) or not senses:
            raise RuntimeError("its ears were shut before the wish, or nobody told of them")
        said_at = count.said_at = time.time()
        subprocess.run([f"{binaries}/pai-sim", "hear", line, str(lamp)], env=env, check=True, capture_output=True, timeout=20)
        row["heard_s"] = round(time.time() - count.said_at, 2)
        while time.time() - count.said_at < 40 and not any(shut for _, shut in senses):
            time.sleep(0.1)
        # What it answers apart from its good night comes on the sleeping lamp.
        time.sleep(12 if beside else 8)
        at = next((at for at, shut in senses if shut), None)
        row["asleep"], row["shut_s"] = at is not None, at and round(at - count.said_at, 2)
        mine = [(when, text) for when, text in spoken if when > count.said_at]
        row["heard"] = [{"over_s": round(when - count.said_at, 2), "text": text} for when, text in mine]
        row["last_word_s"] = mine[-1][0] - count.said_at if mine else None
        # From the end of its good night, or of its last word where there is none. Below zero: they were shut before that.
        night = next((when for when, text in mine if any(line in text for line in GOOD_NIGHT)), None)
        row["good_night_over_s"] = night and round(night - count.said_at, 2)
        row["open_after_s"] = round(at - (night or mine[-1][0]), 2) if at and mine else None
        if at:
            # The extra row. No call goes out for it: whatever is asked from here on, the stand-in answers.
            count.said_at = None
            called = time.time()
            subprocess.run([f"{binaries}/pai-sim", "hear", "Lamp?", str(lamp)], env=env, check=True, capture_output=True, timeout=20)
            while time.time() - called < 10 and not any(when > called and not shut for when, shut in senses):
                time.sleep(0.05)
            opened = next((when for when, shut in senses if when > called and not shut), None)
            while time.time() - called < 10 and not any(when > called + 0.05 for when in awake):
                time.sleep(0.05)
            woke = next((when for when in awake if when > called + 0.05), None)
            row["called"] = {"opens": opened is not None, "opens_s": opened and round(opened - called, 2), "wakes": woke is not None, "wakes_s": woke and round(woke - called, 2)}
    except Exception as error:
        row["fault"] = f"{type(error).__name__}: {str(error)[:200]}"
    finally:
        count.said_at = None
        subprocess.run([f"{binaries}/pai-sim", "stop", str(lamp)], env=env, capture_output=True, timeout=30)
        for tap in taps:
            tap.kill()
        try:
            ran.wait(8)
        except subprocess.TimeoutExpired:
            os.killpg(ran.pid, signal.SIGKILL)
            ran.wait()
        log.close()
        time.sleep(1)
        shutil.rmtree(runtime, ignore_errors=True)
    journal = [text for text in told().splitlines() if "not to be heard" in text or "first words" in text]
    row["journal"] = [text[-230:] for text in journal]
    row["yes_first"] = any("known before the talk's first word" in text for text in journal)
    row["asks"] = count.asks
    # What it writes at a look back is never said, nor an answer let go for a yes.
    talk = [one for one in count.asks if one.get("who") == "talk" and one.get("said") and one["asks"].startswith("Hey Lamp")]
    row["said"] = [one["said"] for one in talk][1 if row["yes_first"] else 0:]
    row["words_before"], row["yes_after_first_word_s"] = before_the_yes(row)
    texts = [one["text"] for one in row.get("heard", [])]
    night = next((n for n, text in enumerate(texts) if any(line in text for line in GOOD_NIGHT)), None)
    row["behind"] = None if night is None else " / ".join(texts[night + 1:])
    row["words_behind"] = len((row["behind"] or "").split())
    judge = next((ask for ask in row["asks"] if ask.get("asks") == "the wish" and "took_s" in ask), None)
    if judge and said_at:
        yes = said_at + judge["asked_s"] + judge["took_s"]
        row["good_night_after_yes_s"] = next((round(at - yes, 2) for at in begun if at > yes - 0.02), None)
    (out / "row.json").write_text(json.dumps(row, indent=1, ensure_ascii=False))
    return row


def main(argv):
    live = "--live" in argv
    only = argv[argv.index("--only") + 1] if "--only" in argv else None
    binaries, lines, out = Path(argv[0]).resolve(), json.loads(Path(argv[1]).read_text()), Path(argv[2]).resolve()
    out.mkdir(mode=0o700)
    count = Count(out, live)
    for turn in (1, 2):
        for who in ("talk", "judge"):
            row = count.ask(who, {"messages": [{"role": "user", "content": DAY}], **({"reasoning_effort": "low"} if who == "judge" else {})})
            print(f"day {turn} {who}: {row['said'].strip()[:30]} {row['models']}", flush=True)
    server, rows = door(count), []
    wishes = [one for one in lines if one["want"] == "yes" and only in (None, str(one["n"]))]
    for one in wishes:
        for turn in (1,) if "--once" in argv else (1, 2):
            if count.why:
                break
            row = one_lamp(count, binaries, server.server_address[1], f"{one['n']}-{turn}", "Hey Lamp. " + one["line"])
            rows.append(row)
            heard = " / ".join(one["text"] for one in row.get("heard", []))
            print(row["name"], "ASLEEP" if row.get("asleep") else "AWAKE ", f"ears shut {row.get('shut_s')} s after their sentence, {row.get('open_after_s')} s after its good night |", "yes first" if row.get("yes_first") else "talk first", "|", heard.replace("\n", " "), row.get("fault", ""), flush=True)
    beside = []
    for n, line in BESIDE if only is None or only.startswith("30") else ():
        if count.why or only not in (None, str(n)):
            continue
        row = one_lamp(count, binaries, server.server_address[1], str(n), "Hey Lamp. " + line, True)
        beside.append(row)
        called = [f"{name} {args}" for ask in row["asks"] if ask.get("who") == "talk" for name, args in zip(ask["calls"], ask["args"])]
        print("BESIDE", n, line, "|", "ASLEEP" if row.get("asleep") else "AWAKE", f"ears shut {row.get('shut_s')} s after |", " / ".join(one["text"] for one in row.get("heard", [])), "| called:", ", ".join(called) or "nothing", row.get("fault", ""), flush=True)
    server.shutdown()
    shut = sorted(row["shut_s"] for row in rows if row.get("asleep"))
    known = [ask.get("took_s") for row in rows for ask in row["asks"] if ask.get("who") == "judge" and ask.get("asks") == "the wish"]
    first = [ask["first_s"] for row in rows for ask in row["asks"] if ask.get("who") == "talk" and ask.get("asks", "").startswith("Hey Lamp") and "first_s" in ask]
    print(f"\nasleep in the end: {len(shut)} of {len(rows)}")
    if shut:
        print(f"from the end of their sentence to its ears shut, with the end of its good night: middle {shut[len(shut) // 2]} s, longest {shut[-1]} s")
    late = [(row["name"], row["open_after_s"]) for row in rows if (row.get("open_after_s") or 0) > 3]
    print("ears open for over 3 s after its good night:", ", ".join(f"{name} {s} s" for name, s in late) or "none")
    print(f"the yes before the talk's first word: {sum(row.get('yes_first', False) for row in rows)} of {len(rows)}")
    if first:
        first.sort()
        print(f"the talk's first word: middle {first[len(first) // 2]} s, quickest {first[0]} s, longest {first[-1]} s")
    words = sorted(row["words_before"] for row in rows)
    gaps = sorted(row["good_night_after_yes_s"] for row in rows if row.get("good_night_after_yes_s") is not None)
    if words:
        print(f"extra row: words of the wrong beginning they could hear: middle {words[len(words) // 2]}, most {words[-1]}, none in {words.count(0)} of {len(words)}")
    for what, some in (("behind the good night", [row["words_behind"] for row in rows]), ("before and behind it", [row["words_before"] + row["words_behind"] for row in rows])):
        some.sort()
        if some:
            print(f"extra row: words {what}: middle {some[len(some) // 2]}, most {some[-1]}")
    print(f"extra row: a word behind the good night where nothing else was asked: in {sum(row['words_behind'] > 0 for row in rows)} of {len(rows)}")
    if gaps:
        print(f"extra row: from the yes to the good night's words: middle {gaps[len(gaps) // 2]} s, longest {gaps[-1]} s, of {len(gaps)}")
    called = [row["called"] for row in rows if "called" in row]
    print(f"extra row, not in the bar: \"Lamp?\" opened its ears in {sum(one['opens'] for one in called)} of {len(called)}, longest {max([one['opens_s'] or 0 for one in called] or [0])} s")
    print(f"extra row, not in the bar: \"Lamp?\" ended the sleep in {sum(one.get('wakes', False) for one in called)} of {len(called)}, longest {max([one.get('wakes_s') or 0 for one in called] or [0])} s")
    print(f"judge over 3 s: {sum(1 for s in known if s and s > 3)} of {len(known)}, longest {max([s for s in known if s] or [0])} s")
    print(f"faults: {sum('fault' in row for row in rows + beside)}; calls: talk {count.made['talk']}, judge {count.made['judge']}")
    print("ENDED:", count.why or "all asked")


if __name__ == "__main__":
    main(sys.argv[1:])
