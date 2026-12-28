#!/usr/bin/env python3
"""blip_kind.py CASES.jsonl[.gz] RECORDING... : what is a line that the lamp's own voice begins, by its sound? `blip_kind.py --test`

The lines come from the record itself (`hearing/turn`), so it says what the ear of that build did. For each that begins while the speaker
sounds (`speaker/played`) with no clip of CASES played: how long and how loud, whose sound `pai-sound` said it was in each 20 ms around it
(y its own, n somebody's, - not known), how much of a voice it is (how well it repeats itself at a voice's pitch, 0 to 100: a held vowel
90, a noise under 40), and whether something was missing there: blocks of the microphone, pieces of what was played. Then the same for the
lines the clips began. A folder needs mic2_audio, speaker_played and hearing_turn, each .jsonl or .gz. No model, no tool, no words.

What it is for. A voice with "y" right before and behind: the canceller let its own voice through for a moment, and pai-sound didn't see it.
A noise: something in the room or in the lamp. Something missing: the way the sound comes. Each is mended in another place."""
import array, base64, gzip, json, math, os, sys, tempfile

RATE, BLOCK = 16_000, 320


def messages(folder, name):
    path = next((p for p in (f"{folder}/{name}.jsonl", f"{folder}/{name}.jsonl.gz") if os.path.exists(p)), None)
    if path is None:
        sys.exit(f"{os.path.basename(folder)}: no {name}")
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as stream:
        for line in stream:
            one = json.loads(line)
            if "header" in one:
                yield one["header"], base64.b64decode(one["payload_b64"])


def level(sound):
    return 20 * math.log10(max(1.0, math.sqrt(sum(x * x for x in sound) / max(1, len(sound)))) / 32_768)


def voiced(sound):
    """How well the loudest 40 ms repeat themselves at a pitch of 70 to 400 Hz, 0 to 100, and that pitch."""
    long = 640
    if len(sound) < long * 2:
        return 0, 0
    at = max(range(0, len(sound) - long * 2 + 1, 160), key=lambda a: sum(x * x for x in sound[a : a + long]))
    # A quarter of the rate, so that this stays quick: what a pitch needs is far under 2 kHz.
    low = [sum(sound[k : k + 4]) / 4 for k in range(at, at + long * 2, 4)]
    half, best = long // 4, (0, 0)
    first = low[:half]
    power = sum(x * x for x in first)
    for lag in range(10, 58):
        other = low[lag : lag + half]
        same = sum(a * b for a, b in zip(first, other)) / (math.sqrt(power * sum(x * x for x in other)) + 1e-9)
        best = max(best, (round(100 * same), round(RATE / 4 / lag)))
    return best


def told(folder, clips):
    stamps, unix, own, begins, lost, sound = [], [], [], [], [], array.array("h")
    last = None
    for header, body in messages(folder, "mic2_audio"):
        end = body.index(b"\n")
        said = json.loads(body[:end])
        lost.append(0 if last is None else said["sequence"] - last - 1)
        last = said["sequence"]
        stamps.append(header["at_us"]), unix.append(header["at_unix_ms"])
        own.append({True: "y", False: "n"}.get(said.get("own"), "-"))
        sound.frombytes(body[end + 1 :][: BLOCK * 2])
    if not stamps:
        sys.exit(f"{os.path.basename(folder)}: mic2/audio is empty")
    pieces = [json.loads(body) for _, body in messages(folder, "speaker_played")]
    pieces = [p for p in pieces if "start_us" in p]
    lines = {}
    for header, body in messages(folder, "hearing_turn"):
        turn = json.loads(body)
        if turn.get("state") == "speaking":
            lines.setdefault((turn["line"], turn["since_us"]), None)
        else:
            for key in lines:
                if key[0] == turn.get("line") and lines[key] is None:
                    lines[key] = turn.get("since_us", header["at_us"])
    import bisect
    out = []
    for (_, since), until in lines.items():
        at = bisect.bisect_left(stamps, since)
        if at < 10 or at + 20 > len(stamps):
            continue
        near = [p for p in pieces if p["start_us"] < since + 200_000 and p["end_us"] > since - 300_000]
        if not any(p.get("level", 0) > 0.03 for p in near):
            continue
        clip = any(a - 300 <= unix[at] <= b + 1_200 for a, b in clips)
        long = max(60, ((until or since + 500_000) - since) // 1_000)
        to = min(len(stamps), at + 1 + min(long, 1_000) // 20)
        piece = sound[(at - 2) * BLOCK : (to + 1) * BLOCK]
        gaps = sum(q["start_us"] - p["end_us"] > 5_000 and p.get("ended") is None for p, q in zip(near, near[1:]))
        out.append(dict(clip=clip, ms=long, at_unix_ms=unix[at], own="".join(own[at - 6 : at + 10]), level=level(piece), before=level(sound[(at - 25) * BLOCK : (at - 5) * BLOCK]),
                        voice=voiced(piece), lost=sum(lost[at - 5 : to + 1]), gaps=gaps, since=round(sum(p["end_us"] - p["start_us"] for p in near) / 1_000)))
    return out, len(stamps)


def show(name, found, blocks):
    print(f"\n{name}: {blocks / 3_000:.1f} min of microphone")
    for what, clip in (("its own voice, nothing played", False), ("a clip over its voice", True)):
        mine = [one for one in found if one["clip"] == clip]
        print(f"  {what}: {len(mine)} lines, {sum(one['ms'] < 250 for one in mine)} of them under 0.25 s")
        print(f"    a voice by its sound (70 and more) {sum(one['voice'][0] >= 70 for one in mine)}, a noise (under 40) {sum(one['voice'][0] < 40 for one in mine)};"
              f" its own both right before and right behind {sum('y' in one['own'][:6] and 'y' in one['own'][7:] for one in mine)};"
              f" blocks missing at {sum(one['lost'] > 0 for one in mine)}, a gap in what was played at {sum(one['gaps'] > 0 for one in mine)}")
        if not clip:
            for one in mine:
                print(f"    {one['at_unix_ms']}  {one['ms']:5} ms  {one['own'][:6]}|{one['own'][6:]}  {one['level']:4.0f} dBFS, before it {one['before']:4.0f}  voice {one['voice'][0]:3} at {one['voice'][1]:3} Hz"
                      f"  missing {one['lost']}, gaps {one['gaps']}")


def test():
    def put(folder, name, rows):
        with open(f"{folder}/{name}.jsonl", "w") as file:
            file.write(json.dumps(dict(topic=name, declaration={})) + "\n")
            for at, body in rows:
                file.write(json.dumps(dict(header=dict(at_us=at, at_unix_ms=1_000_000 + at // 1_000), payload_b64=base64.b64encode(body).decode())) + "\n")
    noise = 1
    def block(n):
        nonlocal noise
        out = array.array("h")
        for k in range(BLOCK):
            t = n * BLOCK + k
            noise = noise * 1_103_515_245 + 12_345 & 0x7FFFFFFF
            hiss = noise / 0x7FFFFFFF - 0.5
            out.append(int(9_000 * (math.sin(t * 2 * math.pi * 200 / RATE) + math.sin(t * 2 * math.pi * 600 / RATE) / 2) if 100 <= n < 106 else 16_000 * hiss if 200 <= n < 206 else 60 * hiss))
        return out.tobytes()
    with tempfile.TemporaryDirectory() as folder:
        own = lambda n: False if 100 <= n < 104 or 200 <= n < 230 else True
        # One block is missing in the second.
        put(folder, "mic2_audio", [(n * 20_000, json.dumps(dict(sequence=n, own=own(n))).encode() + b"\n" + block(n)) for n in range(400) if n != 203])
        put(folder, "speaker_played", [(n * 20_000, json.dumps(dict(start_us=n * 20_000, end_us=n * 20_000 + 20_000, level=0.5)).encode()) for n in range(320) if n not in (201, 202)])
        turn = lambda line, state, at: (at, json.dumps(dict(line=line, state=state, since_us=at)).encode())
        put(folder, "hearing_turn", [turn("a", "speaking", 2_000_000), turn("a", "pause", 2_120_000), turn("b", "speaking", 4_000_000), turn("b", "pause", 4_120_000),
                                     turn("c", "speaking", 6_000_000), turn("c", "pause", 6_300_000), turn("d", "speaking", 7_400_000)])
        found, blocks = told(folder, [(1_005_900, 1_006_500)])
    a, b, c = found
    assert (a["clip"], b["clip"], c["clip"]) == (False, False, True), found
    assert a["voice"][0] > 90 and a["voice"][1] == 200 and b["voice"][0] < 40, (a, b)
    assert a["own"].startswith("yyyyyynnnnyy") and (a["lost"], a["gaps"]) == (0, 0) and (b["lost"], b["gaps"]) == (1, 1), (a, b)
    # The fourth began when the lamp had been silent for a second.
    show("made up", found, blocks)
    print("OK")


def main(cases, *folders):
    with (gzip.open if cases.endswith(".gz") else open)(cases, "rt") as stream:
        clips = [(c["from"], c["to"]) for line in stream for c in json.loads(line).get("said") or [] if c.get("from") and c.get("to")]
    for folder in folders:
        show(os.path.basename(folder.rstrip("/")), *told(folder, clips))


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(*sys.argv[1:]) if len(sys.argv) > 2 else sys.exit(__doc__)
