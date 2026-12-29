#!/usr/bin/env python3
""""stop" over the lamp's own voice, on a lamp's recordings: today's stop model beside a sent one. Prints counts and times alone:
no sound, no words, nothing written but --json. Opens no connection and no device.

    python3 -B stops.py --models DIR [--theirs FOLDER/model.json] [--json OUT] RECORDING... -- PLAYED.jsonl...
    python3 -B stops.py --try

DIR holds melspectrogram.onnx, embedding_model.onnx and stop.onnx, as pai-stop has them. RECORDING is a folder with
mic2_over_voice.jsonl and, if it is there, mic2_audio.jsonl (each may be .gz): each is counted by itself. PLAYED has a row for
each thing played: kind, start, end, in seconds or milliseconds since 1970. Needs numpy and onnxruntime.

A stop is caught: a hit from 0.1 s before a played "stop" to 0.9 s behind it, one for each at most.
A false stop on its own voice: a hit outside everything played (0.3 s before, 1.2 s behind) and within 1.5 s of the lamp's
sounding voice (the block's "own"). The minutes counted are the sound that far from everything played and that near to own voice."""
import argparse, base64, gzip, json, os, sys, tempfile, time, types
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
RATE, STEP, CHUNK, FIRST = 16000, 1280, 1760, 31712
# pai-stop's bars (crates/stop/src/lib.rs): LEAST, and LEAST_OVER_ITS_VOICE for 1.5 s after its own voice.
BAR, BAR_OVER_ITS_VOICE, VOICE_LASTS_MS = 0.9, 0.7, 1500


def session(path):
    import onnxruntime as ort
    ort.set_default_logger_severity(3)
    o = ort.SessionOptions(); o.intra_op_num_threads = int(os.environ.get("OMP_NUM_THREADS", "4")); o.inter_op_num_threads = 1
    return ort.InferenceSession(str(path), o, providers=["CPUExecutionProvider"])


def front_end(models):
    """pai-stop's front end, as a module `features` for theirs.py: a chunk at a time through the mel model, so its floor is the chunk's own."""
    mel_model, embed_model = (session(Path(models) / n) for n in ("melspectrogram.onnx", "embedding_model.onnx"))
    mel_in, embed_in = mel_model.get_inputs()[0].name, embed_model.get_inputs()[0].name

    class FrontEnd:
        def __init__(self, *_, **__):
            pass

        def of(self, sound):
            chunks = 0 if len(sound) < CHUNK else (len(sound) - CHUNK) // STEP + 1
            if not chunks:
                return np.zeros((0, 96), np.float32)
            mel = np.concatenate([mel_model.run(None, {mel_in: sound[None, i * STEP:i * STEP + CHUNK].astype(np.float32)})[0].reshape(8, 32)
                                  for i in range(chunks)]) / 10.0 + 2.0
            count = 0 if len(mel) < 76 else (len(mel) - 76) // 8 + 1
            out = [embed_model.run(None, {embed_in: np.stack([mel[8 * k:8 * k + 76] for k in range(a, min(a + 256, count))])[..., None].astype(np.float32)})[0].reshape(-1, 96)
                   for a in range(0, count, 256)]
            return np.concatenate(out) if out else np.zeros((0, 96), np.float32)

    def stacks(e):
        n = len(e) - 15
        return np.zeros((0, 16, 96), np.float32) if n <= 0 else e[np.arange(n)[:, None] + np.arange(16)[None, :]]

    sys.modules["features"] = types.SimpleNamespace(FrontEnd=FrontEnd, stacks=stacks)


def model(spec):
    from theirs import Theirs
    return Theirs(spec, "stop", {"T": Path("/nowhere/a/b")})


def hearings(scores, bars):
    """said.rs: a hearing begins at the step over its bar, is over under it or after 0.8 s; 1 s is passed over after it."""
    out, i, n = [], 0, len(scores)
    while i < n:
        bar = bars[i]
        if scores[i] < bar:
            i += 1
            continue
        out.append(i)
        j = i + 1
        while j < n and scores[j] >= bar and (j - i) * 0.08 < 0.8:
            j += 1
        i = j + 12
    return out


def lines(path):
    path = str(path)
    if not os.path.exists(path):
        path += ".gz"
    if not os.path.exists(path):
        return
    with (gzip.open(path, "rt") if path.endswith(".gz") else open(path)) as file:
        yield from file


def stretches(path):
    """The recording's blocks, cut where a block is missing: (samples, the time in ms of each block's end, its samples' end, own)."""
    pcm, ends, at, own, last = [], [], [], [], None

    def done():
        return np.concatenate(pcm), np.array(ends), np.array(at, float), np.array(own, bool)

    for line in lines(path):
        one = json.loads(line)
        if "header" not in one:
            continue
        raw = base64.b64decode(one["payload_b64"])
        head, data = raw.split(b"\n", 1)
        head = json.loads(head)
        if pcm and head["sequence"] != last + 1:
            yield done()
            pcm, ends, at, own = [], [], [], []
        last = head["sequence"]
        x = np.frombuffer(data, "<i2")
        pcm.append(x); ends.append((ends[-1] if ends else 0) + len(x)); at.append(one["header"]["at_unix_ms"]); own.append(bool(head.get("own")))
    if pcm:
        yield done()


def played(paths):
    out = []
    for path in paths:
        for line in lines(path):
            one = json.loads(line)
            if "start" in one and "end" in one:
                by = 1000 if one["start"] < 1e11 else 1
                out.append((one.get("kind"), one["start"] * by, one["end"] * by))
    return out


def count(topic, folder, listeners, shown):
    stops = [(a, b) for kind, a, b in shown if kind == "stop"]
    here, seconds, hits = set(), 0.0, {name: [] for name, _, _ in listeners}
    for sound, ends, at, own in stretches(Path(folder) / topic):
        # What the lamp said near each block, and nothing played near it.
        near = np.zeros(len(at), bool)
        for t in at[own]:
            near[np.searchsorted(at, t - 1500):np.searchsorted(at, t + 1500, "right")] = True
        for _, a, b in shown:
            near[np.searchsorted(at, a - 300):np.searchsorted(at, b + 1200, "right")] = False
        seconds += np.diff(np.concatenate([[0], ends]))[near].sum() / RATE
        here.update(n for n, (a, _) in enumerate(stops) if at[0] <= a <= at[-1])
        spoke = at[own]
        for name, ear, (quiet, over) in listeners:
            scores = ear.steps(sound.astype(np.float32))
            samples = FIRST + STEP * np.arange(len(scores))
            blocks = np.minimum(np.searchsorted(ends, samples), len(ends) - 1)
            when = at[blocks] - (ends[blocks] - samples) * 1000 / RATE
            # Its voice counted at each step: said within 1.5 s before it.
            last = np.searchsorted(spoke, when, "right") - 1
            voiced = (last >= 0) & (when - spoke[np.maximum(last, 0)] <= VOICE_LASTS_MS) if len(spoke) else np.zeros(len(scores), bool)
            for i in hearings(scores, np.where(voiced, over, quiet)):
                hits[name].append((when[i], bool(near[blocks[i]])))
    out = {"stops_played": len(here), "own_voice_minutes": round(seconds / 60, 1)}
    for name, found in hits.items():
        caught, used = [], set()
        for n in sorted(here):
            a, b = stops[n]
            first = next((i for i, (t, _) in enumerate(found) if i not in used and a - 100 <= t <= b + 900), None)
            caught.append(int(first is not None))
            used.add(first)
        out[name] = {"caught": sum(caught), "one_by_one": "".join(map(str, caught)), "false_on_own_voice": sum(o for _, o in found),
                     "false_at": [round(t) for t, o in found if o]}
    return out


def tried():
    """A made recording and a listener that hears anything loud: the counting itself."""
    class Loud:
        def steps(self, sound):
            n = max(0, (len(sound) - FIRST) // STEP + 1)
            return np.array([float(np.abs(sound[FIRST + STEP * i - STEP:FIRST + STEP * i]).max() > 1000) for i in range(n)], np.float32)

    with tempfile.TemporaryDirectory() as folder:
        t0 = 1_798_000_000_000
        with open(f"{folder}/mic2_over_voice.jsonl", "w") as file:
            for n in range(1000):
                x = np.full(320, 3000 if 250 <= n < 260 or 600 <= n < 610 else 0, "<i2")
                head = dict(sequence=n, own=500 <= n < 700)
                file.write(json.dumps(dict(header=dict(at_unix_ms=t0 + 20 * (n + 1)), payload_b64=base64.b64encode(json.dumps(head).encode() + b"\n" + x.tobytes()).decode())) + "\n")
        with open(f"{folder}/played.jsonl", "w") as file:
            for a in (5.0, 16.0):
                file.write(json.dumps(dict(kind="stop", start=t0 + a * 1000, end=t0 + a * 1000 + 200)) + "\n")
        got = count("mic2_over_voice.jsonl", folder, [("loud", Loud(), (0.9, 0.9))], played([f"{folder}/played.jsonl"]))
    assert got["stops_played"] == 2 and got["loud"]["one_by_one"] == "10" and got["loud"]["false_on_own_voice"] == 1, got
    print("OK")


def main():
    if sys.argv[1:] == ["--try"]:
        return tried()
    args = sys.argv[1:]
    cut = args.index("--") if "--" in args else len(args)
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--models", required=True); p.add_argument("--theirs"); p.add_argument("--json"); p.add_argument("recording", nargs="+")
    a = p.parse_args(args[:cut])
    front_end(a.models)
    with tempfile.TemporaryDirectory() as folder:
        today = Path(folder) / "model.json"
        today.write_text(json.dumps({"form": "features", "file": str((Path(a.models) / "stop.onnx").resolve()), "stop_grids": 2, "stop_bar": BAR}))
        listeners = [("today", model(today), (BAR, BAR_OVER_ITS_VOICE))]
    if a.theirs:
        spec = json.loads(Path(a.theirs).read_text())
        if spec.get("form") not in ("features", "audio"):
            sys.exit('a sent model here is "features" or "audio" alone: no program that came with it is run')
        listeners.append(("theirs", model(a.theirs), (spec["stop_bar"], spec.get("stop_bar_own_voice", spec["stop_bar"]))))
    shown = played(args[cut + 1:])
    out = {}
    for folder in a.recording:
        for topic in ("mic2_over_voice.jsonl", "mic2_audio.jsonl"):
            began = time.time()
            got = count(topic, folder, listeners, shown)
            if not got["stops_played"] and not got["own_voice_minutes"]:
                continue
            name = f"{Path(folder).name} {topic.split('.')[0]}"
            out[name] = got
            print(f"{name}: {got['stops_played']} stops played, {got['own_voice_minutes']} min of its own voice ({time.time() - began:.0f} s)")
            for who, _, (quiet, over) in listeners:
                g = got[who]
                print(f"  {who} at {quiet}, over its voice {over}: {g['caught']} caught, {g['false_on_own_voice']} false on its own voice\n    {g['one_by_one']}")
    if a.json:
        Path(a.json).write_text(json.dumps(out))


if __name__ == "__main__":
    main()
