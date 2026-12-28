#!/usr/bin/env python3
"""recorded.py LINES_OF SILERO.onnx RECORDING... : the ear with its older detector alone and with Silero beside it, over the lamp's own microphone.

LINES_OF is `cargo build --release -p pai-hear --example lines_of`; SILERO.onnx the file of models/speech/SOURCE.md, on a lamp at
/opt/pai/eyes/models; a RECORDING is a folder with mic2_audio.jsonl[.gz], and hearing_line and call_verdict beside it. Prints for each how
many lines the two open and how many of them are a scrap, and whether each line that was for the lamp then is found by both, and when it
is over. Numbers alone: no words, no sound. The rooms' sound is written to a folder of its own that goes at the end."""
import array, base64, gzip, math, json, os, statistics, subprocess, sys, tempfile

SCRAP_MS = 200  # as Reviewer 1 counted them in the empty hour of 28 Dec


def messages(folder, name):
    for path in (f"{folder}/{name}.jsonl", f"{folder}/{name}.jsonl.gz"):
        if os.path.exists(path):
            with (gzip.open if path.endswith(".gz") else open)(path, "rt") as lines:
                for line in lines:
                    message = json.loads(line)
                    if "header" in message:
                        yield message["header"]["at_us"], base64.b64decode(message["payload_b64"])
            return


def laid(folder, raw, own):
    """The sound in one piece, quiet where some is missing, and whose it is. Since when, in us."""
    begin, last, blocks = None, None, 0
    with open(raw, "wb") as sound, open(own, "w") as whose:
        for at_us, payload in messages(folder, "mic2_audio"):
            # `json+pcm`: a line that says what it is, then the sound.
            head, _, pcm = payload.partition(b"\n")
            head = json.loads(head)
            begin = at_us if begin is None else begin
            # Only where blocks are missing. The microphone's clock isn't the bus's, 0.2 s in 17 min: quiet put in for that broke sounds in two.
            for _ in range(max(0, round((at_us - last) / 20_000) - 1) if last is not None and at_us - last > 50_000 else 0):
                sound.write(bytes(640)), whose.write("no\n")
                blocks += 1
            last = at_us
            sound.write(pcm), whose.write({True: "yes\n", False: "no\n"}.get(head.get("own"), "-\n"))
            blocks += 1
    return begin, blocks * 0.02


def lines(tool, *args):
    out = subprocess.run([tool, *args], check=True, capture_output=True, text=True).stdout
    return [tuple(int(ms) for ms in line.split()) for line in out.splitlines()]


def main(tool, model, *folders):
    for folder in folders:
        with tempfile.TemporaryDirectory() as room:
            raw, own = f"{room}/s", f"{room}/o"
            begin, long = laid(folder, raw, own)
            if begin is None:
                print(f"{os.path.basename(folder)}: no mic2/audio")
                continue
            ways = {"older": lines(tool, raw, own), "at .1": lines(tool, raw, own, model, "0.1"), "at .05": lines(tool, raw, own, model, "0.05")}
            sure = [float(one) for one in subprocess.run([tool, raw, own, model, "scores"], check=True, capture_output=True, text=True).stdout.split()]
            sound = array.array("h", open(raw, "rb").read())
            whose = open(own).read().split()
        lamp = {}
        for _, payload in messages(folder, "call_verdict"):
            verdict = json.loads(payload)
            if verdict.get("settled"):
                lamp[verdict["line"]] = verdict["called"]["open"]
        said, worded = {}, 0
        for at_us, payload in messages(folder, "hearing_line"):
            line = json.loads(payload)
            if line.get("final") and line.get("words"):
                said[line["line"]] = (line["start_us"] - begin) / 1000, (at_us - begin) / 1000, len(line["words"].split())
        first = {name: found for name, found in said.items() if lamp.get(name)}
        print(f"\n{os.path.basename(folder)}: {long / 60:.1f} min; lines with words then {len(said)}, for the lamp {len(first)}")
        found = {}
        for way, all_ in ways.items():
            # Any of its lines between the beginning of that one and when its words were told, the last of them: where it was over.
            of = lambda told: next((one for one in reversed(all_) if one[1] > told[0] + 100 and one[0] < told[1]), None)
            found[way] = {name: of(at) for name, at in first.items()}
            others = [of(at) for name, at in said.items() if name not in first]
            scraps = sum(one[1] - one[0] < SCRAP_MS for one in all_)
            print(
                f"  {way:6} opens {len(all_):4}, {scraps:4} of them under {SCRAP_MS} ms, open {sum(one[2] - one[0] for one in all_) / 60_000:5.1f} min"
                f" | finds {sum(map(bool, found[way].values()))} of {len(first)} for the lamp, {sum(map(bool, others))} of {len(others)} others"
            )
        lost = {}
        for way in ("at .1", "at .05"):
            pairs = [(found["older"][n], found[way][n]) for n in first if found["older"][n] and found[way][n]]
            if pairs:
                later = sorted(new[2] - old[2] for old, new in pairs)
                print(f"  over later with {way}, ms: middle {statistics.median(later):.0f}, one in ten over {later[int(0.9 * len(later))]}, earliest {later[0]}")
            for name in first:
                if bool(found["older"][name]) != bool(found[way][name]):
                    if found["older"][name]:
                        lost.setdefault(name, []).append(way)
        # What the lines are that only the older one finds.
        spoke = [((json.loads(p)["start_us"] - begin) / 1000) for _, p in messages(folder, "speaker/played".replace("/", "_"))]
        for name, by in lost.items():
            start, _, last = found["older"][name][0], 0, found["older"][name][1]
            level = lambda a, b: 20 * math.log10(max(1, math.sqrt(sum(x * x for x in sound[int(a * 16) : int(b * 16)]) / max(1, int((b - a) * 16)))) / 32768)
            own_ = whose[int(start / 20) : int(last / 20) + 1]
            near = min((abs(start - at) for at in spoke), default=1e9)
            print(
                f"  lost by {' and '.join(by)}: {name} at {start / 1000:.1f} s, {last - start} ms of speech, {said[name][2]} words, {level(start, last):.0f} dBFS, before it {level(max(0, start - 800), max(1, start - 200)):.0f}"
                f" | Silero at most {max(sure[int(start / 10) : int(last / 10) + 5] or [0]):.2f} | the lamp's own {own_.count('yes')} of {len(own_)} | its speaker {'sounds' if near < 300 else 'silent for %.1f s' % (near / 1000) if near < 1e8 else 'not kept'}"
            )


if __name__ == "__main__":
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
