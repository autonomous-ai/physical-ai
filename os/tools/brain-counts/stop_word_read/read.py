#!/usr/bin/env python3
"""Does quiet behind the sound in which pai-stop heard a word let the reader write the word? `RELAY_ENV=FILE read.py PIECES`

PIECES: a folder that pieces.py wrote, on the Mac with the recordings: `real` hits, where a "stop" was played, and `own` ones, where nobody spoke and it was the lamp's
voice. Each piece goes to both readers as the lamp asks them (`ear.rs`, `word`): the better one gets it whole, in one request, the quick one live and all at once; in three ways: as it is given to them today (it ends 0.02 s behind the hit), the same with 0.3 s of
quiet behind it, and with 0.2 s more of what was heard. Prints counts alone; what was written stays in PIECES/read.jsonl. A reading that broke off or never came
isn't one without words: its piece is left out of that reader's count, and said.
Two at a time, 8 s each at most; three refusals in a row end it. RELAY_ENV is the file with the relay's address and key; neither is printed.

Bars, written before the first call. "Either" decides, as either's "stop" is one on the lamp. Quiet stays if, of the real ones that either reader has a "stop" or "wait" in, it has at least 5 more than today, and of the own ones
at most 2 more. If what was heard since has 5 more than quiet, waiting for it is the better way, and quiet is no mend."""
import collections, concurrent.futures as cf, http.client, io, json, os, pathlib, random, re, statistics, sys, threading, time, urllib.parse, wave

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "brain-v3-bench"))
WORD = re.compile(r"\b(stop|stopped|wait|hold on)\b", re.I)
PATHS = {"better": "/api/v1/ai/v1/audio/transcriptions", "quick": "/api/v1/ai/v1/ws/parakeet/audio/transcriptions"}
WAYS = ("today", "quiet", "since")
TERMS = [("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
QUIET, SINCE = 32 * 300, 32 * 200
refused = 0


def sound(pcm, cut, way):
    return {"today": pcm[:cut], "quiet": pcm[:cut] + bytes(QUIET), "since": pcm[:cut + SINCE]}[way]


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


def table(rows):
    """The counts: each reader's over the pieces that it read in all three ways, and "either" over those that both did."""
    of = collections.defaultdict(dict)
    for row in rows:
        if "error" not in row:
            of[row["file"], row["kind"]][row["reader"], row["way"]] = bool(WORD.search(row["words"]))
    out = {}
    print(f"| | pieces | reader | {' | '.join(WAYS)} |\n|---|---:|---|---:|---:|---:|")
    for kind in ("real", "own"):
        for reader in (*PATHS, "either"):
            of_it = tuple(PATHS) if reader == "either" else (reader,)
            hads = [had for (_, one), had in of.items() if one == kind and all((by, way) in had for by in of_it for way in WAYS)]
            counts = [sum(any(had[one, way] for one in of_it) for had in hads) for way in WAYS]
            out[kind, reader] = counts
            print(f"| {kind} | {len(hads)} | {reader} | {' | '.join(map(str, counts))} |")
    (today, quiet, since), (own_today, own_quiet, _) = out["real", "either"], out["own", "either"]
    held = quiet >= today + 5 and own_quiet <= own_today + 2 and since < quiet + 5
    print(f"\nWith quiet: {quiet - today:+} real ones, bar +5; {own_quiet - own_today:+} of its own, bar +2; what was heard since has {since - quiet:+} on it. "
          f"It came to: {'HELD' if held else 'MISSED'}")
    return held


def main(folder):
    folder = pathlib.Path(folder)
    plan = json.loads((folder / "plan.json").read_text())
    jobs = [(dict(file=one["file"], kind=one["kind"], reader=reader, way=way), sound((folder / one["file"]).read_bytes(), one["cut"], way))
            for one in plan for reader in PATHS for way in WAYS]
    random.Random(29).shuffle(jobs)
    with cf.ThreadPoolExecutor(2) as pool:
        rows = list(pool.map(read, jobs))
    (folder / "read.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows))
    print(f"{len(rows)} readings, not read: {dict(collections.Counter(row['error'] for row in rows if 'error' in row))}")
    for reader in PATHS:
        took = [row["s"] for row in rows if row["reader"] == reader and "s" in row]
        if took:
            print(f"{reader}: {statistics.median(took)} s in the middle")
    table(rows)


if __name__ == "__main__":
    main(sys.argv[1])
