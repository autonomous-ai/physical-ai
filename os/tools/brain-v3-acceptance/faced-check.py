#!/usr/bin/env python3
"""Why each line was or wasn't taken as said to the lamp, from a bus recording of it (docs/call.md, `faced`).

    pai-bus record-all REC.jsonl        # on the lamp
    python3 -B -I faced-check.py REC.jsonl

One row for each line `pai-call` judged, in order: no words, no names, only times, counts and codes. For a line that
wasn't called, the last column says every part of the rule that failed, so a silent lamp can be read in one look:

- `nobody seen speaking`, `two people speaking`, `turned away`, `no look of its own`, `lips didn't match`: what the
  eyes saw;
- `no step answered it`, `no "for me:"`, `step too late`: what the stream made of it.

The rule here is `pai-call`'s (`Call::faced`), read again from the recording: where the two differ, `pai-call` is right.
"""
import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check  # noqa: E402  (the same recording reader as the scenes)

BEFORE_US = 1_000_000
AFTER_US = 500_000
STREAM_WITHIN_US = 8_000_000


def turns(messages):
    """{line: [start_us, end_us or None]}, in the order the lines began."""
    out = {}
    for m in check.on(messages, "hearing/turn"):
        turn = out.setdefault(m.payload.get("line"), [m.payload.get("since_us") or m.at_us, None])
        if m.payload.get("state") == "ended" and turn[1] is None:
            turn[1] = m.payload.get("since_us") or m.at_us
    return out


def looks(messages):
    """(at_us, who, turned to the lamp, speaking, judged from the sound) for each face of each look."""
    out = []
    for m in check.on(messages, "humans/faces/tracked"):
        for face in m.payload.get("faces") or []:
            speaking = face.get("speaking") or {}
            out.append((m.at_us, face.get("follows") or face.get("id"), face.get("facing") is True,
                        speaking.get("state") == "yes", speaking.get("from") == "heard"))
    return out


def eyes(seen, start, end, before):
    """What of the eyes' half failed (none: it held), and what they saw, for a line from `start` to `end`."""
    near = [look for look in seen if start - BEFORE_US <= look[0] <= end + AFTER_US]
    spoke = [look for look in near if look[3]]
    facing = [look for look in spoke if look[2]]
    text = f"{len(near)} looks, {len(spoke)} speaking, {len(facing)} of them turned to it"
    if not spoke:
        return ["nobody seen speaking" if near else "nobody in view"], text
    failed = []
    if len({look[1] for look in spoke}) > 1:
        failed.append("two people speaking")
    if len(facing) < 2 or 2 * len(facing) < len(spoke):
        failed.append("turned away")
    own = max(start, before + BEFORE_US) if before else start
    if not any(look[0] >= own for look in facing):
        failed.append("no look of its own")
    if any(look[4] for look in spoke):
        inside = [look for look in near if look[1] == spoke[0][1] and start <= look[0] <= end]
        if 2 * sum(look[3] for look in inside) < len(inside):
            failed.append("lips didn't match")
    return failed, text


def stream(messages, line, end):
    """What of the stream's half failed, and how long after the line's end its step came."""
    answered = [m for m in check.on(messages, "thought/step")
                if any(a.get("kind") == "talk" and a.get("answers") == line for a in m.payload.get("actions") or [])]
    if not answered:
        return ["no step answered it"], None
    # Only whether it starts with the stream's own mark is read, never what follows.
    meant = [m for m in answered
             if str((m.payload.get("answers") or {}).get("listening", "")).lstrip().lower().startswith("for me:")]
    first = (meant or answered)[0]
    failed = [] if meant else ['no "for me:"']
    if first.at_us - end > STREAM_WITHIN_US:
        failed.append("step too late")
    return failed, first.at_us - end


def rows(messages):
    lines, seen, ended = turns(messages), looks(messages), []
    verdicts = {m.payload.get("line"): m.payload for m in check.on(messages, "call/verdict")}
    for line, (start, end) in lines.items():
        verdict = verdicts.get(line)
        if verdict is None or end is None:
            continue
        called = verdict.get("called") or {}
        failed, text = eyes(seen, start, end, max(ended, default=None))
        missing, after = stream(messages, line, end)
        ended.append(end)
        why = called.get("why") if called.get("open") else None
        yield why, end - start, text, after, [] if why else failed + missing


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("recording")
    args = parser.parse_args(argv)
    found = list(rows(check.read(args.recording)))
    for n, (why, took, text, after, failed) in enumerate(found, 1):
        step = "no step" if after is None else f"step {after / 1e6:+.1f} s after its end"
        print(f"{n:3} {('CALLED ' + why) if why else 'not called':14} {took / 1e6:4.1f} s; {text}; {step}"
              + (f"; {', '.join(failed)}" if failed else ""))
    faced = sum(why == "faced" for why, *_ in found)
    print(f"{len(found)} line(s): {sum(bool(why) for why, *_ in found)} called, {faced} of them with no name")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
