#!/usr/bin/env python3
"""Is a line ever judged after one that was said later? Then the voice, which waits for the newest line alone, may begin while
nobody knows yet whom the older one was for (`pai-speak`, `desk.rs`).

    python3 -B -I order.py RUN...      a folder with bus.jsonl(.gz), or a file of `pai-bus record`

It prints counts, times and line ids: no words, no names."""
import base64, datetime, gzip, json, os, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WANTED = ("hearing/turn", "call/verdict", "speaker/played")


def rows(name):
    if os.path.isdir(name):
        name = next(path for path in (os.path.join(name, one) for one in ("bus.jsonl", "bus.jsonl.gz", "rec.jsonl")) if os.path.exists(path))
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        for text in file:
            if not any(topic in text[:600] for topic in WANTED):
                continue
            try:
                one = json.loads(text)
                topic, at = (one["header"]["topic"], one["header"]["at_unix_ms"]) if "header" in one else (one["t"], one["at"])
                if topic in WANTED:
                    yield at / 1000, topic, json.loads(base64.b64decode(one["payload_b64"])) if "header" in one else one["b"]
            except (ValueError, KeyError, TypeError):
                continue


def read(told):
    """The lines in the order they began: [id, began, ended, had words, is another voice's, settled], and when the lamp was heard."""
    lines, heard = {}, []
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "hearing/turn":
            line = lines.setdefault(body["line"], {"began": at, "ended": None, "words": None, "another": False, "settled": None})
            line["another"] |= body["state"] == "goes_on"
            if body.get("words") is not None:
                line["words"] = body["words"]
            if body["state"] == "ended" and line["ended"] is None:
                line["ended"] = at
        elif topic == "call/verdict" and body.get("settled") and body.get("line") in lines:
            line = lines[body["line"]]
            line["settled"] = line["settled"] or at
            # A play of the virtual lamp tells no `words`; whoever judged it had some.
            line["words"] = True
        elif topic == "speaker/played" and body.get("to", 0) > body.get("from", 0):
            heard.append((at, body["of"]))
    return lines, heard


def judge(lines, heard):
    said = [(name, line) for name, line in sorted(lines.items(), key=lambda one: one[1]["began"]) if line["words"] and line["ended"]]
    out = {"lines": len(said), "of another voice": sum(line["another"] for _, line in said), "never settled": 0, "late": [], "begins": []}
    begins = {}
    for at, of in heard:
        begins.setdefault(of, at)
    for nth, (name, line) in enumerate(said):
        after = [one for _, one in said[nth + 1:] if one["settled"]]
        if line["settled"] is None:
            out["never settled"] += bool(after)
        first = min((one["settled"] for one in after), default=None)
        if first is None or line["another"] or line["settled"] is None or first >= line["settled"]:
            continue
        out["late"].append((first, name, line["settled"] - first))
        # In that time, with nobody speaking, the voice may begin: did it?
        out["begins"] += [(at, name) for at in begins.values() if first <= at < line["settled"]]
    return out


def clock(at):
    return datetime.datetime.fromtimestamp(at, ZONE).strftime("%d %b %H:%M:%S")


def main():
    whole = {}
    for name in sys.argv[1:]:
        for key, value in judge(*read(rows(name))).items():
            whole[key] = whole.get(key, type(value)()) + value
    late = sorted(took for _, _, took in whole["late"])
    print(f"{whole['lines']} lines with words, {whole['of another voice']} of them of a voice that was there already")
    print(f"judged after a later one: {len(late)}" + (f", by {late[len(late) // 2]:.1f} s in the middle, {late[-1]:.1f} at most" if late else ""))
    print(f"the lamp began to speak in that time: {len(whole['begins'])}")
    print(f"never settled, though a later one was: {whole['never settled']}")
    for at, name, took in whole["late"][:12]:
        print(f"  {clock(at)}  {name[-26:]}  {took:.1f} s")


if __name__ == "__main__":
    main()
