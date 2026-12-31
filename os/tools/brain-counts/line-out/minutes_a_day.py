#!/usr/bin/env python3
"""A home in a language that the room's reader can't read has every line read by Nova. How many minutes of sound a day is that (laptop team, #13331, 8242850975, 3)?

    python3 -B -I minutes_a_day.py BUS ...      no model, no word printed
    python3 -B -I minutes_a_day.py --test

Topics: hearing/line. Counted by the first final message of each line: from its first speech to its last (`sound.for_ms`), with the 0.3 s before it and 0.6 s of quiet behind it that go along at least. By who heard it: Nova's go there today already, Parakeet's would come on top.
A line Nova hears live goes there twice, once asked at its pauses and once in one piece (`talk.rs`): so what is sent is twice the minutes. A line opened by a noise counts like any other: it's sent all the same."""
import collections, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them


def minutes(bus):
    seen, out, times = set(), collections.defaultdict(lambda: [0, 0.0]), []
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        if topic != "hearing/line":
            continue
        times.append(at)
        sound = body.get("sound") or {}
        if body.get("final") and body["line"] not in seen and sound.get("for_ms") is not None:
            seen.add(body["line"])
            its = out[sound.get("heard_by") or "not told"]
            its[0] += 1
            its[1] += (sound["for_ms"] + 900) / 60_000
    return out, (times[-1] - times[0]) / 3_600_000 if times else 0


def report(out, hours, say=print):
    if not out:
        return say("no line: NOT COUNTED")
    say(f"{hours:.1f} h from the first line to the last\n\n| heard by | lines | minutes of sound |\n|---|---:|---:|")
    for name in sorted(out):
        say(f"| {name} | {out[name][0]} | {out[name][1]:.0f} |")
    every, nova = sum(its[1] for its in out.values()), out["nova"][1] if "nova" in out else 0
    say(f"\nto Nova today {nova:.0f} min, all by Nova {every:.0f} min; sent, as each live line goes twice: {2 * nova:.0f} and {2 * every:.0f}")


def test():
    line = lambda at, name, by, ms: (at, "hearing/line", {"line": name, "final": True, "words": "a secret", "sound": {"for_ms": ms, "heard_by": by}})
    out, hours = minutes([line(0, "a", "nova", 59_100), line(9, "a", "nova", 59_100), line(3_600_000, "b", "parakeet", 119_100)])
    said = []
    report(out, hours, said.append)
    assert hours == 1 and "to Nova today 1 min, all by Nova 3 min; sent, as each live line goes twice: 2 and 6" in said[-1] and "secret" not in "".join(said), said
    print("all as it should be")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if not sys.argv[1:]:
        sys.exit(__doc__)
    changed.WANTED = ("hearing/line",)
    for name in sys.argv[1:]:
        print(f"\n## {os.path.basename(name.rstrip('/'))}")
        report(*minutes(why_it_took_them.rows([name])))


if __name__ == "__main__":
    main()
