#!/usr/bin/env python3
"""The lamp's own voice, answer by answer, as it was given to its speaker: for whoever judges how it says a thing.

    python3 -B -I own_sound.py RUN FOLDER tongue|tonguevi|feeling|laugh|low
    python3 -B -I own_sound.py --rehearse RUN          before the evening, over any real record with speaker/play in it

`tongue_read.py` and `feeling_listen.py` want the lamp's ten answers as sound. No microphone topic that a lamp's record has can give them: `mic2/audio` has its voice cleaned away, and `mic1/audio` is on in no product
unit (`PAI_BUS_AUDIO`, os/docs/ears.md). `speaker/play` has it, 24 kHz, to the sample, with nobody of the room in it, and is there whenever the lamp speaks. So the record needs that topic, as `pai-bus record` writes it.

Then, with nothing changed in either:
    python3 -B -I tongue_read.py --clips FOLDER --model MODEL
    python3 -B -I feeling_listen.py listen FOLDER A

RUN has cases.jsonl, act/progress, mind/decision, speaker/play and speaker/played. Match each answer to the question it follows, before the next question starts.
A missing or duplicate answer, lost block or unknown end leaves just that case unmeasured (?). If someone cut it off, keep only the samples confirmed played.
This is what its speaker was given. How the room or the speaker changes it isn't in it, nor how loud it was. The sound stays on the Mac that has the record; prints ids and seconds alone."""
import base64, importlib.util, json, math, sys, wave
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


R = load("tongue_read", HERE / "tongue_read.py")
V = load("voice", HERE.parent / "voice_among_people" / "voice_among_people.py")
V.TOPICS = ("act/progress", "speaker/played", "mind/decision")
GIVEN, OURS = 24_000, 16_000


def files(run):
    return [path for path in sorted(run.rglob("*.jsonl*")) if path.name.endswith((".jsonl", ".jsonl.gz"))]


def given(run):
    """Of each ask the blocks it was given, by where they begin; and how long it is, where its last block says that it's the last."""
    out, totals = {}, {}
    for path in files(run):
        for record in R.lines(path):
            head = record.get("header") if isinstance(record, dict) else None
            if not isinstance(head, dict) or head.get("topic") != "speaker/play":
                continue
            top, _, pcm = base64.b64decode(record["payload_b64"]).partition(b"\n")
            top = json.loads(top)
            if top.get("of") and pcm:
                out.setdefault(top["of"], {})[top["from"]] = pcm
            if top.get("of") and top.get("last"):
                totals[top["of"]] = top["from"] + len(pcm) // 2
    return out, totals


def nowhere(end):
    """`pai-sound` tells the end with no place of its own, 0 to 0, where the last stretch was told just before it."""
    return end["ended"] == "whole" and end["to"] == 0


def sounded(end, total):
    """How many samples of an ask sounded. A whole end without a place is all of it (`total`), or None if that isn't told. A drop or a failure is never made longer."""
    return total if nowhere(end) else end["to"]


def whole(blocks, heard):
    """The first `heard` samples, or None where one is missing."""
    out = b""
    for start, pcm in sorted(blocks.items()):
        if len(out) // 2 >= heard:
            break
        if start != len(out) // 2:
            return None
        out += pcm
    return out[:heard * 2] if len(out) // 2 >= heard else None


def to_16k(pcm):
    """Two samples for each three. What lies over 7.6 kHz goes first, or it would come back as another tone."""
    source = memoryview(pcm).cast("h")
    half, cut = 24, 7_600 / 48_000
    taps = [2 * (2 * cut if n == 0 else math.sin(2 * math.pi * cut * n) / (math.pi * n)) * (0.54 + 0.46 * math.cos(math.pi * n / half)) for n in range(-half, half + 1)]
    out = bytearray()
    for n in range(len(source) * 2 // 3):
        middle = 3 * n                                  # in samples at 48 kHz, where each second one is nothing
        first = middle - half + (middle - half) % 2
        total = sum(source[at // 2] * taps[at - middle + half] for at in range(first, middle + half + 1, 2) if 0 <= at // 2 < len(source))
        out += max(-32_768, min(32_767, round(total))).to_bytes(2, "little", signed=True)
    return bytes(out)


def matched(run, ids, told):
    """Match each question to one answer and its confirmed parts, before reading any audio."""
    path = run / "cases.jsonl"
    trials = list(R.lines(path if path.exists() else run / "cases.jsonl.gz"))
    if [trial["id"] for trial in trials] != ids:
        raise SystemExit("The list isn't the one that is asked for.")
    says, *_, topics = V.read(told)
    # Count every decision that began answering, even if its entire playback report was lost.
    lines = {body["id"] for _, body in topics["mind/decision"] if body["cause"] == "line"}
    answers = {one["cause"]: one for one in says if one["kind"] == "an answer"}
    began, started, ends = {}, {}, {}
    for at, body in topics["act/progress"]:
        cause = body.get("cause")
        if body.get("kind") == "speech" and body["status"] == "started" and cause in lines:
            began.setdefault(cause, at)
            started.setdefault(cause, set()).add(body["id"])
    # The final report may have no samples of its own. Its "to" still counts every sample played.
    for _, body in topics["speaker/played"]:
        if body.get("of") and body.get("ended"):
            ends.setdefault(body["of"], body)
    for n, trial in enumerate(trials):
        since, until = trial["said"][-1]["to"], trials[n + 1]["said"][0]["from"] if n + 1 < len(trials) else math.inf
        here = [cause for cause, at in began.items() if since <= at < until]
        if len(here) != 1:
            yield trial["id"], None, {}, "no answer" if not here else "two answers"
            continue
        cause = here[0]
        if cause not in answers:
            yield trial["id"], None, {}, "playback unconfirmed"
            continue
        answer = answers[cause]
        asks = sorted(answer["asks"], key=lambda ask: ask[0]["start_us"])
        heard = {ask[0]["of"]: max(part["to"] for part in ask) for ask in asks}
        if started[cause] != heard.keys():
            yield trial["id"], None, {}, "a part missing"
            continue
        if any(ask not in ends or ends[ask]["ended"] not in ("whole", "dropped") or not nowhere(ends[ask]) and ends[ask]["to"] < last
               for ask, last in heard.items()):
            yield trial["id"], None, {}, "playback unconfirmed"
            continue
        yield trial["id"], cause, {ask: ends[ask] for ask in heard}, ""


def answers(run, ids):
    matches = list(matched(run, ids, V.rows(str(run))))
    blocks, totals = given(run)
    if not blocks:
        raise SystemExit("No speaker/play in this record: nothing can be judged by it.")
    out = []
    for case, _, ends, why in matches:
        if why:
            out.append((case, None, why))
            continue
        lasts = {ask: sounded(end, totals.get(ask)) for ask, end in ends.items()}
        if None in lasts.values():
            out.append((case, None, "whole, and how long isn't told"))
            continue
        parts = [whole(blocks.get(ask, {}), last) for ask, last in lasts.items()]
        out.append((case, None, "a block lost") if None in parts else (case, b"".join(parts), ""))
    return out


def rehearse(run):
    """Before the evening, over any record of a real lamp: whether what it says can be cut at all. Nothing is kept, no word is read."""
    run = Path(run)
    (blocks, totals), ends, seen = given(run), {}, {}
    for _, topic, body in V.rows(str(run)):
        seen[topic] = seen.get(topic, 0) + 1
        if topic == "speaker/played" and body.get("of") and body.get("ended"):
            ends.setdefault(body["of"], body)
    print("in it: " + (", ".join(f"{topic} {count}" for topic, count in sorted(seen.items())) or "nothing") + f", speaker/play of {len(blocks)} asks")
    lasts = {ask: sounded(end, totals.get(ask)) for ask, end in ends.items()}
    cut = [ask for ask, last in lasts.items() if ask in blocks and last and whole(blocks[ask], last)]
    none, lost = [ask for ask in ends if ask not in blocks], [ask for ask in ends if ask in blocks and ask not in cut and (lasts[ask] is None or lasts[ask])]
    print(f"told whole with no place of their own: {sum(map(nowhere, ends.values()))}, of these how long isn't told: {sum(last is None for last in lasts.values())}")
    print(f"things that sounded and ended: {len(ends)}; their sound whole {len(cut)}, a block lost {len(lost)}, none of it there {len(none)}")
    if cut:
        pcm = b"".join(whole(blocks[ask], lasts[ask]) for ask in cut[:5])
        print(f"the first {len(cut[:5])} are {len(pcm) / 2 / GIVEN:.1f} s, at 16 kHz {len(to_16k(pcm)) / 2 / OURS:.1f} s; loudest sample {max(map(abs, memoryview(pcm).cast('h')))}")
    says = "IT CAN BE CUT" if len(cut) >= 0.9 * len(ends) > 0 else "NOT LIKE THIS: tonight's lists couldn't be judged"
    print(says)
    return says


def main(run, folder, which):
    run, folder = Path(run), Path(folder)
    found = answers(run, [f"{which}-{n:02}" for n in range(1, 15 if which == "low" else 11)])
    folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    for name, pcm, why in found:
        if pcm is None:
            print(f"{name}: ? {why}")
            continue
        kept = which in ("feeling", "laugh", "low")          # for an ear, as the lamp was given it
        rate = GIVEN if kept else OURS
        with wave.open(str(folder / f"{name}.wav"), "wb") as file:
            file.setparams((1, 2, rate, 0, "NONE", ""))
            file.writeframes(pcm if kept else to_16k(pcm))
        print(f"{name}: {len(pcm) / 2 / GIVEN:.1f} s")
    print(f"{sum(pcm is not None for _, pcm, _ in found)} of {len(found)} answers cut")


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--rehearse":
        raise SystemExit(0 if rehearse(sys.argv[2]).startswith("IT CAN") else 1)
    if len(sys.argv) != 4 or sys.argv[3] not in ("tongue", "tonguevi", "feeling", "laugh", "low"):
        raise SystemExit(__doc__)
    main(*sys.argv[1:])
