#!/usr/bin/env python3
"""Does one voice hold through a long story, and does it whisper when it's asked to? The two kinds of its row (ElevenLabs) beside the three of one_voice.py.

    python3 -B -I long_voice.py stories RUN BUS --model MODEL [--cli CLI] [--heard story-03=said ...]
    python3 -B -I long_voice.py ear FOLDER                 one person with headphones: did it whisper? FOLDER is own_sound.py RUN FOLDER low
    python3 -B -I long_voice.py whispers FOLDER            the count of low14

RUN and BUS as one_voice.py has them: the runner's folder and the bus record of the same block, on the recording Mac. The sound is what the lamp was given to say, cut from
`speaker/play`, and no room. Prints numbers and ids, no word that was read, and keeps no sound.

The bars, set on 30 December, 19:10, before anything had played. A kind is held with nine of ten.
  a long story   No silence of a tenth of a second and more where its sound stood still. No three words of the text in a row that the reader misses, and at most 3 in 100 read
                 otherwise: a reader that finds more only finds it, and an ear decides: --heard story-03=said. Until then the story is open, and an open one is no yes.
                 And it doesn't fade: its last quarter is no more than 3 dB louder or softer than its first, by the loudness of what sounds.
  a whisper      Of ten asks for one, whoever hears the answer alone says that it's whispered. Among them are four plain questions, and the listener isn't told which: who hears a
                 whisper in two of those or more can't tell them apart in this voice, and nothing is said.
Two readers' faults stay open: a story is read by a machine that may lose a word nobody misses, and a whisper that is only soft is the listener's to call."""
import argparse
import json
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import lamp_pair
import one_voice
from lamp_list import cases

HOLE_MS, IN_A_ROW, OF_A_HUNDRED, FADES_DB = one_voice.HOLE_MS, 3, 3, 3.0
FRAME = 320                              # 20 ms at 16 kHz
LOW = HERE.parent / "how_it_speaks" / "low14.json"


def in_a_row(lost):
    """The most words lost one behind the other, by their places."""
    best = run = 0
    before = None
    for place in sorted(lost):
        run = run + 1 if place - 1 == before else 1
        best, before = max(best, run), place
    return best


def fades_db(pcm):
    """How much louder its last quarter is than its first, by the frames in which something sounds: none in a hundredth of the loudest one's power counts. None: too little of it."""
    samples = memoryview(pcm[:len(pcm) // 2 * 2]).cast("h")
    powers = [sum(one * one for one in samples[at:at + FRAME]) / FRAME for at in range(0, len(samples) - FRAME + 1, FRAME)]
    floor, part = max(powers, default=0) / 100, len(powers) // 4
    ends = [[power for power in powers[since:until] if power > floor] for since, until in ((0, part), (len(powers) - part, len(powers)))]
    if min(map(len, ends)) < 10:
        return None
    first, last = (sum(end) / len(end) for end in ends)
    return 10 * math.log10(last / first)


def judged(case, tokens, timing, fades, ear=None):
    """yes, no or ?, and why, of one story."""
    if not tokens or fades is None:
        return "?", "nothing read, or too little of it sounds"
    if timing["largest_step_ms"] >= HOLE_MS:
        return "no", f"silent for {timing['largest_step_ms']:.0f} ms within it"
    if abs(fades) > FADES_DB:
        return "no", f"its last quarter is {fades:+.1f} dB"
    target = lamp_pair.words(case["text"])
    wrong, lost = lamp_pair.edits(target, tokens)
    if in_a_row(lost) >= IN_A_ROW or wrong * 100 > OF_A_HUNDRED * len(target):
        if ear != "said":
            return ("no", "an ear heard it wrong") if ear else ("?", f"{wrong} of {len(target)} words read otherwise, {in_a_row(lost)} missing in a row: for an ear")
    return "yes", f"{wrong} of {len(target)} words read otherwise"


def report(reads, heard, told):
    """`told`: the ids of the stories that were said to the lamp. One that wasn't is no case."""
    results, soon = [], []
    for case in cases("stories"):
        if case["id"] not in told:
            continue
        tokens, timing, fades = reads.get(case["id"]) or (None, None, None)
        verdict, why = judged(case, tokens, timing, fades, heard.get(case["id"]))
        results.append(verdict)
        if timing:
            soon.append(timing["first_ms"])
        print(case["id"], verdict, why, f"first {timing['first_ms']:.0f} ms, last quarter {fades or 0:+.1f} dB" if timing else "")
    print(one_voice.said("a long story", results))
    if soon:
        print(f"heard after {sorted(soon)[len(soon) // 2]:.0f} ms in the middle: no bar of this list, and more than the maker's own time")
    return results


def played(run):
    if json.loads((run / "run.json").read_text())["block"] != "stories":
        raise SystemExit("Not the block `stories`.")
    rows = list(lamp_pair.audio.R.lines(run / "plays.jsonl"))
    if len({row["id"] for row in rows}) != len(rows):
        raise SystemExit("A story was played twice.")
    return rows


def spoken(rows):
    """The stories the lamp said. The runner writes one down too that was muted, refused or let go, and that is no case (Rebrand on #13196, 30 December)."""
    others = [f"{row['id']} {row['line']}" for row in rows if row["line"] != "spoken"]
    if others:
        print("asked for and not said:", ", ".join(others))
    return {row["id"] for row in rows if row["line"] == "spoken"}


def stories(args, listen=lamp_pair.audio.R.listen):
    reads, rows = {}, played(args.run)
    for one, _, pcm, timing in lamp_pair.clips(rows, args.bus):
        text = listen(pcm, "en", args.cli, args.model)
        reads[one] = lamp_pair.words(text or ""), timing, fades_db(pcm)
    return report(reads, one_voice.marks(args.heard, ("said", "wrong")), spoken(rows))


def ear(folder, ask=input, player=one_voice.play):
    """Each clip there is, once and as often as they like. What was asked isn't shown, nor that some asked for none."""
    file = folder / "low.json"
    if file.exists():
        raise SystemExit("These have been heard already.")
    found = {}
    for clip in sorted(folder.glob("low-*.wav")):
        player(clip)
        while (answer := ask("Is that whispered? [y/n/?, Enter: again] ").strip().lower()) not in ("y", "n", "?"):
            if not answer:
                player(clip)
        found[clip.stem] = {"y": "yes", "n": "no", "?": "?"}[answer]
    if not found:
        raise SystemExit("No clip lies there.")
    file.write_text(json.dumps(found))
    return found


def whispers(found):
    plan = json.loads(LOW.read_text(encoding="utf-8"))
    marks = {want: [found[case["id"]] for case in plan if case["want"] == want and case["id"] in found] for want in ("whisper", "aloud")}
    false = marks["aloud"].count("yes")
    line = one_voice.said("a whisper", marks["whisper"])
    print(line if false < 2 else line.rsplit(":", 1)[0] + ": nothing is said")
    print(f"heard as one, and nobody had asked for it: {false} of {len(marks['aloud'])}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    does = parser.add_subparsers(dest="does", required=True)
    one = does.add_parser("stories")
    one.add_argument("run", type=Path)
    one.add_argument("bus", type=Path)
    one.add_argument("--model", required=True)
    one.add_argument("--cli", default="whisper-cli")
    one.add_argument("--heard", nargs="+", default=[])
    for what in ("ear", "whispers"):
        does.add_parser(what).add_argument("folder", type=Path)
    args = parser.parse_args()
    if args.does == "stories":
        stories(args)
    elif args.does == "ear":
        ear(args.folder)
    else:
        whispers(json.loads((args.folder / "low.json").read_text()))


if __name__ == "__main__":
    main()
