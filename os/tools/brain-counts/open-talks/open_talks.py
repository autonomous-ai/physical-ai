"""Talks that stood still long after their last sound, and who left them open (#13006, the 191 seconds of 28 December).
usage: python3 -B -I open_talks.py RUN… [--over 5]
A run is a folder with bus.jsonl or bus.jsonl.gz, a line {"t": topic, "at": unix ms, "b": body}, or a file of `pai-bus record` (.gz too).
It reads `voice/saying`, `speaker/played` and `act/progress`, and prints ids, times and samples, never a word.

`pai-speak` tells a sentence's end (`to`) on `voice/saying` once whoever makes its sound has said that this was all. So of a talk that
stood still for more than `--over` seconds before its end, or has none:
- **the voice's service:** a sentence that sounded has no `to`. It never said that this was all.
- **a lost report:** every sentence has its `to`, and less was told as heard than that. `speaker/played` was lost (`971092a2fc`).
- **nobody closed it:** every sentence has its `to` and was heard whole. The piece that says "that was the end" is missing."""
import base64, collections, gzip, json, os, sys, time

TOPICS = ("voice/saying", "speaker/played", "act/progress")


def rows(name):
    if os.path.isdir(name):
        name = next(p for p in (os.path.join(name, "bus.jsonl"), os.path.join(name, "bus.jsonl.gz")) if os.path.exists(p))
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as lines:
        for line in lines:
            if not any(topic in line for topic in TOPICS):
                continue
            try:
                one = json.loads(line)
                if "header" in one:
                    topic, at, body = one["header"]["topic"], one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))
                else:
                    topic, at, body = one["t"], one["at"], one["b"]
                if topic in TOPICS:
                    yield topic, at / 1000, body
            except (ValueError, KeyError, TypeError):
                continue  # cut off as the recording ended


def talks(run):
    """{ask: when it was last heard to go on, how far, its sentences' ends, its own end}, and the recording's last moment."""
    found, last = {}, 0
    for topic, at, body in rows(run):
        last = max(last, at)
        ask = {"voice/saying": body.get("of"), "speaker/played": body.get("of"), "act/progress": body.get("id")}[topic]
        if not ask or topic == "act/progress" and body.get("kind") != "speech":
            continue
        talk = found.setdefault(ask, {"heard": 0, "on": None, "to": {}, "end": None})
        if topic == "voice/saying":
            talk["to"][body["at"]] = body.get("to")
        elif topic == "speaker/played" and body.get("to", 0) > talk["heard"]:
            talk["heard"], talk["on"] = body["to"], at
        elif topic == "act/progress" and body.get("status") in ("done", "stopped", "failed"):
            talk["end"] = talk["end"] or (at, body["status"], body.get("why"))
    return found, last


def who(talk):
    ends = [talk["to"][at] for at in sorted(talk["to"])]
    if not ends:
        return "can't be told: no `voice/saying` of it was recorded"
    if None in ends:
        return "the voice's service"
    return "a lost report" if talk["heard"] < ends[-1] else "nobody closed it"


def main(runs, over):
    count, told = collections.Counter(), []
    for run in runs:
        found, last = talks(run)
        for ask, talk in found.items():
            if talk["on"] is None:
                continue
            count["talks"] += 1
            still = (talk["end"][0] if talk["end"] else last) - talk["on"]
            if still > over:
                why = who(talk)
                count[why] += 1
                end = " ".join(str(x) for x in talk["end"][1:] if x) if talk["end"] else "none"
                told.append(f"| {time.strftime('%d %H:%M:%S', time.localtime(talk['on']))} | {ask[-28:]} | {still:.1f} | {end} | {why} |")
    print(f"{count.pop('talks', 0)} talks sounded, {len(told)} stood still for more than {over:g} s after their last sound\n")
    if told:
        print("| last heard | ask | still, s | its end | left open by |\n|---|---|---:|---|---|\n" + "\n".join(told) + "\n")
        print(", ".join(f"{why}: {n}" for why, n in count.most_common()))
    print("\nA person who talks into it makes a talk stand still too, and rightly: hold a row against `hearing/turn` before you call it a fault.")


if __name__ == "__main__":
    given = sys.argv[1:]
    over = float(given[given.index("--over") + 1]) if "--over" in given else 5.0
    names = [x for i, x in enumerate(given) if x != "--over" and (i == 0 or given[i - 1] != "--over")]
    main(names, over) if names else sys.exit(__doc__)
