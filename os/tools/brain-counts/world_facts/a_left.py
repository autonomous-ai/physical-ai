#!/usr/bin/env python3
"""Two `pai-world`s over the same hours: when does each of them say that everybody has left? For the one that doesn't count the time in which the lamp looked elsewhere.

    cargo build --release --locked -p pai-world     (from os/, once at each head)
    python3 -B -I a_left.py TODAY NEW --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...
    python3 -B -I a_left.py --test TODAY

For each `left` that TODAY tells, by its number: how many seconds later NEW tells it, or that somebody came before it did, with how long after the last sign that was; **told by TODAY and never left by NEW is
what the mend is for, as long as they sat there.** And the price, over the whole stretch: how long NEW has somebody at the lamp where TODAY has nobody, in all and the longest at a time, since a person who has really gone
stays "here" for as long as the lamp looks elsewhere. Whether somebody sat there no script can say. What is written meanwhile lies in a folder of this user's and is gone at the end. Numbers alone, no clock times.
"""
import argparse, importlib.util, json, pathlib, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("world_says", HERE / "world_says.py")
says = importlib.util.module_from_spec(spec)
spec.loader.exec_module(says)


def said(program, names, ends):
    """[(when, "left" or "arrived", when the last sign was)], [(when, somebody is here)]."""
    events, here = [], []
    with tempfile.TemporaryDirectory(prefix="a-left-") as folder:
        out = pathlib.Path(folder) / "out.jsonl"
        says.write(program, names, ends, out, False)
        with open(out) as lines:
            for line in lines:
                one = json.loads(line)
                if one["t"] == "world/events" and one["b"].get("kind") in ("left", "arrived"):
                    since = one["b"].get("since_us") or one["b"]["at_us"]
                    events.append((one["at"], one["b"]["kind"], one["at"] - (one["b"]["at_us"] - since) / 1000))
                elif one["t"] == "world/state" and one["b"].get("here"):
                    here.append((one["at"], one["b"]["here"]["someone"]))
    return events, here


def longer(today, new, end):
    """The stretches in which `new` has somebody and `today` nobody, in seconds."""
    points = sorted([(at, 0, someone) for at, someone in today] + [(at, 1, someone) for at, someone in new])
    now, since, out = [None, None], None, []
    for at, which, someone in points:
        now[which] = someone
        if now == [False, True]:
            since = at if since is None else since
        elif since is not None:
            out.append((at - since) / 1000)
            since = None
    # The two say the same thing within a second or two of each other.
    return [one for one in out + ([(end - since) / 1000] if since is not None else []) if one > 3]


def tell(today, new, end):
    (events, here), (others, there) = today, new
    out = ["| told as left today | s after the last sign | the new one tells it, s later | or somebody came first, s after the last sign |", "|---|---:|---:|---:|"]
    never = 0
    lefts = [one for one in events if one[1] == "left"]
    for number, (at, _, sign) in enumerate(lefts, 1):
        # Until somebody is told to come for today's world.
        back = next((when for when, kind, _ in events if kind == "arrived" and when > at), end)
        same = next((when for when, kind, _ in others if kind == "left" and at - 5_000 <= when <= back), None)
        never += same is None
        came = f"{(back - sign) / 1000:.0f}" if back < end else "nobody by the end"
        out.append(f"| no. {number} | {(at - sign) / 1000:.0f} | " + (f"{(same - at) / 1000:.0f} | – |" if same is not None else f"**never** | {came} |"))
    more = longer(here, there, end)
    lefts_new = sum(kind == "left" for _, kind, _ in others)
    return "\n".join(out + ["", f"Told {len(lefts)} times today, {lefts_new} by the new one; {never} of today's never.", f"Somebody is here for the new one and nobody for today's: {sum(more):.0f} s in all, {len(more)} times, the longest {max(more, default=0):.0f} s"])


def test(program):
    t0 = 1_798_000_000_000
    s = lambda n: t0 + n * 1000
    today = ([(s(0), "arrived", s(0)), (s(100), "left", s(20)), (s(110), "arrived", s(110)), (s(300), "left", s(220)), (s(500), "arrived", s(500))], [(s(0), True), (s(100), False), (s(110), True), (s(300), False), (s(500), True)])
    new = ([(s(0), "arrived", s(0)), (s(340), "left", s(220)), (s(500), "arrived", s(500))], [(s(0), True), (s(340), False), (s(500), True)])
    told = tell(today, new, s(600))
    assert "| no. 1 | 80 | **never** | 90 |" in told and "| no. 2 | 80 | 40 | – |" in told, told
    assert "Told 2 times today, 1 by the new one; 1 of today's never." in told and "50 s in all, 2 times, the longest 40 s" in told, told
    assert longer([(s(0), False)], [(s(0), True)], s(9)) == [9.0]
    # The program itself: somebody at the left edge, and the base turns to the right as they are lost.
    face = {"id": "f1", "xmin": 0.02, "ymin": 0.1, "xmax": 0.1, "ymax": 0.4, "confidence": 0.9, "facing": True}
    rows = []
    for second in range(300):
        now, there = s(second), second < 60
        posture = {"stand": "standing", "share": 100, "aim": {"yaw_rad": 0.0 if second < 60 else 0.4, "pitch_rad": 0.0}, "moving": False, "at_us": 1 + second * 1_000_000}
        rows += [{"at": now, "t": "body/posture", "b": posture}, {"at": now + 1, "t": "humans/faces/tracked", "b": {"faces": [face] if there else []}},
                 {"at": now + 2, "t": "room/presence", "b": {"someone": second < 80, "someone_now": there, "nobody_s": 0 if second < 80 else second - 60}}]
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "bus.jsonl"
        file.write_text("".join(json.dumps(row) + "\n" for row in rows))
        events, here = said(program, [str(file)], (None, None))
        kinds = [kind for _, kind, _ in events]
        assert here and kinds.count("left") <= 1, events
        print("ok; this program tells it" if "left" in kinds else "ok; this program doesn't tell it, as the lamp looks elsewhere")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("today")
    given.add_argument("new", nargs="?")
    given.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        given.add_argument(name, dest=name.strip("-") + "_")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test(given.today)
    if not (given.new and given.files and given.day_ and given.from_ and given.to_):
        sys.exit("TODAY, NEW, --day, --from, --to and FILE, please")
    ends = tuple(says.datetime.datetime.strptime(f"{given.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=says.ICT).timestamp() * 1000 for text in (given.from_, given.to_))
    print(tell(said(given.today, given.files, ends), said(given.new, given.files, ends), ends[1]))


if __name__ == "__main__":
    main()
