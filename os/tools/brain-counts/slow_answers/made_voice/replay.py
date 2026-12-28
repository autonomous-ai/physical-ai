"""Run on macOS with the OS source used on the lamp.

    python3 replay.py /path/to/physical-ai/os

Reference run 3a032ecab9, Samantha/Alex/Karen installed, no microphone, no bus.
Cargo builds only pai-hear and its dependencies. Real voice detection, scripted
sound scores and finished decisions. Durations follow samples, not CPU time.
A split is more than one end. Gaps are silence added to each pair of WAVs.
"""
import json
import subprocess
import sys
import tempfile
import wave
from collections import Counter, namedtuple
from itertools import product
from pathlib import Path

VOICES = ("Samantha", "Alex", "Karen")
PHRASES = ("Hey Lamp, what time is it?", "Turn the light down.",
           "Set a timer for ten minutes.", "Tell me about the moon.",
           "Set a timer", "for ten minutes.", "Set an alarm for six.", "No, make it seven.")
Trial = namedtuple("Trial", "pauses resumes ends first_pause_ms first_end_ms last_end_ms open")


def compile_probe(root, dest):
    build = subprocess.check_output(
        ["cargo", "build", "--locked", "-p", "pai-hear", "--lib", "--message-format=json"],
        cwd=root, text=True)
    libs = {}
    for item in map(json.loads, build.splitlines()):
        if item["reason"] == "compiler-artifact":
            for file in item["filenames"]:
                if file.endswith(".rlib"):
                    libs[item["target"]["name"]] = Path(file)
    deps = libs["pai_msgs"].parent
    flags = []
    for name in ("pai_hear", "pai_msgs", "pai_turn_end_wire"):
        flags.extend(["--extern", f"{name}={libs[name]}"])
    subprocess.run(["rustc", "--edition=2024", Path(__file__).resolve().with_name("probe.rs"),
                    "-L", f"dependency={deps}", *flags, "-o", dest / "probe"], cwd=root, check=True)


def generate(dest):
    for voice in VOICES:
        for i, text in enumerate(PHRASES):
            path = dest / f"{voice}-{i}.wav"
            subprocess.run(["say", "-v", voice, "-o", path, "--file-format=WAVE",
                            "--data-format=LEI16@16000", text], check=True)
            with wave.open(str(path)) as wav:
                if wav.getparams()[:3] != (1, 2, 16000) or wav.getnframes() < 3200:
                    raise ValueError(f"Check local speech synthesis for {voice}")
                path.with_suffix(".pcm").write_bytes(wav.readframes(wav.getnframes()))


def trials(dest):
    def run(v, k, score, mode, gap=0):
        args = [dest / "probe", f"{v}-{k}.pcm", score, mode, str(gap)]
        if gap:
            args.append(f"{v}-{k+1}.pcm")
        result = subprocess.check_output(args, text=True, cwd=dest)
        return Trial(*map(int, result.split()))

    # Numeric mode = milliseconds after each pause before Finished::Yes.
    modes = [(p, "sound") for p in ("na", "1", "0.7", "0")]
    modes += [("1", m) for m in ("unknown", "silent", "wait", "hold")]
    modes += [("0", m) for m in ("0", "200", "500", "900")]
    for score, mode in modes:
        single = [run(v, k, score, mode) for v, k in product(VOICES, range(4))]
        print("single", score, mode, len(single), "first pause, first end, ends, open",
              dict(Counter((r.first_pause_ms, r.first_end_ms, r.ends, r.open) for r in single)))
    # join = No on the first pause, Yes on each later one. No linguistic model.
    for mode in ("0", "200", "500", "900", "sound", "join"):
        for k, label in ((4, "unfinished"), (6, "correction")):
            rows = [(gap, run(v, k, "na", mode, gap))
                    for v, gap in product(VOICES, (400, 700, 1000))]
            splits = Counter(g for g, r in rows if r.ends > 1)
            print(label, mode, len(rows), "splits", sum(splits.values()), dict(splits),
                  "incomplete", sum(bool(r.open or not r.ends) for _, r in rows))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as d:
        folder = Path(d)
        compile_probe(Path(sys.argv[1]), folder)
        generate(folder)
        trials(folder)
