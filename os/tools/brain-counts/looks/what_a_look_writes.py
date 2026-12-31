#!/usr/bin/env python3
"""What do the lamp's looks write to us, letter by letter, and does any thought ever read it? No model; numbers alone, no word printed.

    python3 -B -I what_a_look_writes.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM
    python3 -B -I what_a_look_writes.py --test

RECORD: the folder of the thinking's `day.*.jsonl`, packed or not.

A look beside an older picture answers in lines: `changed`, `thing`, `who`, `doing`, `seen`. By the program (`describe.rs`, `main.rs`) the first four are told to the thinking (`New::told`), and `seen`, the whole
room in sentences, goes only into the day's file, which no program reads (`SeenDay::recent`, `look_up` and `all` are called by tests alone). Only of a place it has no older picture of is `seen` told to the thinking (`saw_there`).
This count holds that against the record: each `seen` is looked for, by its first 100 letters or digits, in every text that any question of the hour or the ten minutes after it was asked with.

**Bars, set before the run.** `seen` beside an older picture is written for nobody: it stands in 0 questions, of at least 50. The search itself works: of the looks at a place without an older picture, at least one stands in a question; else NO VERDICT.
**What it can't see:** what a program does with the answer but asks nobody; that is by reading. And whether `thing` and `who` would be found as well without `seen` behind them: they are written before it, but the page would be another, and that needs the model."""
import argparse, collections, datetime, glob, gzip, json, lzma, os, re, statistics, sys, tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
LINES = ("changed", "thing", "who", "doing", "near", "seen")
SAME, THING, WHO, DOING, NOTHING, ALONE, UNREAD = ("nothing changed", "a thing", "who came or left, no thing", "only what they do", "changed, and no word what", "a place without an older picture", "couldn't be read")
AFTER_MS, ENOUGH, HEAD = 600_000, 50, 100


def norm(text):
    return "".join(re.findall(r"\w+", str(text).lower()))


def opened(path):
    with open(path, "rb") as f:
        first = f.read(6)
    how = gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\x00" else open
    return how(path, "rt", encoding="utf-8", errors="replace")


def rows(folder):
    paths = sorted(glob.glob(os.path.join(folder, "day.*.jsonl*")))
    if not paths:
        sys.exit("no day.*.jsonl in that folder: NOT COUNTED")
    for path in paths:
        with opened(path) as lines:
            try:
                for line in lines:
                    try:
                        yield json.loads(line)
                    except ValueError:
                        continue
            except EOFError:
                print(f"{os.path.basename(path)}: without its end, read as far as it goes")


def split(answer):
    """{label: its line}, as the program reads it: the labelled lines that end the answer."""
    says = {}
    for line in reversed([line.strip() for line in answer.splitlines() if line.strip() and not line.strip().startswith("```")]):
        m = re.match(r"\W*(\w+)\W*?:\W*(.*)$", line)
        if not m or m[1].lower() not in LINES or m[1].lower() in says:
            break
        says[m[1].lower()] = (line, m[2])
        if m[1].lower() == "changed":
            break
    return says


def kind(says, alone):
    word = lambda k: re.findall(r"\w+", says.get(k, ("", ""))[1].lower())[:1]
    if alone:
        return ALONE if says.get("seen") else UNREAD
    if word("changed") == ["no"]:
        return SAME
    if not says.get("seen", ("", ""))[1]:
        return UNREAD
    if word("thing") and word("thing")[0] in ("new", "gone", "moved", "changed"):
        return THING
    if word("who") and word("who")[0] in ("came", "left"):
        return WHO
    return DOING if word("doing") and word("doing") != ["no"] else NOTHING


def count(all_rows, since, until):
    asked, answers, texts, others = {}, [], [], collections.Counter()
    for r in all_rows:
        name, at = str(r.get("id")), r.get("at_ms", 0)
        if r.get("what") == "part":     # said once an hour and named after that, so whatever the record has of them
            texts.append(norm(r.get("text")))
        elif r.get("what") == "asked" and since <= at < until + AFTER_MS:
            asked.setdefault(name, r)
            for message in (r.get("words") or {}).get("messages") or []:
                if isinstance(message.get("content"), str):
                    texts.append(norm(message["content"]))
        elif r.get("what") == "answered" and since <= at < until:
            text = str((r.get("words") or {}).get("text") or "")
            if name.endswith("-look"):
                answers.append((name, r.get("facts") or {}, text))
            else:
                others[re.sub(r".*-", "", name) if re.search(r"-[a-z]+$", name) else "a thought"] += len(text)
    told = "\n".join(texts)
    looks = []
    for name, facts, text in answers:
        if name not in asked or facts.get("ended") != "whole":
            continue
        says = split(text)
        what = kind(says, len(asked[name]["facts"].get("pictures") or []) < 2)
        seen = norm(says.get("seen", ("", ""))[1])
        stands = None if len(seen) < HEAD else seen[:HEAD] in told
        wrote = facts.get("last_ms", 0) - facts.get("first_ms", 0) if "last_ms" in facts and "first_ms" in facts else None
        looks.append((what, {k: len(line) for k, (line, _) in says.items()}, len(text), stands, wrote, facts.get("took_ms")))
    return looks, others


def show(looks, others):
    print("| what the look found | looks | letters each | `changed`, `thing`, `who`, `doing` | **`seen`** | all letters | took, middle | of it for `seen` |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    middle = lambda all_, form="{:.0f}": form.format(statistics.median(all_)) if all_ else "–"
    for what in (SAME, THING, WHO, DOING, NOTHING, ALONE, UNREAD):
        own = [look for look in looks if look[0] == what]
        if own:
            seen = [look[1].get("seen", 0) for look in own]
            took = [look[5] / 1000 for look in own if look[5] is not None]
            part = [look[4] / 1000 * look[1].get("seen", 0) / look[2] for look in own if look[4] is not None and look[2]]
            print(f"| {what} | {len(own)} | {sum(l[2] for l in own) / len(own):.0f} | {sum(sum(n for k, n in l[1].items() if k != 'seen') for l in own) / len(own):.0f} | {sum(seen) / len(own):.0f} | {sum(l[2] for l in own)} | {middle(took, '{:.1f} s')} | {middle(part, '{:.1f} s')} |")
    total = sum(look[2] for look in looks)
    beside = [look for look in looks if look[0] not in (ALONE, UNREAD)]
    idle = sum(look[1].get("seen", 0) for look in beside)
    whole = total + sum(others.values())
    print(f"\nall the looks: {total} letters. Of these `seen` beside an older picture: **{idle}, {idle * 100 // max(total, 1)} of 100**, and {idle * 100 // max(whole, 1)} of 100 of all that our Qwen wrote ({whole}: " + ", ".join(f"{name} {n}" for name, n in others.most_common()) + ")")
    held = [look[3] for look in beside if look[3] is not None]
    alone = [look[3] for look in looks if look[0] == ALONE and look[3] is not None]
    print(f"\n`seen` stands in a question: beside an older picture **{sum(held)} of {len(held)}** · of a place without one {sum(alone)} of {len(alone)}")
    word = "NO VERDICT: too few" if len(held) < ENOUGH else "NO VERDICT: the search finds none at all, so it may be the search" if not sum(alone) else "HELD: written for nobody" if not sum(held) else "MISSED: some are read"
    print(f"**{word}**")
    return total, idle, sum(held), len(held), sum(alone), word


def test():
    long = lambda n: f"A desk with a white cup number {n:03} at the left, a lamp behind it and a grey keyboard in the middle of the table, and a plant beside the window."
    out, at = [], 1_000_000
    def look(n, text, pictures=(1, 2), ended="whole"):
        out.append({"what": "asked", "id": f"r-{n}-look", "at_ms": at + n, "facts": {"pictures": list(pictures)}, "words": {"messages": [{"role": "user", "content": "Two pictures"}]}})
        out.append({"what": "answered", "id": f"r-{n}-look", "at_ms": at + n + 1, "facts": {"ended": ended, "took_ms": 2000, "first_ms": 500, "last_ms": 1500}, "words": {"text": text}})
    for n in range(48):
        look(n, f"changed: yes\nthing: no\nwho: no\ndoing: they type\nseen: {long(n)}")
    look(48, f"changed: yes\nthing: new, a cup\nwho: no\ndoing: no\nseen: {long(48)}")
    look(49, f"changed: yes\nthing: no\nwho: came, somebody\ndoing: they sit down\nseen: {long(49)}")
    look(50, "changed: no\nthing:\nwho:\ndoing:\nseen:")
    look(51, f"seen: {long(51)}", (1,))
    look(52, f"changed: yes\nseen: {long(52)}", ended="failed")
    out.append({"what": "asked", "id": "r-60", "at_ms": at + 60, "facts": {}, "words": {"messages": [{"role": "system", "content": {"part": "x"}}, {"role": "user", "content": f"What has happened since\n  - 3 s ago: {long(51)}"}]}})
    out.append({"what": "answered", "id": "r-60", "at_ms": at + 61, "facts": {"ended": "whole"}, "words": {"text": "waits for: nothing"}})
    out.append({"what": "answered", "id": "r-61-face", "at_ms": at + 62, "facts": {"ended": "whole"}, "words": {"text": "calm"}})
    looks, others = count(out, at, at + 1000)
    kinds = collections.Counter(look[0] for look in looks)
    assert kinds == {DOING: 48, THING: 1, WHO: 1, SAME: 1, ALONE: 1}, kinds
    assert others == {"a thought": 18, "face": 4}, others
    _, idle, stand, of, alone, word = show(looks, others)
    assert (stand, of, alone, word) == (0, 50, 1, "HELD: written for nobody"), word
    assert idle == sum(len(f"seen: {long(n)}") for n in range(50)) + len("seen:")
    # One that a thought did read, named as a part.
    read = out + [{"what": "part", "is": "x", "text": f"so far: {long(7)}"}]
    assert show(*count(read, at, at + 1000))[5] == "MISSED: some are read"
    # Nothing found at all is no proof.
    assert show(*count([r for r in out if r["id"] != "r-60"], at, at + 1000))[5].startswith("NO VERDICT")
    assert show(*count(out[:20], at, at + 1000))[5] == "NO VERDICT: too few"
    with tempfile.TemporaryDirectory() as folder:
        with lzma.open(os.path.join(folder, "day.1.jsonl.xz"), "wt") as f:
            f.write("\n".join(map(json.dumps, out)))
        assert len(count(rows(folder), at, at + 1000)[0]) == 52
    print("\ntest: green")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("record", nargs="?")
    p.add_argument("--day")
    p.add_argument("--from", dest="since")
    p.add_argument("--to", dest="until")
    p.add_argument("--test", action="store_true")
    a = p.parse_args()
    if a.test:
        return test()
    if not (a.record and a.day and a.since and a.until):
        p.error("RECORD, --day, --from and --to")
    at = lambda hour: datetime.datetime.fromisoformat(f"{a.day}T{hour}").replace(tzinfo=ZONE).timestamp() * 1000
    show(*count(rows(a.record), at(a.since), at(a.until)))


if __name__ == "__main__":
    main()
