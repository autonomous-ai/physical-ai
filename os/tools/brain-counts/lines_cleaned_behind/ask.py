#!/usr/bin/env python3
"""Asks the lamp's readers for the words of a piece of sound, as `pai-hear` does: taken from `stop_word_read/read.py` (Builder 3), which hear-m2 ran on 29 December. RELAY_ENV names the file with
the relay's address and key; neither is printed. Three refusals in a row end it."""
import http.client, io, json, os, pathlib, sys, threading, time, urllib.parse, wave

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "brain-v3-bench"))
PATHS = {"better": "/api/v1/ai/v1/audio/transcriptions", "quick": "/api/v1/ai/v1/ws/parakeet/audio/transcriptions"}
TERMS = [("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
refused = 0


def whole(base, path, key, pcm):
    """The better reader's words, from one request with all of the sound: `whole.rs`."""
    file = io.BytesIO()
    with wave.open(file, "wb") as wav:
        wav.setnchannels(1), wav.setsampwidth(2), wav.setframerate(16000)
        wav.writeframes(pcm)
    asked = [("model", "nova-3-general"), ("language", "en"), ("smart_format", "true"), *TERMS]
    to = http.client.HTTPSConnection(urllib.parse.urlsplit(base).netloc, timeout=10)
    try:
        to.request("POST", path + "?" + urllib.parse.urlencode(asked, quote_via=urllib.parse.quote), file.getvalue(),
                   {"Authorization": "Token " + key, "Content-Type": "audio/wav"})
        answer = to.getresponse()
        body = answer.read()
        if answer.status != 200:
            raise OSError(f"HTTP {answer.status}")
        return json.loads(body)["results"]["channels"][0]["alternatives"][0]["transcript"]
    finally:
        to.close()


def live(base, path, key, pcm):
    """The quick reader's words, from a stream that is given all of it at once: `reading.rs`, `read_at_once`."""
    import stt_arm_deepgram as arm
    query = [(a, x) for a, x in arm.QUERY if a != "language"] + [("language", "en"), *TERMS]
    to = arm.Socket(base.replace("https://", "wss://", 1) + path + "?" + urllib.parse.urlencode(query, quote_via=urllib.parse.quote), {"Authorization": "Token " + key})
    got, ended = [], []

    def hears():
        try:
            while (said := to.receive()) is not None:
                said = json.loads(said)
                if said.get("type") == "Results" and said.get("is_final"):
                    got.append(said["channel"]["alternatives"][0].get("transcript") or "")
            ended.append(True)
        except (OSError, ValueError):
            pass

    ear = threading.Thread(target=hears, daemon=True)
    ear.start()
    try:
        for at in range(0, len(pcm), 3200):
            to.send(pcm[at:at + 3200], 2)
        to.send(b'{"type":"CloseStream"}', 1)
        ear.join(8)
        if ear.is_alive() or not ended or not got:
            raise OSError("late" if ear.is_alive() else "broke off" if not ended else "no answer")
        return " ".join(filter(None, got))
    finally:
        to.close()


def read(job):
    global refused
    import stt_arm_deepgram as arm
    row, pcm = job
    if refused >= 3:
        return dict(row, error="ended")
    env, began = os.environ["RELAY_ENV"], time.monotonic()
    try:
        base, key = arm.read_key(env, "LAMP_SENSOR_RELAY_BASE").rstrip("/"), arm.read_key(env, "LAMP_SENSOR_RELAY_KEY")
        words = (whole if row["reader"] == "better" else live)(base, PATHS[row["reader"]], key, pcm)
    except (OSError, http.client.HTTPException, ValueError, KeyError, IndexError) as error:
        refused += 1
        return dict(row, error=str(error) if str(error).startswith(("HTTP ", "late", "broke", "no answer")) else type(error).__name__)
    refused = 0
    return dict(row, words=words, s=round(time.monotonic() - began, 2))
