"""Three topics by the lamp's record (#13038): what fills `memory/today`, what stays owed on `tasks/progress`, and how `humans/faces/tracked` comes.
usage: python3 -B -I fills_the_day.py RUN... [--day YYYY-MM-DD] [--at HH:MM]
RUN: a folder with bus.jsonl(.gz), a line {"t": topic, "at": unix ms, "b": body}. --at splits the day in two: before and since, 13:55 without it.
It prints counts, times, numbers of jobs and codes, and never a word that stands on the page, that anybody said or that a job is about."""
import collections, datetime, gzip, json, os, re, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WANTED = ("memory/today", "thought/step", "act/request", "act/progress", "tasks/progress", "humans/faces/tracked")
ENDS = ("done", "stopped", "failed")
LINE = re.compile(r"- (\d\d:\d\d)(?:(?: to \d\d:\d\d)?, (\d+) times:)? (.+)")
MOST = 8 * 1024  # `memory_page::MOST_BYTES`: a longer page is told from its end
FULL = 256 * 1024  # `pages::MOST_DAY_BYTES`: a longer page takes no more notes


def read(names, day):
    rows = []
    for name in names:
        if os.path.isdir(name):
            name = next(p for p in (os.path.join(name, "bus.jsonl"), os.path.join(name, "bus.jsonl.gz")) if os.path.exists(p))
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for line in file:
                if not any(topic in line[:400] for topic in WANTED):
                    continue
                try:
                    one = json.loads(line)
                    at, topic, body = one["at"] / 1000, one["t"], one["b"]
                except (ValueError, KeyError, TypeError):
                    continue
                if topic in WANTED and isinstance(body, dict) and moment(at).strftime("%Y-%m-%d") == day:
                    rows.append((at, topic, body))
    return sorted(rows, key=lambda row: row[0])


def moment(at):
    return datetime.datetime.fromtimestamp(at, ZONE)


def clock(at):
    return moment(at).strftime("%H:%M:%S")


def code(why):
    """A reason as a program gives it; anything longer may be somebody's words."""
    return "" if not why else why if re.fullmatch(r"[a-z0-9_]{1,24}", str(why)) else "(words)"


def minutes(hhmm):
    return int(hhmm[:2]) * 60 + int(hhmm[3:5])


def the_page(rows, split):
    # Snapshots overlap, and a cut one lost its oldest lines: of each line the most that any snapshot had.
    page, order, told, again = collections.Counter(), {}, [], collections.Counter()
    for at, topic, body in rows:
        if topic != "memory/today" or body.get("day") != moment(at).strftime("%Y-%m-%d"):
            continue
        text = body.get("text") or ""
        found = [found.groups() for found in map(LINE.fullmatch, text.splitlines()) if found]
        lines = [(since, words) for since, _, words in found]
        for since, times, words in found:
            again[since, words] = max(again[since, words], int(times or 1) - 1)
        for n, line in enumerate(lines):
            order.setdefault(line, (line[0], at, n))
        page |= collections.Counter(lines)
        told.append((at, len(text.encode()), lines[0][0] if lines else None))
    lines = [line for line in sorted(page, key=order.get) for _ in range(page[line])]
    print("\n## `memory/today`: the page of the day\n")
    if not lines:
        return print("No line of it in this record.")
    print("| | before | since |\n|---|---:|---:|")
    halves = [[line for line in lines if (line[0] >= split) == since] for since in (False, True)]

    def row(name, of):
        print(f"| {name} | {of(halves[0])} | {of(halves[1])} |")

    def runs(half):
        return sum(1 for n, line in enumerate(half) if n == 0 or half[n - 1][1] != line[1])

    row("lines", len)
    row("noted again, told in one of them", lambda half: sum(again[line] for line in set(half)))
    row("of other words than the line before", runs)
    row("different words in all", lambda half: len({words for _, words in half}))
    row("most in one minute", lambda half: max(collections.Counter(at for at, _ in half).values(), default=0))
    row("the same words, most in one minute", lambda half: max(collections.Counter(half).values(), default=0))
    row("bytes", lambda half: sum(len(f"- {at} {words}\n".encode()) for at, words in half))
    print(f"\nThe whole day so far: {sum(len(f'- {at} {words}{chr(10)}'.encode()) for at, words in lines)} bytes seen here; at {FULL} it takes no more.")
    folded = [line for n, line in enumerate(lines) if n == 0 or lines[n - 1][1] != line[1]]
    size = sum(len(f"- {at} to {at}, 100 times: {words}\n".encode()) for at, words in folded)
    print(f"With lines of the same words in a row told as one, from when to when and how often: {len(folded)} lines, at most {size} bytes; one telling holds {MOST}.")
    first = lines[0][0]
    print(f"\nThe day's first line seen here is of {first}. What the talk is told of the day reaches back to:")
    shown = None
    for at, size, oldest in told:
        hour = moment(at).strftime("%H")
        if hour != shown and oldest:
            shown = hour
            back = minutes(clock(at)[:5]) - minutes(oldest)
            print(f"  {clock(at)}  {oldest}, {back} minutes, {size} bytes" + (" (cut)" if size > MOST - 600 else ""))


def the_notes(rows, split):
    print("\n## What the thinking wants noted\n")
    halves = {since: collections.Counter() for since in (False, True)}
    before, happened, seen = None, False, set()
    for at, topic, body in rows:
        if topic != "thought/step" or body.get("id") in seen:
            continue
        seen.add(body.get("id"))
        half = halves[clock(at)[:5] >= split]
        half["thoughts"] += 1
        happened = happened or body.get("cause") != "clock"
        for action in body.get("actions") or []:
            if action.get("kind") != "note":
                continue
            half["notes"] += 1
            if action.get("what") == before:
                half["same, something happened since" if happened else "same, nothing happened since"] += 1
            before, happened = action.get("what"), False
    names = ("thoughts", "notes", "same, nothing happened since", "same, something happened since")
    print("| | before | since |\n|---|---:|---:|")
    for name in names:
        print(f"| {name if name in names[:2] else 'the ' + name + ' the note before'} | {halves[False][name]} | {halves[True][name]} |")
    ends = {since: collections.Counter() for since in (False, True)}
    for at, topic, body in rows:
        if topic == "act/progress" and body.get("kind") == "note" and body.get("status") in ENDS:
            ends[clock(at)[:5] >= split][f"{body['status']} {code(body.get('why'))}".strip()] += 1
    for name in sorted(set(ends[False]) | set(ends[True])):
        print(f"| its end: {name} | {ends[False][name]} | {ends[True][name]} |")


def the_jobs(rows, split):
    print("\n## `tasks/progress`: what is owed, and when it was told\n")
    owed, last, said = collections.OrderedDict(), 0, collections.defaultdict(list)
    for at, topic, body in rows:
        if topic == "tasks/progress":
            last, now = at, set()
            for work in body.get("tasks") or []:
                if work.get("untold") is None:
                    continue
                key = (str(body.get("store_id"))[:8], work["id"], work["untold"])
                now.add(key)
                one = owed.setdefault(key, {"from": at, "gone": None, "status": set()})
                one["gone"] = None
                one["status"].add(code(work.get("status")) + (" asks" if work.get("asks") is not None else ""))
            for key, one in owed.items():
                if key not in now and one["gone"] is None:
                    one["gone"] = at
        elif topic == "act/progress" and body.get("status") in ENDS and str(body.get("id")).startswith("work-"):
            parts = str(body["id"]).split("-")
            if len(parts) > 3 and parts[2].isdigit() and parts[3].isdigit():
                said[(parts[1], int(parts[2]), int(parts[3]))].append((at, f"{body['status']} {code(body.get('why'))}".strip()))
    if not owed:
        return print("Nothing was owed in this record.")
    print("| job | word | is | owed from | told, by the end of the talk for it | no longer owed | after it was told |\n|---:|---:|---|---|---|---|---:|")
    for key, one in owed.items():
        told = said[key]
        done = next((at for at, how in told if how.startswith("done")), None)
        until = one["gone"] or last
        ways = collections.Counter(how for _, how in told)
        late = "" if done is None else f"{until - done:.0f} s" + ("" if one["gone"] else ", **still**")
        print(f"| {key[1]} | {key[2]} | {', '.join(sorted(one['status']))} | {clock(one['from'])} | "
              + (", ".join(f"{how} {n}×" for how, n in ways.items()) or "never asked for")
              + (f", first done {clock(done)}" if done else "") + f" | {clock(one['gone']) if one['gone'] else '**still, at ' + clock(last) + '**'} | {late} |")


def the_faces(rows, split):
    print("\n## `humans/faces/tracked`\n")
    print("| | before | since |\n|---|---:|---:|")
    halves = [[(at, body) for at, topic, body in rows if topic == "humans/faces/tracked" and (clock(at)[:5] >= split) == since] for since in (False, True)]
    print("| messages | " + " | ".join(str(len(half)) for half in halves) + " |")
    print("| with nobody in them | " + " | ".join(str(sum(not body.get("faces") for _, body in half)) for half in halves) + " |")
    gaps = [max((b[0] - a[0] for a, b in zip(half, half[1:])), default=0) for half in halves]
    print("| longest without one | " + " | ".join(f"{gap:.0f} s" for gap in gaps) + " |")
    print("\nWho reads it and what they missed the record can't tell: `pai-bus info` and `pai-bus drops` on the lamp can.")


def main(args):
    names, day, split = [], None, "13:55"
    while args:
        arg = args.pop(0)
        if arg == "--day":
            day = args.pop(0)
        elif arg == "--at":
            split = args.pop(0)
        else:
            names.append(arg)
    if not names:
        sys.exit(__doc__)
    day = day or datetime.datetime.now(ZONE).strftime("%Y-%m-%d")
    rows = read(names, day)
    if not rows:
        sys.exit(f"nothing of {day} in this record")
    print(f"{day}, {clock(rows[0][0])} to {clock(rows[-1][0])}, before and since {split}")
    by = collections.Counter(topic for _, topic, _ in rows)
    print("messages: " + ", ".join(f"{topic} {by[topic]}" for topic in WANTED))
    for tell in (the_page, the_notes, the_jobs, the_faces):
        tell(rows, split)


if __name__ == "__main__":
    main(sys.argv[1:])
