#!/usr/bin/env python3
"""An answer stood for "do they want the rest?" for more than a second: what of it was slow? Numbers alone: no word, no line's id.

    why_the_rest.py JOURNAL [--from HH:MM:SS] [--to HH:MM:SS]      `pai-mind`'s journal, .txt or .txt.gz
    why_the_rest.py test

For each such answer: how long it stood, whether an older answer was asked about at all ("of N rests kept from before", else it was the one cut just
now), when the talk's own first word was there, and each ask for the rest that ended or was given up meanwhile: when it had begun, how long its
answer was, how long it ran. A quick word and many tokens is thinking; few tokens or none and a long run is a service that stands still. For that,
beside it: the longest stretch of the wait in which nothing else the lamp asked had ended either."""
import gzip
import re
import sys

AT = re.compile(r"\b(\d\d):(\d\d):(\d\d(?:\.\d+)?)")
STOOD = re.compile(r"pai-mind: waits for (?P<line>[^:]+): .*\bthe rest (?P<ms>\d+) ms")
ENDED = re.compile(r"pai-mind: line ([^:]+): .*first words (\d+) ms, the end (\d+) ms after it came")
WHAT = "whether they want the rest"
ASK = re.compile(r"pai-mind: an ask(?P<up> was given up[^:]*)?: (?P<what>[^,;]*?),? ?told (?P<told>\d+) bytes")
OLDER = re.compile(r"pai-mind: of \d+ rests kept from before")


def number(pattern, line):
    hit = re.search(pattern, line)
    return int(hit[1]) if hit else None


def clock(seconds):
    return f"{int(seconds // 3600):02}:{int(seconds // 60 % 60):02}:{seconds % 60:04.1f}"


def seconds(text):
    hour, minute, second = text.split(":")
    return int(hour) * 3600 + int(minute) * 60 + float(second)


def read(lines, since=0.0, until=86400.0):
    asks, older, stood, behind = [], [], [], {}
    for line in lines:
        at = AT.search(line)
        if not at:
            continue
        now = seconds(at[0])
        if OLDER.search(line):
            older.append(now)
        elif hit := ENDED.search(line):
            # The wait was over by its first word, and the journal has it at the answer's end.
            behind[hit[1]] = (int(hit[3]) - int(hit[2])) / 1000
        elif hit := STOOD.search(line):
            if int(hit["ms"]) > 1000 and since <= now <= until:
                stood.append((now - behind.get(hit["line"], 0), int(hit["ms"])))
        elif hit := ASK.search(line):
            asks.append({"at": now, "what": hit["what"], "up": number(r"given up at (\d+) ms", line), "begun": number(r"begun at (\d+) ms", line),
                         "tokens": number(r"(\d+) in the answer", line), "gone": bool(hit["up"])})
    return asks, older, stood


def tell(asks, older, stood):
    print(f"{len(stood)} answers stood for it for more than 1 s; {len(older)} times an older answer was asked about")
    for now, ms in stood:
        ended = [ask for ask in asks if ask["what"] == WHAT and now - ms / 1000 <= ask["at"] <= now + 0.05]
        over = max((ask["at"] for ask in ended), default=now)
        began = over - ms / 1000
        print(f"\n{clock(now)}: stood {ms / 1000:.1f} s; an older one asked about in it: {'yes' if any(began - 1 <= at <= over for at in older) else 'no'}")
        talk = [ask for ask in asks if ask["what"] == "the talk" and began - 2 <= ask["at"] <= over and ask["begun"] is not None]
        print(f"  the talk's own first word after {talk[-1]['begun'] / 1000:.1f} s" if talk else "  the talk's own: none ended in that time")
        if not ended:
            print("  no ask for it ended in that time: it can't be told from here")
            continue
        for ask in ended:
            if ask["up"] is not None:
                print(f"  an ask for it: no word in {ask['up'] / 1000:.1f} s, given up")
            else:
                start = "not told" if ask["begun"] is None else f"{ask['begun'] / 1000:.1f} s"
                print(f"  an ask for it: first word after {start}, {ask['tokens']} tokens, over at {ask['at'] - began:+.1f} s of the wait{', given up' if ask['gone'] else ''}")
        ends = sorted([began, over] + [ask["at"] for ask in asks if began < ask["at"] < over and not ask["gone"]])
        still, since = max((b - a, a) for a, b in zip(ends, ends[1:])) if over > began else (0, began)
        print(f"  nothing the lamp asked had ended for {still:.1f} s of it, from {clock(since)}")


def test():
    head = "Dec 30 13:48:{} lamp pai-mind[1]: pai-mind: "
    lines = [head.format("06.6") + "an ask: the talk, told 9 bytes, functions 1, lines 2; 9 tokens, 15 in the answer; headers at 765 ms, begun at 765 ms",
             head.format("09.6") + "an ask: whose words they are, told 9 bytes; 9 tokens, 1 in the answer; headers at 335 ms, begun at 335 ms",
             head.format("16.5") + "an ask: whether they want the rest, told 1152 bytes; 311 tokens, 11 in the answer; headers at 1241 ms, begun at 1241 ms",
             head.format("16.5") + "an ask was given up at 10843 ms, without a word yet: whether they want the rest, told 1076 bytes",
             head.format("17.8") + "line 2c-line-81: whole; first words 9929 ms, the end 11175 ms after it came; 1 acts",
             head.format("17.8") + "waits for 2c-line-81: the talk begun 0 ms, the rest 9897 ms, not to be heard 0 ms",
             head.format("19.8") + "waits for 2c-line-82: the talk begun 0 ms, the rest 900 ms, not to be heard 0 ms", "no time here"]
    asks, older, stood = read(lines)
    assert len(asks) == 4 and not older and [ms for _, ms in stood] == [9897]
    assert abs(stood[0][0] - seconds("13:48:16.55")) < 0.02
    assert asks[3]["up"] == 10843 and asks[2]["tokens"] == 11 and asks[2]["begun"] == 1241
    assert not read(lines, since=seconds("13:49:00"))[2] and read([head.format("01.0") + "of 2 rests kept from before they want: none"])[1]
    tell(asks, older, stood)
    print("ok")


def main(args):
    since, until = 0.0, 86400.0
    while len(args) > 2:
        what, value = args[-2:]
        since, until = (seconds(value), until) if what == "--from" else (since, seconds(value))
        args = args[:-2]
    with (gzip.open if args[0].endswith(".gz") else open)(args[0], "rt", errors="replace") as lines:
        tell(*read(lines, since, until))


if __name__ == "__main__":
    test() if sys.argv[1:] == ["test"] else main(sys.argv[1:])
