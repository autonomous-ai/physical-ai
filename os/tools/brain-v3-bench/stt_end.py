#!/usr/bin/env python3
"""How soon speech to text has a line's last words, by the way the line is ended. On the test lamp, 1 line in 5
had an answer to `Finalize` about 1.3 s short of the sound, and waited a second more for `CloseStream` (hear-m2
on #12831, 24 Dec). This ends the same clip in each way and times it.

    stt_end.py SET_DIR --url WSS_URL --key-file PATH [--key-var NAME] [--auth Token] [--gap 0.4] [--limit N]
               [--burst 0] [--ways now,again]

SET_DIR, the URL and the key are `stt_arm_deepgram.py`'s. A clip is sent in real time up to `speech_end_s`, then
its own sound (silence once that is over) for `--gap` seconds: the line's end. With `--burst`, its first seconds
go at once when they are over, as the lamp sends what it kept from before a line opened. One stream at a time:
lamps share the service (it failed during a run of many streams, 24 Dec). The ways:

  now     as the voice does: `Finalize`, and `CloseStream` once its answer is short of the sound
  close   `Finalize` and `CloseStream` together
  again   `Finalize`, and once more for each short answer
  only    `Finalize` alone: does the rest come by itself?
  early   `Finalize` 0.1 s after the speech too, and then as `now`

Printed for each way, counts and times only, never a word: the clips; how many had a first answer short of the
speech; how many were never told to the end of the speech; how many ended with other words than most ways gave;
and the time from the line's end to the final words that reach the end of the speech, median and 9 in 10.
"""
import argparse
import collections
import json
import statistics
import sys
import threading
import time
import urllib.parse
import wave
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stt_arm_deepgram as arm  # noqa: E402
import stt_common  # noqa: E402

WAYS = ("now", "close", "again", "only", "early")
# A final this near the sound's end reaches it: the voice's own `COVERED`.
COVERED_S = 0.05
# How long a clip is listened to after its end.
LISTEN_S = 4.0
RATE = 16000


def run(url, headers, pcm, speech_end, gap, way, burst=0.0):
    """One clip ended one way: {short, whole_s, words}. `whole_s` is None when no final reached the speech's end."""
    sock = arm.Socket(url, headers)
    finals, got = [], threading.Condition()
    state = {"covered": 0.0, "whole_at": None, "ended_at": None, "first": None, "closed": False}

    def tell(kind):
        try:
            sock.send(json.dumps({"type": kind}).encode(), 0x1)
        except OSError:
            pass  # The service closed first: the reader says so.

    def short():
        return state["covered"] + COVERED_S < speech_end

    def reader():
        while True:
            try:
                message = sock.receive()
            except (ConnectionError, OSError):
                message = None
            now = time.monotonic()
            with got:
                if message is None:
                    state["closed"] = True
                    got.notify_all()
                    return
                reply = json.loads(message)
                if reply.get("type") != "Results" or not reply.get("is_final"):
                    continue
                state["covered"] = max(state["covered"], reply.get("start", 0.0) + reply.get("duration", 0.0))
                words = ((reply.get("channel") or {}).get("alternatives") or [{}])[0].get("transcript", "").strip()
                if words:
                    finals.append(words)
                if state["whole_at"] is None and not short():
                    state["whole_at"] = now
                if reply.get("from_finalize") and state["ended_at"] is not None:
                    if state["first"] is None:
                        state["first"] = "short" if short() else "whole"
                    if short() and way in ("now", "early"):
                        tell("CloseStream")
                    elif short() and way == "again":
                        tell("Finalize")
                got.notify_all()

    threading.Thread(target=reader, daemon=True).start()
    size = int((speech_end + gap) * RATE) * 2
    pcm = pcm[:size].ljust(size, b"\0")
    step = int(RATE * arm.FRAME_S) * 2
    early_at = int((speech_end + 0.1) * RATE) * 2 if way == "early" else None
    start = time.monotonic()
    for i in range(0, size, step):
        # A frame is sent once it has been heard, as on the lamp, and the burst's once all of it has.
        time.sleep(max(0.0, start + max(burst, (i + step) / 2 / RATE) - time.monotonic()))
        sock.send(pcm[i:i + step], 0x2)
        if early_at is not None and i + step >= early_at:
            early_at = None
            tell("Finalize")
    with got:
        state["ended_at"] = ended = time.monotonic()
        tell("Finalize")
        if way == "close":
            tell("CloseStream")
        got.wait_for(lambda: state["closed"] or state["whole_at"] is not None, LISTEN_S)
        # Whole, but its last answer may still be on its way.
        got.wait_for(lambda: state["closed"] or state["first"] is not None, 1.0)
        whole = state["whole_at"]
        out = {"short": state["first"] == "short", "words": " ".join(finals),
               "whole_s": None if whole is None else max(0.0, whole - ended)}
    sock.close()
    return out


def plain(words):
    return "".join(c for c in words.lower() if c.isalnum() or c == " ").split()


def table(clips):
    """The lines to print, from [{way: run's result}]."""
    lines = ["way\tclips\tshort\tnever whole\tother words\tmedian ms\t9 in 10 ms"]
    for way in WAYS:
        rows = [c[way] for c in clips if way in c]
        if not rows:
            continue
        times = sorted(r["whole_s"] * 1000 for r in rows if r["whole_s"] is not None)
        other = 0
        for c in clips:
            most = collections.Counter(" ".join(plain(r["words"])) for r in c.values()).most_common(1)[0][0]
            other += way in c and " ".join(plain(c[way]["words"])) != most
        middle = f"{statistics.median(times):.0f}" if times else "-"
        nine = f"{times[min(len(times) - 1, int(len(times) * 0.9))]:.0f}" if times else "-"
        lines.append(f"{way}\t{len(rows)}\t{sum(r['short'] for r in rows)}\t{len(rows) - len(times)}\t{other}"
                     f"\t{middle}\t{nine}")
    return lines


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("set_dir")
    p.add_argument("--url", required=True)
    p.add_argument("--key-file", required=True)
    p.add_argument("--key-var")
    p.add_argument("--auth", default="Token")
    p.add_argument("--gap", type=float, default=0.4)
    p.add_argument("--limit", type=int)
    p.add_argument("--burst", type=float, default=0.0)
    p.add_argument("--ways", default=",".join(WAYS), type=lambda ways: ways.split(","))
    a = p.parse_args(argv)
    if set(a.ways) - set(WAYS):
        p.error(f"--ways: of {', '.join(WAYS)}")
    headers = {"Authorization": f"{a.auth} {arm.read_key(a.key_file, a.key_var)}"}
    url = a.url + "?" + urllib.parse.urlencode(arm.QUERY + [("keyterm", "Lamp")])
    clips = []
    for item in stt_common.manifest(a.set_dir)[: a.limit]:
        with wave.open(str(Path(a.set_dir) / item["file"]), "rb") as w:
            if (w.getframerate(), w.getnchannels(), w.getsampwidth()) != (RATE, 1, 2):
                raise SystemExit(f"{item['file']}: not 16 kHz mono 16-bit")
            pcm = w.readframes(w.getnframes())
        done = {}
        try:
            for way in a.ways:
                done[way] = run(url, headers, pcm, float(item["speech_end_s"]), a.gap, way, a.burst)
                if not done[way]["words"]:
                    raise ConnectionError("no words")
        except (ConnectionError, OSError) as e:
            # A service in trouble gets no more streams.
            print(f"stopped at {item['file']}, {way}: {type(e).__name__}: {str(e)[:120]}", file=sys.stderr)
            break
        clips.append(done)
    print("\n".join(table(clips)))


if __name__ == "__main__":
    main()
