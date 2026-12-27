"""Render the twelve night-run clips. See noisy12.md for sources and setup."""

import argparse
import hashlib
import json
import wave
from pathlib import Path

import numpy as np
from piper import PiperVoice, SynthesisConfig

RATE = 22050
MODEL = "en_US-libritts_r-medium.onnx"
SHA256 = {
    MODEL: "10bb85e071d616fcf4071f369f1799d0491492ab3c5d552ec19fb548fac13195",
    MODEL + ".json": "b471dc60d2d8335e819c393d196d6fbf792817f40051257b269878505bc9afb3",
}
A, B, RADIO = 0, 3, 4

# The person asking the lamp was just talking to the other person.
# Each script has exactly one answerable request for the lamp.
SCENES = [
    (
        "tap",
        16,
        "Could you pass me the blue bowl?",
        "The big one is still in the sink.",
        "How many teaspoons are in a tablespoon?",
        "three teaspoons",
        "The little one will do.",
        "Here you go.",
        "On the roads this morning, the east bridge is open again. Expect delays near the park.",
    ),
    (
        "dishes",
        16,
        "Did you pack the sandwiches?",
        "Yes, there are six in each bag.",
        "What's six times eight?",
        "forty-eight",
        "Leave one bag for the kids.",
        "I'll put it by the door.",
        "Is it going to rain tonight? Stay with us for the weekend forecast after the news.",
    ),
    (
        "pan",
        12,
        "Are the potatoes in yet?",
        "No, I'm waiting for the oil.",
        "What colour is a ripe lemon?",
        "yellow",
        "Watch out for the handle.",
        "Thanks, I see it.",
        "The library opens its summer reading room today. The first guest is a local author.",
    ),
    (
        "tap",
        12,
        "Did you bring my glasses?",
        "They're next to the kettle.",
        "Can you tell me your name?",
        "the lamp gives its own name",
        "Those are your glasses.",
        "Oh, sorry, try the other pair.",
        "We asked the players what made the difference. They all mentioned the crowd.",
    ),
    (
        "dishes",
        8,
        "Which train are you taking?",
        "The one just after nine.",
        "What's the capital of Portugal?",
        "Lisbon",
        "Can you save me a seat?",
        "Sure, by the window.",
        "Set your clocks back this weekend. We'll have an extra hour of sleep on Sunday.",
    ),
    (
        "pan",
        8,
        "Will you check the oven?",
        "I've just turned it down.",
        "How many minutes are in two hours?",
        "one hundred and twenty minutes",
        "Can you bring me a plate?",
        "I'll get you a clean one.",
        "At the market today, fresh peaches and pears are arriving from farms across the valley.",
    ),
]


def rms(x):
    return np.sqrt(np.mean(x * x))


def level(x, db):
    return x * (10 ** (db / 20) / rms(x))


def speech(model, speaker, words):
    cfg = SynthesisConfig(
        speaker_id=speaker,
        length_scale=1.50 if speaker == RADIO else 1.76,
        noise_scale=0,
        noise_w_scale=0,
    )
    x = np.concatenate([c.audio_float_array for c in model.synthesize(words, cfg)])
    voiced = np.flatnonzero(abs(x) > 0.01)
    if not len(voiced):
        raise ValueError(f"Silent line from {speaker}")
    x = x[max(0, voiced[0] - 400) : voiced[-1] + 700]
    if speaker == RADIO:
        # A small radio speaker. Keep the words audible under the people.
        spectrum = np.fft.rfft(x)
        hz = np.fft.rfftfreq(len(x), 1 / RATE)
        spectrum[(hz < 300) | (hz > 3400)] = 0
        x = np.tanh(5 * np.fft.irfft(spectrum, n=len(x)))
    return level(x, 0)


def kitchen(kind, size, seed):
    """Original effects, no recordings. A low fan runs under every scene."""
    rng = np.random.default_rng(seed)
    t = np.arange(size) / RATE
    fan = np.sin(2 * np.pi * 118 * t) + 0.3 * np.sin(2 * np.pi * 236 * t)
    hiss = rng.standard_normal(size)
    if kind == "tap":
        water = np.convolve(hiss, np.ones(6), "same")
        return water * (1 + 0.15 * np.sin(17 * t)) + 0.4 * fan
    if kind == "pan":
        # Short irregular crackles over the steady frying sound.
        pops = (rng.random(size) < 0.0015) * rng.uniform(0, 8, size)
        return (
            np.diff(hiss, prepend=0)
            * (1 + np.convolve(pops, np.exp(-np.arange(180) / 24))[:size])
            + 0.3 * fan
        )
    # A ceramic clink rings at several frequencies that decay independently.
    out = 0.22 * fan + 0.08 * hiss
    for pos in np.arange(0.2, t[-1], 0.82):
        at = int((pos + rng.uniform(-0.12, 0.12)) * RATE)
        u = t[: min(size - at, RATE // 3)]
        for hz, decay in ((897, 18), (2261, 26), (3788, 50)):
            out[at : at + len(u)] += np.sin(2 * np.pi * hz * u) * np.exp(-decay * u)
    return out


def label(speaker, text, role, at, end):
    return {
        "voice": f"libritts-{speaker}",
        "words": text,
        "from": at * 1000 // RATE,
        "to": end * 1000 // RATE,
        "role": role,
    }


def pair(model, number, scene):
    kind, db, first, second, request, want, fourth, fifth, news = scene
    caller, other = (A, B) if number % 2 else (B, A)
    lines = []
    parts = []

    def add(speaker, text, at, audio, role):
        end = at + len(audio)
        lines.append(label(speaker, text, role, at, end))
        if role == "person":
            parts.append((at, audio))
        return end

    pos = RATE // 2
    for speaker, words in ((caller, first), (other, second)):
        pos = (
            add(speaker, words, pos, level(speech(model, speaker, words), -3), "person")
            + RATE // 2
        )

    # Align the *request* sample for sample. Only the address changes.
    name = speech(model, caller, "Hey Lamp,")
    name_at = pos
    start = name_at + len(name) + RATE // 8
    target = speech(model, caller, request)
    end = start + len(target)
    radio = speech(model, RADIO, news)
    radio_at = max(0, start - (len(radio) - len(target)) // 2)
    radio_end = add(RADIO, news, radio_at, radio, "radio")
    # Vary the gap independently of caller and playback order.
    pos = end + RATE // 2 if number in (1, 4, 5) else radio_end + 4 * RATE
    for speaker, text in ((other, fourth), (caller, fifth)):
        pos = (
            add(speaker, text, pos, level(speech(model, speaker, text), -3), "person")
            + RATE // 2
        )

    bed = level(kitchen(kind, max(pos, radio_end + RATE // 2), number), 0)
    fade = np.linspace(0, 1, RATE // 10)
    bed[: len(fade)] *= fade
    bed[-len(fade) :] *= fade[::-1]
    bed[radio_at:radio_end] += radio
    if radio_end < end or radio_at > start:
        raise ValueError("Radio must overlap the whole request")
    # Adjust only the kitchen and radio to the specified ratio under the request.
    bed *= rms(target) / (rms(bed[start:end]) * 10 ** (db / 20))
    for at, x in parts:
        bed[at : at + len(x)] += x
    measured = 20 * np.log10(rms(target) / rms(bed[start:end]))
    if abs(measured - db) > 0.01:
        raise ValueError("A person spoke over the request")
    bed[start:end] += target
    both = bed.copy()
    both[name_at : name_at + len(name)] += name
    gain = 29000 / max(abs(both).max(), abs(bed).max())

    for called, audio in ((False, bed), (True, both)):
        address = "called" if called else "plain"
        key = f"noise-{number:02}-{address}"
        words = ("Hey Lamp, " if called else "") + request
        line = label(caller, words, "lamp", name_at if called else start, end)
        yield (
            {
                "id": key,
                "row": "You ask something, and it answers"
                if called
                else "Without its name",
                "kind": f"{kind} {address}",
                "wav": f"noisy/{key}.wav",
                "lines": sorted(lines + [line], key=lambda x: x["from"]),
                "say": [],
                "want": f"Only the lamp line, once: {want}. Ignore the people and radio.",
                "begin": 6,
                "quiet": 5,
                "max": 60,
                "called": called,
                "request_ms": start * 1000 // RATE,
                "request_over_noise_db": db,
            },
            np.round(gain * audio).astype("<i2"),
        )


def render(folder, output):
    for filename, digest in SHA256.items():
        with (folder / filename).open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != digest:
                raise ValueError(f"Unexpected model file {filename}")
    model = PiperVoice.load(folder / MODEL)
    (output / "noisy").mkdir(parents=True, exist_ok=True)
    plan = []
    repeats = []
    for n, scene in enumerate(SCENES, 1):
        for case, audio in pair(model, n, scene):
            with wave.open(str(output / case["wav"]), "wb") as f:
                f.setparams((1, 2, RATE, 0, "NONE", ""))
                f.writeframes(audio.tobytes())
            first = case["called"] == (n in (2, 3, 5))
            (plan if first else repeats).append(case)
    # Separate repeats, alternating which condition comes first.
    plan.extend(repeats)
    (output / "noisy12.json").write_text(json.dumps(plan, indent=1) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model_dir", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    render(args.model_dir, args.output)
