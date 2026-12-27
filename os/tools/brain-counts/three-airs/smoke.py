"""Does the smoke warning come when the air says smoke, and only then? No model: twenty made traces of `air/state` through the real `pai-skills test`.

    cd os && cargo build -p pai-skills && python3 -B tools/brain-counts/three-airs/smoke.py [--program target/debug/pai-skills]

Ten are what somebody would want to be told of: toast that burns, a pan forgotten, a candle beside the lamp, paper, a smouldering cable, in clean and in dusty
air, by night, with a reading missing, right to the sensor's end. Ten only look so: cooking that builds up slowly, a haze, one puff, a duster, a match put
out, a sensor that starts high or falls out. The curves are made up from what such things do, as no real one has been recorded (skills/smoky-air/tests), so this
says that the warning does what its page says, and not that the page's numbers are the right ones. Two more are printed and not counted: what the sensor can't
tell from smoke."""
import argparse, base64, json, pathlib, shutil, subprocess, tempfile

SKILL = pathlib.Path(__file__).resolve().parents[4] / "skills/smoky-air"
WALL_MS, EVERY_S = 1_792_400_000_000, 5
# Seconds and PM2.5, joined by straight lines; None: nobody can read it. The clock, and how many warnings are right.
RIGHT = {
    "toast burns": ([(0, 9), (300, 9), (345, 260), (600, 240), (900, 60)], "08:10", 1),
    "a pan forgotten on the stove": ([(0, 14), (300, 14), (450, 420), (1200, 700)], "18:40", 1),
    "a candle blown out beside the lamp, and it goes on smoking": ([(0, 6), (300, 6), (305, 350), (420, 300), (600, 20)], "21:15", 1),
    "paper in the ashtray": ([(0, 20), (200, 20), (225, 500), (320, 180), (400, 40)], "15:00", 1),
    "a cable that smoulders": ([(0, 8), (300, 8), (470, 155), (900, 260)], "11:30", 1),
    "in air that was dusty already": ([(0, 60), (300, 60), (380, 240), (700, 220)], "13:00", 1),
    "at three in the night": ([(0, 5), (300, 5), (360, 400), (900, 380)], "03:00", 1),
    "one reading is missing just then": ([(0, 7), (300, 7), (340, 300), (344, 300), (345, None), (346, None), (350, 310), (800, 300)], "17:20", 1),
    "up to the sensor's end": ([(0, 10), (300, 10), (330, 1000), (1500, 1000)], "19:05", 1),
    "twice, an hour apart": ([(0, 9), (300, 9), (345, 260), (500, 240), (700, 12), (3900, 12), (3945, 300), (4200, 280), (4500, 10)], "12:00", 2),
}
LOOKS_SO = {
    "frying that builds up over half an hour": ([(0, 15), (300, 15), (2100, 260), (2700, 240)], "18:30", 0),
    "a hazy day": ([(0, 130), (900, 165), (1800, 140), (2700, 170), (3600, 135)], "14:00", 0),
    "one puff from a pipe": ([(0, 10), (300, 10), (305, 400), (320, 350), (330, 40), (600, 12)], "20:00", 0),
    "a duster over the desk": ([(0, 12), (300, 12), (310, 170), (325, 160), (345, 60), (600, 15)], "10:00", 0),
    "a match, put out": ([(0, 8), (300, 8), (305, 250), (325, 170), (330, 90), (400, 10)], "21:30", 0),
    "somebody cooks next door": ([(0, 10), (300, 10), (480, 105), (1200, 120)], "19:00", 0),
    "a rise that ends just under it": ([(0, 20), (300, 20), (360, 145), (1200, 148)], "16:00", 0),
    "the sensor begins in smoke that was there": ([(0, 300), (1200, 290)], "09:00", 0),
    "the sensor falls out and comes back high": ([(0, 40), (300, 40), (301, None), (700, None), (701, 200), (1200, 200)], "11:00", 0),
    "vacuuming, on and off": ([(0, 15), (300, 15), (400, 80), (500, 40), (600, 95), (700, 50), (900, 90)], "10:30", 0),
}
CANT_TELL = {
    "somebody sands a piece of wood": ([(0, 10), (300, 10), (360, 160), (1000, 150.5)], "18:10", 0),
    "a cloud of steam that the sensor takes for dust": ([(0, 10), (300, 10), (340, 280), (500, 260), (700, 12)], "07:30", 0),
}


def at(points, second):
    for (since, was), (until, now) in zip(points, points[1:]):
        if since <= second <= until:
            return None if was is None or now is None else round(was + (now - was) * (second - since) / (until - since), 1)


def message(topic, kind, second, payload, seq):
    header = {"topic": topic, "kind": "latest", "enc": "json", "type": kind, "source": "count", "boot": "0123456789abcdef", "seq": seq,
              "at_us": second * 1_000_000, "at_unix_ms": WALL_MS + second * 1_000}
    return json.dumps({"header": header, "payload_b64": base64.b64encode(json.dumps(payload).encode()).decode()})


def write(case, points, clock):
    case.mkdir(parents=True)
    kind = "pai_msgs/AirState"
    rows = [json.dumps({"topic": "air/state", "declaration": {"type": kind, "version": 1, "kind": "latest"}})]
    for seq, second in enumerate(range(0, points[-1][0] + 1, EVERY_S), 1):
        pm = at(points, second)
        scaled = lambda by: None if pm is None else round(min(pm * by, 1000.0), 1)
        rows.append(message("air/state", kind, second, {"co2_ppm": 700, "feel": "fresh", "humidity": 50.0, "temperature": 34.0, "pm1_0": scaled(0.8),
                                                         "pm2_5": pm, "pm4_0": scaled(1.05), "pm10": scaled(1.1)}, seq))
    (case / "air_state.jsonl").write_text("\n".join(rows) + "\n")
    voice = json.dumps({"topic": "voice/state", "declaration": {"type": "pai_msgs/VoiceState", "version": 1, "kind": "latest"}})
    (case / "voice_state.jsonl").write_text(voice + "\n" + message("voice/state", "pai_msgs/VoiceState", 0, {"state": "resting"}, 1) + "\n")
    # Nothing is expected, so each call is printed as one too many: counted below.
    (case / "expect.toml").write_text(f'clock = "{clock}"\nnone = true\n')


def warned(program, points, clock):
    with tempfile.TemporaryDirectory() as folder:
        skill = pathlib.Path(folder) / "smoky-air"
        shutil.copytree(SKILL, skill, ignore=shutil.ignore_patterns("tests"))
        write(skill / "tests/case", points, clock)
        came = subprocess.run([program, "test", str(skill)], capture_output=True, text=True, timeout=60)
        return came.stdout + came.stderr


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--program", default="target/debug/pai-skills")
    p.add_argument("--show", action="store_true", help="what pai-skills prints of each")
    args = p.parse_args()
    for title, cases in (("comes", RIGHT), ("stays out", LOOKS_SO), ("can't be told from smoke, not counted", CANT_TELL)):
        good = 0
        for name, (points, clock, wanted) in cases.items():
            told = warned(args.program, points, clock)
            found = told.count("The air reads like smoke")
            good += found == wanted
            print(f"{'ok ' if found == wanted else 'NO '} {name}: warned {found} time(s), {wanted} right")
            if args.show:
                print(told)
        print(f"{title}: {good} of {len(cases)}\n")


if __name__ == "__main__":
    main()
