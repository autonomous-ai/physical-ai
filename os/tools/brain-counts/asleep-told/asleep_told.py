#!/usr/bin/env python3
"""A lamp that was put to sleep: what each opening of its ears ended in, whether a word got out without its name, and whether it hears
everybody once it is awake again.

    asleep_told.py [--from HH:MM --to HH:MM] BUS...

BUS is a record (`bus.jsonl` or `.jsonl.gz`), each row `<arrival in ms> {header}{body}` or `{"t", "at", "b"}`. Read are `gate/senses`,
`name/heard`, `hearing/line` and `call/verdict`. Prints counts, never a word that was heard. Asks no model and writes nothing.

The bars, set before the first run:
  told without its name   0   a line's words, told while its ears were open by its name or shut, before any line then was for the lamp, with no "lamp"
                              in them and no sure name in its sound
  (a sure sound isn't the name: how many of the lines told have no "lamp" in their own words is printed beside it, without a bar)
  opened by less          0   ears opened with no sure name in the 5 s before
  lost behind a breath    0   the first line was for the lamp, and the next, begun before that was known, has no words
  deaf when awake         lines without its name that have words: after it was woken by its name no smaller a share than else, less 10 in 100"""
import argparse, collections, gzip, json, re, time

SURE = 0.9  # NameHeard::ITS_NAME
BEFORE_US = 1_500_000  # NameHeard::BEFORE_US: a line may begin so much behind the name's first sign
OPENED_WITHIN_MS = 5_000
FEW = 10
LAMP = re.compile(r"\blamp\b", re.I)
TOPICS = ("gate/senses", "name/heard", "hearing/line", "call/verdict")


def rows(path):
    """(arrival in ms, stamp in us or None, topic, body)."""
    read, marks = json.JSONDecoder(), [f'"{topic}"' for topic in TOPICS]
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as lines:
        for line in lines:
            if not any(mark in line[:900] for mark in marks):
                continue
            try:
                if line.startswith("{"):
                    row = json.loads(line)
                    if row.get("t") in TOPICS and isinstance(row["b"], dict):
                        yield int(row["at"]), row.get("at_us"), row["t"], row["b"]
                    continue
                at, _, rest = line.partition(" ")
                rest = rest.lstrip()
                header, end = read.raw_decode(rest)
                body = read.raw_decode(rest[end:].lstrip())[0] if header.get("topic") in TOPICS else None
                if isinstance(body, dict):
                    yield int(at), header.get("at_us"), header["topic"], body
            except (ValueError, AttributeError, KeyError, TypeError):
                continue


def state(body):
    why = body.get("why")
    if body.get("open"):
        return {"like_its_name": "opened", "touched": "touched"}.get(why, "awake")
    return "asleep" if why == "put_to_sleep" else "shut"


def count(told):
    out, now, since = collections.Counter(), None, None
    names, lines, openings, spent = [], {}, [], collections.Counter()
    by_name = False  # the last waking was by its name
    for at, stamp, topic, body in told:
        if topic == "gate/senses":
            new = state(body)
            if now:
                spent[now] += at - since
            if new != now:
                if new == "opened":
                    sure = any(at - OPENED_WITHIN_MS <= when <= at for when, _ in names)
                    openings.append({"at": at, "sure": sure, "lines": [], "to": None, "ms": 0, "called": False})
                elif now == "opened":
                    openings[-1].update(to=new, ms=at - openings[-1]["at"])
                    by_name = new == "awake"
                elif new == "awake":
                    by_name = False
            now, since = new, at
        elif topic == "name/heard" and body.get("score", 0) >= SURE:
            names.append((at, body.get("hearing") or (stamp or 0) - 1000 * body.get("ago_ms", 0)))
        elif topic == "call/verdict" and body.get("settled") and body.get("line") in lines:
            lines[body["line"]].update(judged=at, called=bool((body.get("called") or {}).get("open")))
            if now == "opened" and lines[body["line"]]["called"] and body.get("kind") not in ("stop", "pause"):
                openings[-1]["called"] = True
        elif topic == "hearing/line" and body.get("line") and body.get("opened") != "typed":
            line = lines.get(body["line"])
            if line is None:
                line = lines[body["line"]] = {"began": at, "in": now, "by_name": by_name, "start_us": body.get("start_us") or 0,
                                              "words": False, "lamp": False, "final": None, "asleep": False}
                if now == "opened":
                    openings[-1]["lines"].append(line)
            words = body.get("words") or ""
            line["words"] |= bool(words)
            line["lamp"] |= bool(LAMP.search(words))
            line["asleep"] |= bool(words) and (now == "asleep" or now == "opened" and not openings[-1]["called"])
            if body.get("final"):
                line["final"], line["ended"] = bool(words), at
    for line in lines.values():
        # Its sound lies between its beginning and its end: the end's stamp is reckoned from how long it took to arrive.
        until_us = line["start_us"] + 1000 * (line.get("ended", line["began"]) - line["began"])
        line["sure"] = any(line["start_us"] - BEFORE_US <= first_us <= until_us for _, first_us in names)
        if line["asleep"]:
            out["lines told while it slept"] += 1
            out["told without its name"] += not (line["lamp"] or line["sure"])
            out["its name not in the line"] += not line["lamp"]
        if line["in"] == "awake" and line["final"] is not None and not line["lamp"]:
            which = "after" if line["by_name"] else "else"
            out[f"awake, {which}"] += 1
            out[f"awake, {which}, with words"] += line["final"]
    for one in openings:
        out["opened"] += 1
        out["opened by less"] += not one["sure"]
        out["no line" if not one["lines"] else "a line"] += 1
        out[{"awake": "it woke", "asleep": "it slept on", None: "the record ends"}.get(one["to"], "a hand, a slide or a mute")] += 1
        first, *rest = one["lines"] or [None]
        for line in rest:
            if first.get("called") and line["began"] < first.get("judged", 0) and line["final"] is not None:
                out["behind a breath"] += 1
                out["lost behind a breath"] += not line["final"]
    return out, spent, sorted(one["ms"] for one in openings if one["to"])


def main():
    parse = argparse.ArgumentParser()
    parse.add_argument("--from", dest="since"), parse.add_argument("--to"), parse.add_argument("bus", nargs="+")
    args = parse.parse_args()
    clock = lambda at: time.strftime("%H:%M", time.localtime(at / 1000))
    all_, spent, long_ = collections.Counter(), collections.Counter(), []
    for bus in args.bus:
        told = [row for row in rows(bus) if (not args.since or clock(row[0]) >= args.since) and (not args.to or clock(row[0]) < args.to)]
        seen = collections.Counter(topic for _, _, topic, _ in told)
        missing = [topic for topic in TOPICS if not seen[topic]]
        print(f"{'/'.join(bus.split('/')[-2:])}: " + ", ".join(f"{seen[topic]} {topic}" for topic in TOPICS))
        if missing:
            print(f"  NOT COUNTED, not in it: {', '.join(missing)}")
            continue
        out, ms, opened = count(told)
        all_, spent, long_ = all_ + out, spent + ms, long_ + opened
    slept = (spent["asleep"] + spent["opened"]) / 3_600_000
    if not all_["opened"]:
        print(f"NOTHING TO SAY: its name never opened its ears in {slept:.2f} hours of sleep (or the build is older than contract 0.543)")
        raise SystemExit(2)
    long_ = sorted(long_)
    print(f"\n{slept:.2f} hours asleep, its ears opened {all_['opened']} times, {all_['opened'] / slept if slept else 0:.1f} an hour"
          + (f"; open {long_[len(long_) // 2] / 1000:.1f} s in the middle, {long_[-1] / 1000:.1f} s the longest" if long_ else ""))
    print("  " + " · ".join(f"{name} {all_[name]}" for name in ("a line", "no line", "it woke", "it slept on", "a hand, a slide or a mute", "the record ends")))
    share = lambda which: (all_[f"awake, {which}, with words"], all_[f"awake, {which}"])
    (a, of_a), (b, of_b) = share("after"), share("else")
    deaf = "few" if min(of_a, of_b) < FEW else "held" if a / of_a >= b / of_b - 0.1 else "MISSED"
    held = lambda name, of: "none to see" if not of else "MISSED" if all_[name] else "held"
    print(f"\n| | | bar | |\n|---|---:|---:|---|")
    for name, of in (("told without its name", all_["lines told while it slept"]), ("opened by less", all_["opened"]), ("lost behind a breath", all_["behind a breath"])):
        print(f"| {name} | {all_[name]} of {of} | 0 | {held(name, of)} |")
    of = all_["lines told while it slept"]
    print(f"| of the lines told, \"lamp\" not in their words | {all_['its name not in the line']} of {of} | - | from contract 0.543 as of 29 Dec on, each of them had it in the piece up to the name |")
    print(f"| awake, lines without its name that have words: woken by its name · else | {a} of {of_a} · {b} of {of_b} | as else, less 10 in 100 | {deaf} |")


if __name__ == "__main__":
    main()
