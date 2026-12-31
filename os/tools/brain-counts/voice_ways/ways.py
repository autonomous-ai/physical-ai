#!/usr/bin/env python3
"""ways.py (Sounds, 27 Dec, written before any run): a whisper and a drowsy voice, ten times each, as pai-speak asks for them.

    BASE=https://… KEY=… VOICE=<voice id> [MODEL=eleven_v4_turbo] OUT=/some/folder python3 -B -I os/tools/brain-counts/voice_ways/ways.py

BASE ends before `/text-to-speech` (the relay's is its `/ai` with `/v1` behind). Each of twenty lines is made twice, with its direction in brackets and
without: 40 short requests, one after the other; two refusals in a row end it. The sounds stay in OUT, for somebody to hear; only numbers are printed.

What a person's voice does, and what is measured of it:
  whisper   there is no tone in it, only air: the share of its time with a pitch. Bar: under a quarter of the time, 9 of 10, and at least 0.4 less than plain
  drowsy    it takes its time: letters in a second against the same line plain. Bar: at least a tenth slower, 9 of 10; and its pitch isn't higher
  both      loud enough: the loudest tenth of a second against plain. A whisper up to 14 dB under it, drowsy up to 6
            whole: it ends in silence and not in the middle of a sound, and no step is in it as only a click has
"""
import array, json, math, os, sys, urllib.error, urllib.request, wave

RATE, LOW = 24000, 8000
WHISPER = ["I have a secret.", "Shh, they are asleep.", "Don't wake the cat.", "Come closer, I'll tell you.", "It's a surprise, don't look yet.",
           "Good night, sleep well.", "Somebody is coming.", "I think it's behind the curtain.", "Can you keep it to yourself?", "Let's be quiet now."]
DROWSY = ["Good night.", "It's late, isn't it?", "I was nearly asleep.", "Is it morning already?", "Just five more minutes.",
          "What time is it?", "I had a funny dream.", "Yes, I'm here.", "Let's go to bed.", "I'll look in the morning."]


def made(words):
    """The sound of `words`, as pai-speak's request gets it (`service.rs`, ElevenLabs)."""
    env = os.environ
    url = f"{env['BASE'].rstrip('/')}/text-to-speech/{env['VOICE']}/stream?output_format=pcm_{RATE}"
    body = json.dumps({"text": words, "model_id": env.get("MODEL", "eleven_v4_turbo"), "voice_settings": {"speed": 1.0}}).encode()
    head = {"content-type": "application/json", "xi-api-key": env["KEY"], "User-Agent": "brain-counts/1.0"}
    with urllib.request.urlopen(urllib.request.Request(url, body, head), timeout=40) as reply:
        got = reply.read()
    sound = array.array("h", got[:len(got) // 2 * 2])
    if sys.byteorder == "big":
        sound.byteswap()
    return sound


def level(part):
    return 10 * math.log10(sum(one * one for one in part) / max(1, len(part)) / 32768**2 + 1e-12)


def pitch(part):
    """The pitch of 40 ms at 8 kHz, and how sure: 1 for a pure tone, near 0 for air."""
    middle = sum(part) / len(part)
    part = [one - middle for one in part]
    whole = sum(one * one for one in part) or 1
    sure = {}
    for lag in range(LOW // 450, LOW // 90):
        both = sum(a * b for a, b in zip(part, part[lag:]))
        sure[lag] = both / whole * len(part) / (len(part) - lag)
    most = max(sure.values())
    if most <= 0:
        return 0, 0
    # Twice a period fits as well as one: the shortest that does, at its own top.
    lag = min(lag for lag, one in sure.items() if one > 0.9 * most)
    while sure.get(lag + 1, 0) > sure[lag]:
        lag += 1
    return LOW / lag, most


def measured(sound, letters):
    tenth = RATE // 10
    loud = [level(sound[at:at + tenth]) for at in range(0, len(sound) - tenth, tenth // 2)]
    top = max(loud)
    heard = [n for n, one in enumerate(loud) if one > top - 30]
    begin, end = heard[0] * tenth // 2, min(len(sound), heard[-1] * tenth // 2 + tenth)
    low = [sum(sound[at:at + 3]) / 3 for at in range(begin, end - 3, 3)]
    tones = []
    for at in range(0, len(low) - 320, 160):
        part = low[at:at + 320]
        if level(part) > top - 25:
            tones.append(pitch(part))
    sung = sorted(hertz for hertz, sure in tones if sure > 0.6)
    # A click: one step that is far more than what is around it.
    steps = [abs(b - a) for a, b in zip(sound, sound[1:])]
    clicks = sum(step > 3000 and step > 12 * (sum(steps[max(0, n - 60):n]) + sum(steps[n + 1:n + 61]) + 1) / 120 for n, step in enumerate(steps))
    return {"s": (end - begin) / RATE, "letters_s": letters * RATE / (end - begin), "loudest": top, "tone": len(sung) / max(1, len(tones)),
            "pitch": sung[len(sung) // 2] if sung else None, "clicks": clicks, "ends": level(sound[-RATE // 50:]) - top}


def judged(way, with_it, plain):
    """What is right in one line of `way`, by name."""
    whole = with_it["ends"] < -20 and not with_it["clicks"]
    less = plain["loudest"] - with_it["loudest"]
    if way == "whispers":
        return {"way": with_it["tone"] < 0.25 and plain["tone"] - with_it["tone"] >= 0.4, "loud": less <= 14, "whole": whole}
    slower = with_it["letters_s"] <= 0.9 * plain["letters_s"]
    higher = with_it["pitch"] and plain["pitch"] and with_it["pitch"] > 1.06 * plain["pitch"]
    return {"way": slower and not higher, "loud": less <= 6, "whole": whole}


def main():
    out, bad, rows = os.environ["OUT"], 0, {}
    os.makedirs(out, mode=0o700, exist_ok=True)
    for way, lines in (("whispers", WHISPER), ("sleepy", DROWSY)):
        for n, line in enumerate(lines):
            two = []
            for kind, words in (("plain", line), (way, f"[{way}] {line}")):
                try:
                    sound = made(words)
                except (OSError, KeyError) as why:
                    print("left out:", way, n, kind, getattr(why, "code", type(why).__name__))
                    bad += 1
                    if bad == 2:
                        sys.exit("two in a row: it ends here")
                    continue
                bad = 0
                with wave.open(os.path.join(out, f"{way}-{n}-{kind}.wav"), "wb") as file:
                    file.setparams((1, 2, RATE, 0, "NONE", ""))
                    file.writeframes(sound.tobytes())
                two.append(measured(sound, sum(one.isalpha() for one in line)))
            if len(two) == 2:
                rows.setdefault(way, []).append((n, *two, judged(way, two[1], two[0])))
    for way, found in rows.items():
        right = {name: sum(row[3][name] for row in found) for name in ("way", "loud", "whole")}
        print(f"ROW | {way:8} | of {len(found)}: sounds so {right['way']}, loud enough {right['loud']}, whole {right['whole']}")
        for n, plain, with_it, ok in found:
            show = lambda one: f"{one['s']:.2f} s, {one['letters_s']:.0f} letters/s, tone {one['tone']:.2f}, {one['pitch'] or 0:.0f} Hz, {one['loudest']:.0f} dB, clicks {one['clicks']}, end {one['ends']:.0f} dB"
            print(f"   {way} {n}: {' '.join(name for name, yes in ok.items() if not yes) or 'ok'} | {show(with_it)} | plain {show(plain)}")


if __name__ == "__main__":
    main()
