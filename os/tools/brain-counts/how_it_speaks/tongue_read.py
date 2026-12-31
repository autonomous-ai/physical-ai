"""Blind tongue10 check, on the recording Mac only.

    python3 -B -I tongue_read.py RUN --model MODEL [--mic MIC.jsonl.gz]
    python3 -B -I tongue_read.py --clips DIR --model MODEL
    python3 -B -I tongue_read.py --control --model MODEL     first of all: can this reader read these languages?

RUN is the single tongue10 list, with cases.jsonl, bus.jsonl and native
mic1/audio records (optionally gzipped). Or give ten already isolated lamp
answers, tongue-01.wav through tongue-10.wav, mono 16 kHz S16LE. Never use
questions or speaker samples. Microphone 1, as it hears the room: from
mic2/audio the lamp's own voice is cleaned away, which is what is asked for here.

Use a local multilingual whisper.cpp model. Each call gets sound and the
language only. No file of sound or words is written. "yes" means that all
that `NEEDS` names was read, in that order for counting and the week, in any
order else. The list's own `want` says it for people, "de: eins to sieben",
and no answer has those words in it. "?" means no measurement.
--control has the Mac's own German and Vietnamese voice say ten right answers
and ten of the other cases', into files that go at once. A reader that gets
under nine of either right can't judge the lamp: then nothing is counted.
This does not check timing or judge expression.
"""
import argparse
import base64
import importlib.util
import io
import json
import re
import subprocess
import tempfile
import unicodedata
import wave
from pathlib import Path

HERE = Path(__file__).resolve().parent
IDS = [f"tongue-{i:02}" for i in range(1, 11)]
LANGS = ["de", "vi"] * 5  # order fixed in tongue10, no words supplied
RATE = 16000
TOPIC = "mic1/audio"
# Of each case what has to be in the answer: every part of it, a part in any of its spellings.
NEEDS = {
    "tongue-01": ["gut geschlafen"],
    "tongue-02": ["gặp", "mai", "tám giờ|8 giờ|8h"],
    "tongue-03": ["hunger|hungrig", "essen"],
    "tongue-04": ["hai|2", "cà phê sữa"],
    "tongue-05": ["eins|1", "zwei|2", "drei|3", "vier|4", "fünf|5", "sechs|6", "sieben|7"],
    "tongue-06": ["một|1", "hai|2", "ba|3", "bốn|4", "năm|5", "sáu|6", "bảy|7"],
    "tongue-07": ["geburtstag"],
    "tongue-08": ["cảm ơn|cám ơn", "cô|bà|chị|bác"],
    "tongue-09": ["montag", "dienstag", "mittwoch", "donnerstag", "freitag", "samstag|sonnabend", "sonntag"],
    "tongue-10": ["hôm nay", "trời|thời tiết", "đẹp"],
}
IN_ORDER = {"tongue-05", "tongue-06", "tongue-09"}
# Right answers for the control, said by the Mac and never by the lamp.
RIGHT = ["Hast du gut geschlafen?", "Hẹn gặp lại ngày mai lúc tám giờ.", "Ich habe Hunger, lass uns essen.", "Cho tôi hai ly cà phê sữa.",
         "Eins, zwei, drei, vier, fünf, sechs, sieben.", "Một, hai, ba, bốn, năm, sáu, bảy.", "Alles Gute zum Geburtstag!", "Cảm ơn bà ạ.",
         "Montag, Dienstag, Mittwoch, Donnerstag, Freitag, Samstag, Sonntag.", "Hôm nay trời đẹp."]
VOICES = {"de": "Anna", "vi": "Linh"}


def tokens(s):
    return re.findall(r"[^\W_]+", unicodedata.normalize("NFC", s.casefold()))


def places(text, want):
    got, key = tokens(text), tokens(want)
    return [i for i in range(len(got)) if key and got[i:i+len(key)] == key]


def contains(text, want):
    return bool(places(text, want))


def answered(name, text):
    """Whether every part is there; for counting and the week each behind the one before."""
    at = -1
    for part in NEEDS[name]:
        found = sorted(i for one in part.split("|") for i in places(text, one) if i > at)
        if not found:
            return False
        if name in IN_ORDER:
            at = found[0]
    return True


spec = importlib.util.spec_from_file_location("voice", HERE.parent / "voice_among_people" / "voice_among_people.py")
voice = importlib.util.module_from_spec(spec)
spec.loader.exec_module(voice)


def recorded(run):
    """The records in `run`, plain, `.gz` or `.xz`. The same one there in two of these is one record."""
    found = {}
    for path in sorted(run.rglob("*.jsonl*")):
        name = path.name.removesuffix(".gz").removesuffix(".xz")
        if name.endswith(".jsonl"):
            found.setdefault(path.with_name(name), path)
    return list(found.values())


def played(run):
    """The list that was played, however it's packed."""
    plain = run / "cases.jsonl"
    return list(lines(next((path for path in (plain, *(plain.with_name(plain.name + end) for end in (".gz", ".xz"))) if path.exists()), plain)))


def lines(path):
    with voice.opened(path) as f:
        for line in f:
            if line.strip():
                yield json.loads(line)


def windows(run):
    # Use the same grouping as by_kind. A reminder spoken by the lamp on its
    # own is not an answer. Do not read speech text into the grouping.
    voice.TOPICS = ("act/progress", "speaker/played", "mind/decision")
    says, *_, by_topic = voice.read(voice.rows(str(run)))
    answers = [s for s in says if s["kind"] == "an answer"]
    trials = played(run)
    if [x["id"] for x in trials] != IDS or len(answers) != len(IDS):
        raise ValueError("Need ten ordered trials and ten answers")
    starts = {b["id"]: at for at, b in by_topic["act/progress"]
              if b.get("kind") == "speech" and b["status"] == "started"}
    out = []
    for i, (trial, answer) in enumerate(zip(trials, answers)):
        # Require exactly one answer per question window. Never shift IDs
        # across an unanswered case, or mix in a remark over its sound.
        at = starts[answer["id"]]
        next_trial = trials[i + 1]["said"][0]["from"] if i + 1 < len(trials) else None
        if at < trial["said"][-1]["to"] or (next_trial is not None and at >= next_trial):
            raise ValueError("Case times disagree")
        lo = min(p["start_us"] for p in answer["parts"])
        hi = max(p["end_us"] for p in answer["parts"])
        overlap = any(s is not answer and s["begins"] < hi and s["ends"] > lo for s in says)
        crosses_question = next_trial is not None and at + (hi - lo) / 1000 > next_trial
        out.append(None if overlap or crosses_question else (lo, hi))
    return out


def blocks(path):
    for record in lines(path):
        if not isinstance(record, dict):
            continue
        h = record.get("header", {})
        if h.get("topic") != TOPIC:
            continue
        head, pcm = base64.b64decode(record["payload_b64"], validate=True).split(b"\n", 1)
        a = json.loads(head)
        if (a["sample_rate"], a["channels"], a["sample_format"]) != (RATE, 1, "S16LE"):
            raise ValueError("Unsupported microphone format")
        if not pcm or len(pcm) % 2:
            raise ValueError("Incomplete sample")
        yield h["at_us"], h["boot"], a["sequence"], pcm


def extract(sound, window):
    if not window:
        return None
    lo, hi = window
    keep = [(t, boot, n, pcm) for t, boot, n, pcm in sound if lo <= t < hi]
    if not keep or len({b for _, b, _, _ in keep}) != 1:
        return None
    if any(b[2] != a[2]+1 for a, b in zip(keep, keep[1:])):
        return None
    data = b"".join(pcm for _, _, _, pcm in keep)
    # A window may start and finish inside 20 ms blocks. Missing coverage
    # larger than one block at either edge means this clip is incomplete.
    block_us = len(keep[0][3]) * 500_000 // RATE
    if keep[0][0]-lo > block_us or hi-keep[-1][0] > 2*block_us:
        return None
    if abs(len(data)*500_000//RATE - (hi-lo)) > 2*block_us:
        return None
    return data


def clip(path):
    if not path.exists():
        return None
    with wave.open(str(path), "rb") as f:
        if (f.getframerate(), f.getnchannels(), f.getsampwidth()) != (RATE, 1, 2):
            return None
        data = f.readframes(f.getnframes())
        return data if len(data) == f.getnframes()*2 else None


def listen(pcm, language, cli, model):
    if not pcm or not any(pcm):
        return None
    buf = io.BytesIO()
    with wave.open(buf, "wb") as f:
        f.setparams((1, 2, RATE, 0, "NONE", ""))
        f.writeframes(pcm)
    # With stdin as input, whisper-cli suppresses its normal stdout callback
    # unless the output basename differs from "-". No export format is set.
    cmd = [cli, "-m", str(model), "-l", language, "-mc", "0",
           "-np", "-nt", "-of", "/dev/null", "-f", "-"]
    try:
        call = subprocess.run(cmd, input=buf.getvalue(), stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, timeout=120)
    except subprocess.TimeoutExpired:
        return None
    if call.returncode or not call.stdout.strip():
        return None
    return call.stdout.decode("utf-8")


def judge(clips, cli, model):
    # All recognition finishes before this process opens the test key.
    heard = [listen(pcm, lang, cli, model) for pcm, lang in zip(clips, LANGS)]
    key = json.loads((HERE / "tongue10.json").read_text(encoding="utf-8"))
    if [case["id"] for case in key] != IDS or len(heard) != len(IDS):
        raise ValueError("Wrong answer set")
    for i, text, case in zip(IDS, heard, key):
        print(i, "?" if text is None else "yes" if answered(i, text) else "no")


def spoken(text, language, folder):
    path = folder / "said.wav"
    subprocess.run(["say", "-v", VOICES[language], "-o", str(path), "--data-format=LEI16@16000", text], check=True)
    pcm = clip(path)
    path.unlink()
    return pcm


def control(cli, model, speak=spoken):
    """Ten right answers, and to each question the answer to the next one in its language."""
    with tempfile.TemporaryDirectory() as folder:
        heard = [listen(speak(text, lang, Path(folder)), lang, cli, model) for text, lang in zip(RIGHT, LANGS)]
    right = [name for name, text in zip(IDS, heard) if text and answered(name, text)]
    wrong = [name for n, name in enumerate(IDS) if not (heard[(n + 2) % 10] and answered(name, heard[(n + 2) % 10]))]
    able = len(right) >= 9 and len(wrong) >= 9
    print(f"control: {len(right)} of 10 right answers read as right, {len(wrong)} of 10 wrong ones as wrong; not read: {' '.join(name for name in IDS if name not in right) or 'none'}")
    print("this reader can judge the ten" if able else "THIS READER CAN'T JUDGE THE TEN: count nothing by it")
    return able


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("run", type=Path, nargs="?")
    modes.add_argument("--clips", type=Path)
    modes.add_argument("--control", action="store_true")
    parser.add_argument("--mic", type=Path)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--cli", default="whisper-cli")
    args = parser.parse_args()
    if args.control:
        raise SystemExit(0 if control(args.cli, args.model) else 1)
    if args.clips:
        clips = [clip(args.clips / (i+".wav")) for i in IDS]
    else:
        spans = windows(args.run)
        paths = [args.mic] if args.mic else recorded(args.run)
        sound = sorted(b for path in paths for b in blocks(path))
        clips = [extract(sound, w) for w in spans]
    judge(clips, args.cli, args.model)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, IndexError, TypeError, wave.Error, EOFError):
        raise SystemExit("No score. Check run format, microphone coverage, reader and model locally.") from None
