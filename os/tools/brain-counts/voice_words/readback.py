"""Play one fixed list, then check its recorded words privately on the recording Mac."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import time
import unicodedata

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import lamp_list
import lamp_listen
import lamp_pair
import lamp_run

sys.path.insert(0, str(HERE.parent / "voice_took"))
import took

LANGS = ("en", "vi", "ja", "zh", "ko", "fr", "da", "es")
BLOCKS = {lang: ("languages.tsv", lang, "usual", lang) for lang in LANGS}
BLOCKS["names"] = ("names.tsv", "nn", "elevenlabs", "en")

PHONON = {"ph-short": ("short",), "ph-long": ("long",),
          "ph-mixed": ("German", "Vietnamese")}
for block in PHONON:
    BLOCKS[block] = ("lines.tsv", block, "phonon", "en")
BLOCKS["ph-names"] = ("names.tsv", "nn", "phonon", "en")


def prompts(block):
    name, prefix, _, _ = BLOCKS[block]
    items = []
    if block in PHONON:
        for case in lamp_list.cases("core"):
            if case["kind"] in PHONON[block]:
                items.append(dict(id=f"{prefix}{len(items)+1:02}", text=case["text"]))
    else:
        for line in (HERE / name).read_text(encoding="utf-8").splitlines():
            key, text = line.split("\t")
            if key.startswith(prefix):
                items.append(dict(id=key, text=text))
    if ([p["id"] for p in items] != [f"{prefix}{n:02}" for n in range(1, 11)]
            or len({p["text"].strip() for p in items if p["text"].strip()}) != 10):
        raise ValueError("Each list needs ten distinct prompts in order")
    return items


def digest(items):
    return hashlib.sha256(json.dumps(items, sort_keys=True).encode()).hexdigest()


def run(args):
    import pai
    items = prompts(args.block)
    args.folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    meta = dict(block=args.block, build=args.build, lamp=args.lamp, prompts=digest(items))
    (args.folder / "run.json").write_text(json.dumps(meta))
    with pai.connect(args.address) as robot, (args.folder / "plays.jsonl").open("x") as log:
        for item in items:
            print("begin", item["id"], flush=True)
            row = lamp_run.play_case(robot, item, recording=True)
            print(json.dumps(row), file=log, flush=True)
            print("end", row["id"], row["line"], flush=True)
            if row["line"] != "spoken" or len(row["events"]["act/progress"]) != 1:
                raise SystemExit("Check the lamp and the recording. Leave unplayed cases open.")
            time.sleep(1)


def load(folder):
    meta = json.loads((folder / "run.json").read_text())
    items = prompts(meta["block"])
    rows = list(lamp_pair.audio.R.lines(folder / "plays.jsonl"))
    if (not meta["lamp"] or not meta["build"] or meta["prompts"] != digest(items)
            or [r["id"] for r in rows] != [p["id"] for p in items][:len(rows)]):
        raise ValueError("Unexpected run, duplicate ID or changed prompts")
    return meta, items, rows


def tokens(text, lang):
    if lang == "en":
        return lamp_pair.words(text)
    normalized = unicodedata.normalize("NFC", text.casefold())
    words = re.findall(r"[^\W_]+", normalized)
    # No word boundaries in these scripts. Keep the character comparison separate.
    return list("".join(words)) if lang in ("ja", "zh") else words


def read(pcm, lang, args):
    if args.listen:
        lamp_listen.play(pcm)
        return input("Type the words you heard, or Enter if unsure. ").strip()
    return lamp_pair.audio.R.listen(pcm, lang, args.cli, args.model)


def check(args):
    meta, items, rows = load(args.folder)
    _, _, voice, lang = BLOCKS[meta["block"]]
    if getattr(args, "compare", False) and not sys.stdout.isatty():
        raise SystemExit("Use a private terminal for the word comparison.")
    if args.listen and not (sys.stdin.isatty() and sys.stdout.isatty()
                           and input("Private terminal and headphones? Type yes. ") == "yes"):
        raise SystemExit("Listening cancelled.")
    # No script or speech identifiers go to the reader. No transcript is saved.
    clips = {}
    for key, _, pcm, timing in lamp_pair.clips(rows, args.bus):
        if pcm and any(pcm):
            clips[key] = (read(pcm, lang, args), timing)
    print(meta["block"], meta["build"], voice, lang,
          "listener" if args.listen else "reader",
          "characters" if lang in ("ja", "zh") else "words")
    matched = on_time = measured = 0
    for item in items:
        key = item["id"]
        text, timing = clips.get(key, (None, None))
        if not timing:
            print(key, "no confirmed clip")
            continue
        first, gap = timing["first_ms"], timing["largest_step_ms"]
        measured += 1
        observed = tokens(text, lang) if text and not text.lstrip().startswith(("[", "(")) else []
        target = tokens(item["text"], lang)
        errors = lamp_pair.edits(target, observed)[0] if observed else None
        if getattr(args, "compare", False) and observed:
            print(key, "script", " ".join(target))
            print(key, "read  ", " ".join(observed))
        matched += errors == 0
        on_time += errors == 0 and first <= 1000 and gap < 5
        print(key, "first_ms", first, "gap_ms", round(gap, 2), "units", len(target),
              "edits", errors if errors is not None else "?", "review" if errors != 0 else "match")
    if voice == "phonon":
        print("Check the selected local voice, journal, saved lines and listener marks separately.")
    print("measured", measured, "/10  exact", matched, "/10  exact within 1s and gap <5ms",
          on_time, "/10  diagnostic only")


def journal(args):
    """D3 measures the service request, independently of playback timing."""
    meta, items, rows = load(args.folder)
    if meta["block"] != "names" or len(rows) != 10:
        raise ValueError("Need the complete names block")
    with args.journal.open(encoding="utf-8") as source:
        requests = took.read(source)
    if len(requests) != 10:
        raise ValueError("Extra requests, fallback or missing journal")
    starts = set()
    first = []
    for item, row, request in zip(items, rows, requests):
        acts = row["events"]["act/progress"]
        if (len(acts) != 1 or acts[0]["id"] in starts or row["line"] != "spoken"
                or request["letters"] != len(item["text"]) or request["maker"] != "elevenlabs"
                or request["again"] or request["ended"] or request["to_first"] is None
                or request.get("whole") is None):
            raise ValueError("The block and journal do not identify ten complete requests")
        starts.add(acts[0]["id"])
        first.append(request["to_first"])
    print(meta["build"], "names and numbers, ElevenLabs request to first sound")
    for item, ms in zip(items, first):
        print(item["id"], ms, "ms")
    print("within", took.SOON_MS, "ms", sum(ms <= took.SOON_MS for ms in first), "/10")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(required=True)
    show = sub.add_parser("list")
    show.add_argument("block", choices=BLOCKS)
    show.set_defaults(fn=lambda a: print(json.dumps(prompts(a.block), ensure_ascii=False, indent=2)))
    play = sub.add_parser("play")
    play.add_argument("block", choices=BLOCKS)
    play.add_argument("address")
    play.add_argument("folder", type=Path)
    play.add_argument("--lamp", required=True)
    play.add_argument("--build", required=True)
    play.set_defaults(fn=run)
    timing = sub.add_parser("journal")
    timing.add_argument("folder", type=Path)
    timing.add_argument("journal", type=Path)
    timing.set_defaults(fn=journal)
    score = sub.add_parser("check")
    score.add_argument("folder", type=Path)
    score.add_argument("bus", type=Path)
    mode = score.add_mutually_exclusive_group(required=True)
    mode.add_argument("--model", type=Path)
    mode.add_argument("--listen", action="store_true")
    score.add_argument("--cli", default="whisper-cli")
    score.add_argument("--compare", action="store_true", help="show both readings privately after the last clip")
    score.set_defaults(fn=check)
    args = parser.parse_args()
    args.fn(args)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, EOFError, KeyError, TypeError, IndexError, subprocess.SubprocessError):
        raise SystemExit("Incomplete check. Verify list, run, bus capture, SDK and local reader.") from None
