#!/usr/bin/env python3
"""What live speech to text answers to `Finalize`, and up to where: for `pai-hear`, which waited a whole second at each
pause of the trial of 26 Dec. Never a word: only how many there were.

    stt_answers.py SET_DIR --url WSS_URL --key-file PATH [--key-var NAME] [--auth Token] [--limit N] [--keyterm Lamp]

SET_DIR, the URL and the key are `stt_end.py`'s. A clip is sent in real time up to `speech_end_s`, and then a second of
silence, which goes on as on the lamp. `Finalize` goes 0.2 s after the speech, as `pai-hear` sends it at a pause, and
again at the end. One stream at a time. A row for each message:

    clip  at  since  kind  final  asked_for  from  to  speech_end  sent  words

`at` is the time since the clip began, `since` the ms since the newest `Finalize` (`-` before the first), `asked_for`
its `from_finalize`; the rest are seconds of sound.
"""
import argparse
import json
import sys
import threading
import time
import urllib.parse
import wave
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stt_arm_deepgram as arm  # noqa: E402
import stt_common  # noqa: E402

RATE, PAUSE_S, QUIET_S, LISTEN_S = 16000, 0.2, 1.0, 1.5


def run(name, url, headers, pcm, speech_end, tell=print):
    sock = arm.Socket(url, headers)
    state = {"sent": 0.0, "asked": None}
    start = time.monotonic()

    def row(kind, reply):
        now, asked = time.monotonic(), state["asked"]
        begins = reply.get("start")
        ends = None if begins is None else begins + reply.get("duration", 0.0)
        words = ((reply.get("channel") or {}).get("alternatives") or [{}])[0].get("transcript", "") \
            if isinstance(reply.get("channel"), dict) else ""
        cells = [name, f"{now - start:.2f}", "-" if asked is None else f"{(now - asked) * 1000:.0f}", kind,
                 reply.get("is_final", "-"), reply.get("from_finalize", "-"),
                 "-" if begins is None else f"{begins:.2f}", "-" if ends is None else f"{ends:.2f}",
                 f"{speech_end:.2f}", f"{state['sent']:.2f}", len(words.split())]
        tell("\t".join(map(str, cells)))

    def reader():
        while True:
            try:
                message = sock.receive()
            except (ConnectionError, OSError):
                message = None
            if message is None:
                return
            reply = json.loads(message)
            row(str(reply.get("type")), reply)

    threading.Thread(target=reader, daemon=True).start()
    size = int((speech_end + QUIET_S) * RATE) * 2
    pcm = pcm[:int(speech_end * RATE) * 2].ljust(size, b"\0")
    step = int(RATE * arm.FRAME_S) * 2
    asks = [speech_end + PAUSE_S, speech_end + QUIET_S]
    for i in range(0, size, step):
        time.sleep(max(0.0, start + (i + step) / 2 / RATE - time.monotonic()))
        sock.send(pcm[i:i + step], 0x2)
        state["sent"] = (i + step) / 2 / RATE
        while asks and state["sent"] >= asks[0] - 1e-6:
            asks.pop(0)
            state["asked"] = time.monotonic()
            row("Finalize sent", {})
            sock.send(json.dumps({"type": "Finalize"}).encode(), 0x1)
    time.sleep(LISTEN_S)
    sock.close()


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("set_dir")
    p.add_argument("--url", required=True)
    p.add_argument("--key-file", required=True)
    p.add_argument("--key-var")
    p.add_argument("--auth", default="Token")
    p.add_argument("--limit", type=int)
    p.add_argument("--keyterm", action="append", default=[])
    a = p.parse_args(argv)
    headers = {"Authorization": f"{a.auth} {arm.read_key(a.key_file, a.key_var)}"}
    terms = [("keyterm", term) for term in a.keyterm or ["Lamp", "Hey Lamp"]]
    url = a.url + "?" + urllib.parse.urlencode(arm.QUERY + terms, quote_via=urllib.parse.quote)
    print("clip\tat\tsince_ms\tkind\tfinal\tasked_for\tfrom\tto\tspeech_end\tsent\twords")
    for item in stt_common.manifest(a.set_dir)[: a.limit]:
        with wave.open(str(Path(a.set_dir) / item["file"]), "rb") as w:
            if (w.getframerate(), w.getnchannels(), w.getsampwidth()) != (RATE, 1, 2):
                raise SystemExit(f"{item['file']}: not 16 kHz mono 16-bit")
            pcm = w.readframes(w.getnframes())
        run(item["file"], url, headers, pcm, float(item["speech_end_s"]))


if __name__ == "__main__":
    main()
