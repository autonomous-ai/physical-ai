"""Listen to the D22 Phonon clips flagged by lamp_pair.py, on the recording Mac only."""
import argparse
import io
from pathlib import Path
import subprocess
import sys
import wave

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import lamp_pair
from lamp_list import cases


def play(pcm):
    wav = io.BytesIO()
    with wave.open(wav, "wb") as out:
        out.setparams((1, 2, 16_000, 0, "NONE", ""))
        out.writeframes(pcm)
    subprocess.run(["/usr/bin/swift", str(HERE / "lamp_audio.swift")],
                   input=wav.getvalue(), check=True, timeout=120)


def listen(folder, bus, ids, ask, play_clip=play):
    prompts = {c["id"]: c["text"] for c in cases("core")
               if c["kind"] not in ("German", "Vietnamese")}
    if not ids or len(set(ids)) != len(ids) or set(ids) - prompts.keys():
        raise ValueError("Expected distinct English core prompt IDs")
    _, rows = lamp_pair.load_run(folder)
    chosen = {i: pcm for i, _, pcm, _ in lamp_pair.clips(rows, bus) if i in ids}
    heard = []
    for i in ids:
        if i not in chosen:
            print(f"{i} open (no confirmed clip)", file=sys.stderr)
            continue
        # Let the listener hear the recording before showing the scripted prompt.
        play_clip(chosen[i])
        while True:
            answer = ask(f'{i}  {prompts[i]}\n'
                         'Every word present [s], a word missing [m], unsure [?], Enter to replay: ').strip().lower()
            if answer in ("s", "m"):
                heard.append(f"{i}=said" if answer == "s" else f"{i}=missing")
                break
            if answer == "?":
                break
            if not answer:
                play_clip(chosen[i])
    return heard


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--phonon", type=Path, required=True)
    parser.add_argument("--phonon-bus", type=Path, required=True)
    parser.add_argument("--ids", nargs="+", required=True, help="English Phonon-only deletion IDs")
    args = parser.parse_args()
    if not sys.stdin.isatty() or not sys.stderr.isatty():
        raise SystemExit("Use a private interactive terminal with headphones.")

    def ask(question):
        print(question, end="", flush=True, file=sys.stderr)
        return input()

    if ask("Headphones on and the Phonon run selected? Type yes to listen: ").strip() != "yes":
        return
    heard = listen(args.phonon, args.phonon_bus, args.ids, ask)
    if heard:
        print("--heard", *heard)
    else:
        print("No decisions. Leave the flagged IDs open.", file=sys.stderr)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, EOFError, KeyError, TypeError, IndexError, subprocess.SubprocessError):
        raise SystemExit("No decisions returned. Check the run, bus, IDs and Mac player.") from None
