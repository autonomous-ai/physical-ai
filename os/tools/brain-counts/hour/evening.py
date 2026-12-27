#!/usr/bin/env python3
"""What the thinking writes down of a day ("note: today: ..."), as it would stand on the page in the evening. (#13006, the PM 17:27)
Can a person read it, and does it still fit where the lamp reads it? No model, no sound; recordings only.

  evening.py RUN...            RUN: a folder with bus.jsonl or bus.jsonl.gz, or such a file. Numbers only, nothing of what was said.
  evening.py --pages OUT RUN.. besides, the pages themselves, into OUT (0600). They hold words out of a room: for this Mac and Harness alone.

A page here is what pai-memory writes: "- HH:MM what", at most 280 characters a line (memory_note.rs), a line for every note.
Of it are read: the talk, the newest 8,192 bytes (memory_page.rs); the night, the newest 2,560 of each day (routines.rs).

  notes an hour       of the hours in which the thinking took steps
  again               a note that says nearly what one of the last twenty said (more than 0.8 alike, times and numbers left out)
  only came or went   nothing but that somebody came, went, sat down, looked or was there
  of itself           what the lamp did or looked at, with nobody in it
  a day of 12 h       what the same rate makes in twelve hours: how long the page is, and how many hours of it each reader gets

What a page should be, written before any run, for a person who reads it in the evening:
  30 lines or fewer for twelve hours, 1 in 10 or fewer said again, 1 in 5 or fewer that only tell of coming and going."""
import collections, difflib, gzip, json, os, pathlib, re, sys, time

TALK, NIGHT, LINE = 8 * 1024, 2_560, 280
CAME = re.compile(r"(?i)^(they|he|she|somebody|someone|a person|the person|people|two people|a face|nobody|no one|[A-Z][a-z]+)?\W*(just )?(has |have |had |is |are |was |were )?"
                  r"(came|come|arrived|left|gone|went|going|back|returned|sat|sitting|sits|stood|here|there|turned|moved|passed|walked|in view|away|look(s|ed|ing)? (at|to) (me|you|the lamp))\b(?! (with|for|because|and|to)\b)[^,;]{0,30}$")
ITSELF = re.compile(r"(?i)^(i|my|me)\b")
PERSON = re.compile(r"(?i)\b(they|them|their|he|she|his|her|somebody|someone|person|people|friend|visitor|said|told|asked|wants?|likes?)\b")


def rows(run):
    path = pathlib.Path(run)
    if path.is_dir():
        path = next((path / name for name in ("bus.jsonl", "bus.jsonl.gz") if (path / name).exists()), path)
    with (gzip.open if path.suffix == ".gz" else open)(path, "rt", errors="replace") as lines:
        for line in lines:
            if '"thought/step"' in line[:160]:
                try:
                    yield json.loads(line)
                except ValueError:
                    continue


def bare(text):
    return " ".join(re.sub(r"[^a-zà-ỹ ]", " ", text.lower()).split())


def main(argv):
    out = None
    if argv[:1] == ["--pages"]:
        out, argv = pathlib.Path(argv[1]), argv[2:]
        out.mkdir(mode=0o700, parents=True, exist_ok=True)
    if not argv:
        raise SystemExit(__doc__)
    steps, notes, took, seen = 0, [], 0, set()
    for run in argv:
        times = []
        for row in rows(run):
            body = row["b"]
            # The same recording may lie there packed and unpacked.
            if body.get("id") in seen:
                continue
            seen.add(body.get("id"))
            steps += 1
            times.append(row["at"])
            for action in body.get("actions") or []:
                if action.get("kind") == "note" and (action.get("what") or "").strip():
                    keep = bool((action.get("args") or {}).get("keep"))
                    notes.append((row["at"], " ".join(action["what"].split())[:LINE], keep, pathlib.Path(run).name))
        # Hours of thinking, without the gaps in a recording.
        times.sort()
        took += sum(min(b - a, 60_000) for a, b in zip(times, times[1:]))
    notes.sort()
    hours = took / 3_600_000
    if not notes:
        print(f"runs {len(argv)}, steps {steps}, {hours:.1f} h of thinking, no note at all")
        return
    marks, recent = [], collections.deque(maxlen=20)
    for _, what, _, _ in notes:
        plain = bare(what)
        again = any(difflib.SequenceMatcher(None, plain, one).ratio() > 0.8 for one in recent)
        recent.append(plain)
        marks.append("again" if again else "came or went" if CAME.match(what.strip(" .")) else "itself" if ITSELF.match(what) and not PERSON.search(what) else "else")
    count = collections.Counter(marks)
    sizes = sorted(len(f"- 00:00 {what}\n".encode()) for _, what, _, _ in notes)
    middle, mean = sizes[len(sizes) // 2], sum(sizes) / len(sizes)
    rate = len(notes) / hours if hours else 0
    share = lambda n: f"{n} ({round(100 * n / len(notes))} in 100)"
    print(f"runs {len(argv)}, steps {steps}, {hours:.1f} h of thinking")
    print(f"notes {len(notes)}, {rate:.1f} an hour, one in {steps / len(notes):.0f} steps, to keep for good {sum(keep for _, _, keep, _ in notes)}")
    print(f"a line: {middle} bytes in the middle, the longest {sizes[-1]}, words in the middle {sorted(len(what.split()) for _, what, _, _ in notes)[len(notes) // 2]}")
    print(f"again {share(count['again'])} · only came or went {share(count['came or went'])} · of itself {share(count['itself'])} · all else {share(count['else'])}")
    print(f"a day of 12 h at this rate: {12 * rate:.0f} lines, {12 * rate * mean / 1024:.1f} KB; the talk reads the last {min(12, TALK / (rate * mean)):.1f} h of it, the night the last {min(12, NIGHT / (rate * mean)):.1f} h")
    print("without what is said again:", f"{12 * rate * (1 - count['again'] / len(notes)):.0f} lines")
    by_run = collections.Counter(name for *_, name in notes)
    print("notes by run:", ", ".join(f"{name} {n}" for name, n in by_run.most_common()))
    if out:
        file = out / "evening.txt"
        with open(os.open(file, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as page:
            last = None
            for (at, what, keep, name), mark in zip(notes, marks):
                day = time.strftime("%Y-%m-%d", time.localtime(at / 1000)) if at > 10**12 else name
                if day != last:
                    page.write(f"\n# {day}\n\n")
                    last = day
                when = time.strftime("%H:%M", time.localtime(at / 1000)) if at > 10**12 else f"+{at // 60_000}m"
                page.write(f"- {when} {what}{'  [to keep]' if keep else ''}{'' if mark == 'else' else f'  <{mark}>'}\n")
        print("the pages:", file)


if __name__ == "__main__":
    main(sys.argv[1:])
