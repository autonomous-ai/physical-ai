"""child20.py RUN…: does it hear a child as well as anybody? Ten questions a child asks, each once in a voice made small and once in the same voice as it is.

    python3 -B child20.py --make FOLDER   writes the twenty sounds and `child20.json` for the player, with whole paths; half a minute
    python3 -B child20.py RUN…            the folder of the played list, with hearing/line hearing/turn call/verdict name/heard
    python3 -B child20.py --test

No child is recorded or asked, here or anywhere. The voices are this Mac's. Small: spoken slower and a little higher, then played faster by SMALLER, which lifts the pitch and all that a mouth and a throat give a voice alike.
Measured as made here, the plain ones lie at 182 to 196 Hz and the small ones at 245 to 266, about where a child of primary school age speaks. **A child also swallows endings, stops in the middle and says words of its own; that isn't in it.** So a miss here says something, and a
"held" only that the voice itself doesn't matter. Both kinds are equally loud over their spoken part.
A call is right if a line with at least half of its question's words was settled as called within 5 s of its last word (`where_it_stood.py`).
Set before any play: the small ones right in 9 of 10. Under that, and the plain ones right in 9: it's the voice, and which station held them stands beside it. Both under 9: it isn't the child, and no verdict on it.
Fewer than nine of either kind played: no verdict. Times and counts, no word of anybody's."""
import array, json, math, os, subprocess, sys, tempfile, wave

import where_it_stood as W

SMALLER, RATE, LEVEL, LEAD = 1.25, 165, -16.0, 800
VOICES = ("Samantha", "Karen", "Moira", "Tessa", "Samantha")
ASKED = ("what do cows eat for breakfast?", "why is the moon so small tonight?", "how many teeth does a shark have?", "can a penguin fly?", "what noise does a giraffe make?",
         "who was the very first dinosaur?", "how do bees make honey?", "what is the biggest animal in the sea?", "why do cats have whiskers?", "how far can a frog jump?")


def spoken(voice, words, small, folder):
    """The samples and their rate. Played at SMALLER times the rate it was made for, a sound is that much shorter and all its tones that much higher."""
    raw = os.path.join(folder, "raw.wav")
    said = f"[[pbas +2]] {words}" if small else words
    subprocess.run(["say", "-v", voice, "-r", str(round(RATE / SMALLER) if small else RATE), "--file-format=WAVE", "--data-format=LEI16@22050", "-o", raw, said], check=True)
    with wave.open(raw) as sound:
        rate, samples = sound.getframerate(), array.array("h", sound.readframes(sound.getnframes()))
    os.remove(raw)
    if small:
        reach = int((len(samples) - 1) / SMALLER)
        at = [n * SMALLER for n in range(reach)]
        samples = array.array("h", (round(samples[int(x)] + (samples[int(x) + 1] - samples[int(x)]) * (x - int(x))) for x in at))
    return samples, rate


def clip(path, voice, words, small):
    """Written as loud as every other, with a quiet beginning; from when to when somebody speaks in it, in milliseconds."""
    samples, rate = spoken(voice, words, small, os.path.dirname(path))
    step = rate // 50
    loud = [math.sqrt(sum(x * x for x in samples[n:n + step]) / step) for n in range(0, len(samples) - step, step)]
    on = [n for n, one in enumerate(loud) if one > max(loud) / 30]
    now = 20 * math.log10(math.sqrt(sum(loud[n] ** 2 for n in on) / len(on)) / 32_768)
    out = array.array("h", (max(-32_768, min(32_767, round(x * 10 ** ((LEVEL - now) / 20)))) for x in samples))
    if sum(abs(x) >= 32_767 for x in out) > len(out) // 1_000:
        raise SystemExit(f"{path}: cut off")
    with wave.open(path, "wb") as sound:
        sound.setnchannels(1), sound.setsampwidth(2), sound.setframerate(rate)
        sound.writeframes(bytes(2 * (rate * LEAD // 1_000)) + out.tobytes() + bytes(rate))
    return LEAD + on[0] * 20, LEAD + (on[-1] + 1) * 20


def make(folder):
    folder = os.path.abspath(folder)
    os.makedirs(folder, exist_ok=True)
    cases = []
    for n, asked in enumerate(ASKED):
        # Turn about, so that neither kind comes later in each pair.
        for small in ((True, False) if n % 2 else (False, True)):
            name, voice, words = f"child-{n + 1:02}-{'small' if small else 'plain'}", VOICES[n % len(VOICES)], "Hey Lamp, " + asked
            path = os.path.join(folder, name + ".wav")
            since, until = clip(path, voice, words, small)
            cases.append({"id": name, "row": "I call it, and it's there", "kind": "a child" if small else "the same voice as it is", "want": "taken and answered", "voice": voice, "wav": path, "say": [], "begin": 14, "quiet": 2,
                          "max": 30, "rest": True, "lines": [{"from": since, "to": until, "voice": voice, "words": words, "role": "person"}]})
    with open(os.path.join(folder, "child20.json"), "w") as out:
        json.dump(cases, out, indent=1)
    return cases


def verdict(calls):
    kinds = {kind: [one for one in calls if f"-{kind}" in one["case"]] for kind in ("small", "plain")}
    right = {kind: sum(one["where"] == "in time" for one in some) for kind, some in kinds.items()}
    print("| | played | right | not read | the ear | the reader | the judge | the name at 0.6 · 0.9 |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for kind, some in kinds.items():
        print(f"| {kind} | {len(some)} | {right[kind]} | " + " | ".join(str(sum(one["where"] == where for one in some)) for where in W.WHERE) + f" | {sum(one['name'] >= 0.6 for one in some)} · {sum(one['name'] >= 0.9 for one in some)} |")
    says = "NO VERDICT, too few played" if min(map(len, kinds.values())) < 9 else "HELD, for the voice" if right["small"] >= 9 else "MISSED, by the voice" if right["plain"] >= 9 else "NO VERDICT ON A CHILD: the plain ones miss as well"
    print(f"\n{says}")
    return says


def test():
    with tempfile.TemporaryDirectory() as run:
        some = make(run + "/list") if sys.platform == "darwin" else []
        for small, plain in zip([one for one in some if "small" in one["id"]], [one for one in some if "plain" in one["id"]]):
            line, other = small["lines"][0], plain["lines"][0]
            # The same words at the same pace, but for what the Mac's voice makes of it.
            assert line["words"] == other["words"] and small["voice"] == plain["voice"] and 0.75 < (line["to"] - line["from"]) / (other["to"] - other["from"]) < 1.3, (small["id"], line, other)
        some = some or [{"id": f"child-{n // 2 + 1:02}-{('plain', 'small')[n % 2]}", "lines": [{"words": "Hey Lamp, " + ASKED[n // 2]}]} for n in range(20)]
        assert len(some) == 20 and len({one["id"] for one in some}) == 20
        clock = 1_798_000_000_000
        with open(run + "/cases.jsonl", "w") as rows, open(run + "/bus.jsonl", "w") as bus:
            for n, case in enumerate(some):
                at, words = clock + n * 45_000, case["lines"][0]["words"]
                rows.write(json.dumps({"id": case["id"] + "-1", "said": [{"from": at, "to": at + 2_000, "words": words}]}) + "\n")
                for later, topic, body in ((100, "hearing/turn", {"line": f"l-{n}", "state": "speaking", "since_us": 1}), (600, "name/heard", {"score": 0.95, "ago_ms": 100}), (2_600, "hearing/turn", {"line": f"l-{n}", "state": "ended", "since_us": 2}),
                                           (3_000, "hearing/line", {"line": f"l-{n}", "words": words, "final": True}), (3_500, "call/verdict", {"line": f"l-{n}", "settled": True, "called": {"open": n != 1}})):
                    bus.write(json.dumps({"at": at + later, "t": topic, "b": body}) + "\n")
        calls = list(W.stations(run))
    assert len(calls) == 20 and sum(one["where"] == "in time" for one in calls) == 19
    assert verdict(calls) == "HELD, for the voice"
    worse = [{**one, "where": "not read"} if "small" in one["case"] and n < 6 else one for n, one in enumerate(calls)]
    assert verdict(worse) == "MISSED, by the voice"
    assert verdict([{**one, "where": "the judge"} for one in calls]).startswith("NO VERDICT ON A CHILD") and verdict(calls[:16]).startswith("NO VERDICT, too few")
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:2] == ["--make"]:
        print(len(make(sys.argv[2])), "cases")
    else:
        verdict([one for folder in sys.argv[1:] for one in W.stations(os.path.expanduser(folder.rstrip("/")))])
