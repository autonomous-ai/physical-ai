#!/usr/bin/env python3
"""empty.py [--between HH:MM:SS HH:MM:SS] LINES_OF SILERO.onnx RECORDING... : how many lines does the ear begin where nobody is?

By the older detector alone and with Silero beside it at three bars, beside how many the lamp itself began then. The older detector starts
anew each 1.5 s (`VAD_RESET_PERIOD_MS` of sonora-agc2), and whether a scrap of 0.1 s begins a line hangs on when: one and the same
recording begun 0.4 s later gave 75 lines and 85. So each is counted from four beginnings, and the middle of them and all four are printed.
A RECORDING is a folder with mic2_audio.jsonl[.gz], as for recorded.py; --between
takes only what lies between two moments, by this computer's clock. No words, no sound."""
import datetime, os, statistics, sys, tempfile
from played import clock
from recorded import laid, lines, messages

BEGINNINGS = (0, 19, 38, 57)  # in blocks of 20 ms: 0, 0.38, 0.76 and 1.14 s, over one of its rounds


def main(tool, model, *folders, between=None):
    for folder in folders:
        with tempfile.TemporaryDirectory() as room:
            begin, long = laid(folder, f"{room}/s", f"{room}/o")
            if begin is None:
                print(f"{os.path.basename(folder)}: no mic2/audio")
                continue
            sound, whose = open(f"{room}/s", "rb").read(), open(f"{room}/o").read().splitlines(True)
            first = 0
            if between:
                unix = clock(folder) / 1000
                day = datetime.datetime.fromtimestamp(unix)
                at = [datetime.datetime.combine(day.date(), datetime.time.fromisoformat(one)).timestamp() - unix for one in between]
                first, last = (max(0, int(one / 0.02)) for one in at)
                sound, whose = sound[first * 640 : last * 640], whose[first:last]
                long = len(whose) * 0.02
            ways = {"today's ear": (), "Silero at .05, the ear of 19:00": (model, "0.05"), "at .1": (model, "0.1"), "at .5": (model, "0.5")}
            found = {way: [] for way in ways}
            for skip in BEGINNINGS:
                with open(f"{room}/t", "wb") as raw, open(f"{room}/w", "w") as own:
                    raw.write(sound[skip * 640 :]), own.writelines(whose[skip:])
                for way, args in ways.items():
                    found[way].append(lines(tool, f"{room}/t", f"{room}/w", *args))
        then = {}
        for at_us, payload in messages(folder, "hearing_turn"):
            then.setdefault(payload[: payload.find(b",")], (at_us - begin) / 1e6 - first * 0.02)
        then = sum(0 <= at < long for at in then.values())
        print(f"\n{os.path.basename(folder)}: {long / 60:.1f} min; the lamp itself began {then or 'no known number of'} lines")
        for way, all_ in found.items():
            many = [len(one) for one in all_]
            short = statistics.median(sum(line[1] - line[0] < 250 for line in one) for one in all_)
            print(f"  {way:32} {statistics.median(many):6.0f} lines, {statistics.median(many) * 3600 / long:6.0f} an hour, {short:.0f} of them under 250 ms | {many}")


if __name__ == "__main__":
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    args = sys.argv[1:]
    between = args[1:3] if args[0] == "--between" else None
    main(*(args[3:] if between else args), between=between)
