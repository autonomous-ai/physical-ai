"""How well does one voice say what it's given? Plain lines and questions, by the block `kinds` of lamp_run.py; and `laugh10`, by an ear.

    python3 -B -I one_voice.py read RUN BUS --model MODEL [--cli CLI] [--heard ID=said ID=wrong ...] [--asks ID=yes ID=no ...]
    python3 -B -I one_voice.py cut RUN BUS FOLDER [--ids 105 …]     the questions as clips, and any line a reader read otherwise
    python3 -B -I one_voice.py ear FOLDER asks|laugh|words    one person with headphones: did it ask? did it laugh? is each word there?
    python3 -B -I one_voice.py laughs FOLDER                the count of laugh10

RUN and BUS as lamp_pair.py reads them: the runner's folder and the bus record of the same block, on the recording Mac. The sound is what the lamp was given to say,
cut from `speaker/play`, and no room. `read` prints numbers and ids, no word that was read, and keeps no sound.

The bars, set on 30 December before anything had played. A kind counts from ten lines that could be judged; under ten nothing is said. It is held with nine of ten:
  Counted is what was played: nine lines played are too few, though all nine are right. A tenth that was played and nobody has judged yet is open.
  a plain line   each word is said, none too many, and no silence of a tenth of a second and more where its sound stood still. A reader that
                 finds a word wrong only finds it. An ear decides: --heard 105=said. Until then the line is open, and an open one is no yes.
  a question     the same, and whoever hears it, without its words before them, says that something was asked: --asks 115=yes.
  a laugh        whoever hears the answer says that it laughs in it. Not that the answer is funny.
How soon it was heard is printed beside it: from the ask to the loudspeaker. The board's bar for the maker, its first sound within 0.2 s, is another time: `took.py` over
the journal of `pai-speak` has it."""
import argparse, json, subprocess, sys, wave
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import lamp_pair
from lamp_list import cases

HOLE_MS, TEN, NINE = 100, 10, 9
KINDS = {"plain": "a plain line", "question": "a question"}
LAUGHS = [f"laugh-{n:02}" for n in range(1, 11)]


def marks(given, allowed):
    out = dict(one.split("=", 1) for one in given)
    if len(out) != len(given) or not set(out.values()) <= set(allowed):
        raise SystemExit("One mark for each line, and only: " + ", ".join(allowed))
    return out


def judged(case, read, heard, asks):
    """yes, no or ?, and why, of one line. `read`: its words as the reader has them and its times, or none."""
    if not read or not read[0]:
        return "?", "no whole sound of it, or nothing read"
    tokens, timing = read
    if timing["largest_step_ms"] >= HOLE_MS:
        return "no", f"silent for {timing['largest_step_ms']:.0f} ms within it"
    ear = heard.get(case["id"])
    if ear == "wrong":
        return "no", "an ear heard it wrong"
    wrong = lamp_pair.edits(lamp_pair.words(case["text"]), tokens)[0]
    if wrong and ear != "said":
        return "?", f"{wrong} read otherwise: for an ear"
    if case["kind"] == "question":
        asked = asks.get(case["id"])
        if asked != "yes":
            return ("no", "it didn't sound asked") if asked else ("?", "did it ask? for an ear")
    return "yes", ""


def said(kind, results):
    count = {what: sum(one == what for one in results) for what in ("yes", "no", "?")}
    # Nine of the ten that were played, whatever is open: an open one may still be a no.
    verdict = ("too few" if len(results) < TEN else "HELD" if count["yes"] * TEN >= NINE * len(results) else
               "MISSED" if (count["yes"] + count["?"]) * TEN < NINE * len(results) else "open")
    return f"{kind}: {count['yes']} of {len(results)}, no {count['no']}, open {count['?']}: {verdict}"


def begun(rows):
    """Of each line whose sound began, whether the lamp says it spoke it whole. One that never began, muted or refused, is no case, and is named."""
    never = [row for row in rows if row.get("line") != "spoken" and not row["events"]["act/progress"]]
    if never:
        print("asked for and never begun, so no case:", ", ".join(f"{row['id']} {row.get('line')}" for row in never))
    return {row["id"]: row.get("line") == "spoken" for row in rows if row not in never}


def report(reads, heard, asks, played):
    """`played`: by `begun`. Whatever isn't in it is no case, and nobody can judge it."""
    out = {kind: [] for kind in KINDS}
    soon = []
    for case in cases("kinds"):
        if case["id"] not in played:
            continue
        read = reads.get(case["id"])
        verdict, why = judged(case, read, heard, asks) if played[case["id"]] else ("no", "it began, and wasn't said to its end")
        out[case["kind"]].append(verdict)
        if read:
            soon.append(read[1]["first_ms"])
        print(case["id"], KINDS[case["kind"]], verdict, why, f"first {read[1]['first_ms']:.0f} ms" if read else "")
    for kind, results in out.items():
        print(said(KINDS[kind], results))
    if soon:
        print(f"heard after the ask, the way to the loudspeaker in it: the middle {sorted(soon)[len(soon) // 2]:.0f} ms, the last {max(soon):.0f}, of {len(soon)}")
    return out


def played(run):
    meta = json.loads((run / "run.json").read_text())
    if meta["block"] != "kinds":
        raise SystemExit("Not the block `kinds`.")
    rows = list(lamp_pair.audio.R.lines(run / "plays.jsonl"))
    if len({row["id"] for row in rows}) != len(rows):
        raise SystemExit("A line was played twice.")
    print("build", meta["build"], "lamp", meta["lamp"], "asked for", len(rows))
    return rows


def cut(run, bus, folder, ids=()):
    of_list = {case["id"]: case["kind"] for case in cases("kinds")}
    if set(ids) - of_list.keys():
        raise SystemExit("Not of this list: " + ", ".join(sorted(set(ids) - of_list.keys())))
    asks = set(ids) or {one for one, kind in of_list.items() if kind == "question"}
    rows = played(run)
    folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    made = 0
    for one, _, pcm, _ in lamp_pair.clips(rows, bus):
        if one in asks:
            with wave.open(str(folder / f"{one}.wav"), "wb") as file:
                file.setparams((1, 2, 16_000, 0, "NONE", ""))
                file.writeframes(pcm)
            made += 1
    print(f"{made} of {len(asks)} lines cut. Take the folder away once they're heard.")
    return made


def read(args):
    rows = played(args.run)
    report(lamp_pair.read(rows, args.bus, args.cli, args.model), marks(args.heard, ("said", "wrong")), marks(args.asks, ("yes", "no")), begun(rows))


def play(path):
    subprocess.run(["/usr/bin/afplay", str(path)], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


ASKED = {"laugh": "Did it laugh? [y/n/?, Enter: again] ", "asks": "Did it ask something? [y/n/?, Enter: again] ", "words": "Is each word there, and right? [y/n/?, Enter: again] "}


def ear(folder, what, ask=input, player=play):
    """Each clip there is, once and as often as they like. What was to be said isn't shown, but for `words`, once it has sounded."""
    file = folder / f"{what}.json"
    if file.exists():
        raise SystemExit("This one has been heard already.")
    text = {case["id"]: case["text"] for case in cases("kinds") if what == "words" or case["kind"] == "question"}
    ids = LAUGHS if what == "laugh" else list(text)
    found = {}
    for one in ids:
        clip = folder / f"{one}.wav"
        if not clip.is_file():
            continue
        player(clip)
        question = (f"{one}: {text[one]}\n" if what == "words" else "") + ASKED[what]
        while (answer := ask(question).strip().lower()) not in ("y", "n", "?"):
            if not answer:
                player(clip)
        found[one] = {"y": "yes", "n": "no", "?": "?"}[answer]
    if not found:
        raise SystemExit("No clip lies there.")
    file.write_text(json.dumps(found))
    if what != "laugh":
        name, says = ("--asks", {"yes": "yes", "no": "no"}) if what == "asks" else ("--heard", {"yes": "said", "no": "wrong"})
        print(name, *(f"{one}={says[mark]}" for one, mark in found.items() if mark != "?"))
    return found


def laughs(folder):
    found = json.loads((folder / "laugh.json").read_text())
    # Every clip that was cut is an answer that sounded; one that couldn't be cut is no case.
    print(said("a laugh", [found[one] for one in LAUGHS if one in found]))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    does = parser.add_subparsers(dest="does", required=True)
    one = does.add_parser("read")
    one.add_argument("run", type=Path)
    one.add_argument("bus", type=Path)
    one.add_argument("--model", required=True)
    one.add_argument("--cli", default="whisper-cli")
    one.add_argument("--heard", nargs="+", default=[])
    one.add_argument("--asks", nargs="+", default=[])
    one = does.add_parser("cut")
    for what in ("run", "bus", "folder"):
        one.add_argument(what, type=Path)
    one.add_argument("--ids", nargs="+", default=[])
    one = does.add_parser("ear")
    one.add_argument("folder", type=Path)
    one.add_argument("what", choices=["asks", "laugh", "words"])
    does.add_parser("laughs").add_argument("folder", type=Path)
    args = parser.parse_args()
    if args.does == "read":
        read(args)
    elif args.does == "cut":
        cut(args.run, args.bus, args.folder, args.ids)
    elif args.does == "ear":
        ear(args.folder, args.what)
    else:
        laughs(args.folder)


if __name__ == "__main__":
    main()
