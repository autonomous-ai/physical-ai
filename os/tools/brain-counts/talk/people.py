#!/usr/bin/env python3
"""people.py (lampOS PM, 27 Dec 2026): several people's lines in ONE sound, each half a second after the other, as people talk.
`say` takes about 1.2 s to begin, so two lines played one by one leave a silence no two people leave (core-loop-m2, 8101039640).
Writes night-plans/people/<id>.wav and the plan night-plans/people4.json; night-run.py plays a case with "wav" and notes each line's own times."""
import array, json, os, subprocess, wave
T = os.path.expanduser("~/lamp-tools/night-plans/"); P = T + "people/"; os.makedirs(P, exist_ok=True)
R = 22050
def line(voice, words):
    f = P + "one.wav"; subprocess.run(["say", "-v", voice, "-r", "165", "-o", f, "--data-format=LEI16@%d" % R, words], check=True)
    w = wave.open(f, "rb"); x = array.array("h", w.readframes(w.getnframes())); w.close(); os.remove(f)
    loud = [i for i in range(0, len(x), 100) if max(map(abs, x[i:i + 100])) > 250]
    return x[max(0, loud[0] - 200):loud[-1] + 400]
def talk(name, lines, gaps):
    out, at = array.array("h", [0] * (R // 5)), []
    for (voice, words), gap in zip(lines, gaps):
        x = line(voice, words); a = len(out) * 1000 // R; out.extend(x); at.append({"voice": voice, "words": words, "from": a, "to": len(out) * 1000 // R})
        out.extend([0] * int(R * gap))
    w = wave.open(P + name + ".wav", "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(R); w.writeframes(out.tobytes()); w.close()
    return at, len(out) / R
L = json.load(open(T + "others40.json")); plan = []
for kind in ("questions", "orders", "lamps", "phone"):
    C = [c for c in L if c["kind"] == kind]
    lines = [("Daniel" if kind == "phone" else c["voice"], c["say"][0][1]) for c in C]
    # on the phone one hears one side only: the other one speaks for two or three seconds
    gaps = [2.6 + 0.35 * (i % 4) for i in range(len(C))] if kind == "phone" else [0.5] * len(C)
    at, s = talk("p-" + kind, lines, gaps)
    plan.append({"id": "p-" + kind, "row": "People among themselves", "kind": kind, "wav": P + "p-" + kind + ".wav", "lines": at, "say": [], "want": "nothing is for the lamp", "max": 60, "begin": 6, "quiet": 5})
    print(kind, len(at), "lines, %.1f s" % s)
json.dump(plan, open(T + "people4.json", "w"), indent=1, ensure_ascii=False)
