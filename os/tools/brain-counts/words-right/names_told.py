"""Does the good reader write names right once it is told them, and does the lamp's own name pay for it? (#13080, the PM on "Da Nang", 29 Dec 2026)

  names_told.py FOLDER          writes the set: FOLDER/*.wav, manifest.tsv, terms16.txt, terms40.txt. `say` alone, no sound is played, all of it invented.

Then `stt_arm_deepgram.py` of os/tools/brain-v3-bench three times over FOLDER, `--keyterm Lamp --keyterm "Hey Lamp"` each time, and behind them nothing, each line of
terms16.txt, each line of terms40.txt; and at last

  names_told.py FOLDER none.tsv with16.tsv with40.tsv          the table: names, the lamp's own name, names nobody said, all other words

26 Dec: with the names of its 44 acts beside them "Hey Lamp" was written in 1 of 11, without in 7. That is what names may cost.
"""
import csv, os, random, subprocess, sys, tempfile, wave
import audioop  # python3.12 at the most

RATE = 16_000
VOICES = ["Samantha", "Daniel", "Karen", "Moira", "Rishi", "Tessa"]
# Sixteen that are asked for, and twenty-four more that somebody's life has besides.
SAID = {"Da Nang": ["what is the weather like in Da Nang", "when is the next train to Da Nang"], "Ha Long Bay": ["how far is it to Ha Long Bay", "is Ha Long Bay nice in winter"],
        "Hoi An": ["find me a hotel in Hoi An", "we went to Hoi An last spring"], "Vung Tau": ["is it going to rain in Vung Tau", "the bus to Vung Tau was late"],
        "Thao Dien": ["is there a pharmacy in Thao Dien", "she lives in Thao Dien now"], "Thu Duc": ["how long does it take to Thu Duc", "the office in Thu Duc is closed"],
        "Bundesliga": ["who is leading the Bundesliga", "when does the Bundesliga start again"], "ether": ["what is the price of ether today", "did ether go up this week"],
        "Minh Anh": ["remind me to call Minh Anh", "Minh Anh is coming at six"], "Quang": ["tell me when Quang is here", "Quang has the keys"],
        "Siobhan": ["what did Siobhan say about Friday", "Siobhan likes the green one"], "Joaquin": ["when is the birthday of Joaquin", "Joaquin is at the dentist"],
        "Zalo": ["how do I send a file on Zalo", "she wrote to me on Zalo"], "Celtics": ["when do the Celtics play", "the Celtics lost again"],
        "Phu Quoc": ["what is the weather in Phu Quoc", "they flew to Phu Quoc"], "Kaltura": ["what is Kaltura used for", "the video is on Kaltura"]}
BESIDE = ["Nha Trang", "Can Tho", "Sa Pa", "Hue", "Ben Thanh", "Binh Thanh", "Thuy", "Tuan", "Linh", "Bao", "Aoife", "Niamh", "Xavier", "Ngoc", "Lampard", "Champlain", "Notion", "Figma",
          "Grab", "Eredivisie", "Haaland", "Tottenham", "Solana", "Hanoi"]
PLAIN = ["what time is it", "turn the light down a little", "how are you today", "what is seventeen times four", "tell me a story", "play something calm", "I had a long day by the bay",
         "either one is fine", "hand me the lamp over there", "the dining room is cold", "I'll call you when I am home", "that was a long way to go"]


def said(voice, words):
    with tempfile.TemporaryDirectory() as folder:
        file = os.path.join(folder, "one.wav")
        subprocess.run(["say", "-v", voice, "--file-format=WAVE", f"--data-format=LEI16@{RATE}", "-o", file, words], check=True)
        with wave.open(file) as sound:
            return sound.readframes(sound.getnframes())


def in_a_room(sound, chance):
    """300 ms of the room before it and a second behind, 15 dB under the voice."""
    sound = bytes(RATE * 3 // 5) + sound + bytes(RATE * 2)
    low, noise = 0.0, bytearray()
    for _ in range(len(sound) // 2):
        low = 0.9 * low + chance.gauss(0, 1)
        noise += int(max(-32768, min(32767, low * 1000))).to_bytes(2, "little", signed=True)
    voice = audioop.mul(sound, 2, 3000 / audioop.rms(sound, 2))
    return audioop.add(voice, audioop.mul(bytes(noise), 2, 3000 * 10 ** (-15 / 20) / audioop.rms(bytes(noise), 2)), 2)


def make(folder):
    chance = random.Random(29)
    lines = [("name", name, f"{call}{text}") for name, texts in SAID.items() for call, text in (("Hey Lamp, ", texts[0]), ("", texts[1]))]
    lines += [("plain", "", f"{call}{text}") for text in PLAIN for call in ("Hey Lamp, ", "")] + [("bare", "", "Hey Lamp")] * len(VOICES)
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "manifest.tsv"), "w", encoding="utf-8", newline="") as out:
        rows = csv.writer(out, delimiter="\t", lineterminator="\n")
        rows.writerow(["file", "voice", "kind", "text", "speech_end_s"])
        for n, (kind, _, text) in enumerate(lines):
            voice, file = VOICES[(n + n // len(VOICES)) % len(VOICES)] if kind != "bare" else VOICES[n % len(VOICES)], f"{kind}-{n:02}.wav"
            sound = said(voice, text)
            with wave.open(os.path.join(folder, file), "wb") as wav:
                wav.setnchannels(1), wav.setsampwidth(2), wav.setframerate(RATE)
                wav.writeframes(in_a_room(sound, chance))
            rows.writerow([file, voice, kind, text, f"{0.3 + len(sound) / 2 / RATE:.3f}"])
    for many, terms in ((16, list(SAID)), (40, list(SAID) + BESIDE)):
        with open(os.path.join(folder, f"terms{many}.txt"), "w", encoding="utf-8") as out:
            out.write("\n".join(terms) + "\n")
    print(len(lines), "lines")


def table(folder, runs):
    from words_right import CALL, judge, plain
    with open(os.path.join(folder, "manifest.tsv"), encoding="utf-8") as file:
        lines = list(csv.DictReader(file, delimiter="\t"))
    names = [plain(name) for name in list(SAID) + BESIDE]
    has = lambda words, name: any(words[k:k + len(name)] == name for k in range(len(words)))
    print("| | names written, of the lines that have one | the lamp's name, of the calls | a name nobody said | every other word right |\n|---|---:|---:|---:|---:|")
    for run in runs:
        with open(run, encoding="utf-8") as file:
            heard = {row["file"]: row["hyp"] for row in csv.DictReader(file, delimiter="\t")}
        if missing := [line["file"] for line in lines if line["file"] not in heard]:
            raise SystemExit(f"{run} lacks {len(missing)} of the {len(lines)} lines: it proves nothing")
        got = [(line, plain(line["text"]), plain(heard[line["file"]])) for line in lines]
        want = [(name, words) for _, text, words in got for name in names if has(text, name)]
        calls = [words for line, _, words in got if CALL.match(line["text"])]
        false = sum(any(has(words, name) and not has(text, name) for name in names) for _, text, words in got)
        others = [judge(heard[line["file"]], line["text"])[0] == "right" for line, _, _ in got if line["kind"] == "plain"]
        print(f"| {os.path.basename(run)} | {sum(has(words, name) for name, words in want)} of {len(want)} | {sum('lamp' in words[:4] for words in calls)} of {len(calls)} | {false} | {sum(others)} of {len(others)} |")


if __name__ == "__main__":
    make(sys.argv[1]) if len(sys.argv) == 2 else table(sys.argv[1], sys.argv[2:])
