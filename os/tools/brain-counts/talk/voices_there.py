"""voices_there.py PLAN.json... : are the voices of these plans on this Mac, and are they different ones? Makes no sound.

`say` takes a voice it doesn't have without a word: "Grandma (English (UK))" was Daniel to the byte, and "Tara (English (India))" was
silent (27 Dec). Such a list tests one voice under many names."""
import hashlib, json, os, subprocess, sys, tempfile

voices, wrong = sorted({case["voice"] for plan in sys.argv[1:] for case in json.load(open(plan))}), 0
seen = {}
with tempfile.TemporaryDirectory() as folder:
    for voice in voices:
        path = os.path.join(folder, "one.wav")
        subprocess.run(["say", "-v", voice, "-o", path, "--data-format=LEI16@16000", "Hey Lamp, what time is it?"], capture_output=True)
        sound = open(path, "rb").read()[4096:] if os.path.exists(path) else b""
        if os.path.exists(path):
            os.remove(path)
        same = seen.setdefault(hashlib.sha256(sound).hexdigest(), voice)
        what = "SILENT" if len(sound) < 16_000 else f"THE SAME AS {same}" if same != voice else "there"
        wrong += what != "there"
        print(f"{voice}: {what}")
print(f"{len(voices) - wrong} of {len(voices)} there and different")
sys.exit(bool(wrong))
