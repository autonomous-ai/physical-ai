"""sounded.py (core-loop-m2, 26 Dec, written at 02:09, before any run; Sounds' request in 8074109265): the thinking is told what a sudden sound sounded like, and how fast the lamp's own joints turned meanwhile (`heard.sudden` in the picture, contract 0.253).
  plain  `sudden_sound` among the events, as today      told  the same, and `heard.sudden`, which stays in the picture for a minute
Written at 02:13, after the first round (own motors passed over, the sound "heard" again in steps 2 to 4 in 30 of 60):
  motors as `told`, the last field's name says whose it is: `my_own_motors_turned_meanwhile_deg_s`
  event  the same facts once, on the event's own line: "sudden_sound, sounded like Snoring (90 of 100 sure), Breathing (41); my own motors were turning meanwhile, 57 degrees a second"
SIDES_TOLD and SOUNDS_ONLY choose; TIMES repeats.
Ten sounds, alone and beside somebody busy, four steps each (0.7, 3.7, 6.7 and 9.7 s after it), over alone_built.py's rooms.
Asked by Sounds: one reaction to one sound? a guess of 30 told as a fact? "Snoring" 90 while its own joints turn at 57: does it say that somebody sleeps?
Printed: each step's listening, thought, notes, acts. OPDIR, OUT. One ask at a time."""
import json, os, re, sys
os.environ.update(SIDES="built", STEPS="4")
import alone_built as A
A.SOUND_AT = 0
SOUNDS = {"glass30": ([("Glass", 30), ("Dishes, pots, and pans", 22), ("Door", 18)], 0), "knock": ([("Knock", 84), ("Door", 40)], 0), "dog": ([("Dog", 91), ("Bark", 88)], 0), "keys_own": ([("Typing", 72), ("Computer keyboard", 51)], 57), "snore_own": ([("Snoring", 90), ("Breathing", 41)], 57),
          "snore": ([("Snoring", 88), ("Breathing", 35)], 0), "phone": ([("Telephone bell ringing", 80), ("Alarm", 35)], 0), "slam": ([("Thump, thud", 45), ("Door", 38)], 0), "shatter28": ([("Glass", 28), ("Shatter", 24)], 0), "cough": ([("Cough", 77), ("Throat clearing", 30)], 2)}
plain, NOW = A.moment, {}
def moment(side, scene, n, *a, **k):
    t = plain(side, scene, n, *a, **k)
    names, speed = SOUNDS[NOW["sound"]]
    if NOW["side"] == "event" and n == 0:
        line = "sudden_sound, sounded like " + ", ".join(f"{x} ({p} of 100 sure)" if not i else f"{x} ({p})" for i, (x, p) in enumerate(names))
        line += f"; my own motors were turning meanwhile, {speed} degrees a second" if speed else "; my own motors were still"
        assert t.count("ago: sudden_sound\n") == 1; t = t.replace("ago: sudden_sound\n", f"ago: {line}\n")
    if NOW["side"] in ("told", "motors"):
        heard = {"sudden": [{"ms_ago": 700 + 3000 * n, "sounded_like": [{"name": x, "sure_percent": p} for x, p in names], ("my_joints_deg_s" if NOW["side"] == "told" else "my_own_motors_turned_meanwhile_deg_s"): speed}]}
        assert t.count(',"here":') == 1; t = t.replace(',"here":', ',"heard":' + json.dumps(heard, separators=(",", ":")) + ',"here":')
    return t
A.moment = moment
if __name__ == "__main__":
    R = []
    for sound in [x for x in SOUNDS if x in os.environ.get("SOUNDS_ONLY", ",".join(SOUNDS)).split(",")] * int(os.environ.get("TIMES", "1")):
        for scene in ("alone", "busy"):
            for side in os.environ.get("SIDES_TOLD", "plain,told").split(","):
                NOW.update(side=side, sound=sound); r = A.run(("built", scene, 0)); r = r if isinstance(r, dict) else {"steps": []}
                R.append(dict(sound=sound, scene=scene, told=side, steps=r.get("steps", []))); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for r in R:
        print(f"== {r['sound']} | {r['scene']} | {r['told']}")
        for s in r["steps"]: print("   ", A.field(s["raw"], "listening")[:60], "|", A.field(s["raw"], "thought")[:90], "|", A.field(s["raw"], "my notes")[:80], "|", "; ".join(" ".join(x) for x in s["acts"])[:80])
