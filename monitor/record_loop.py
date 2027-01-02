# record_loop.py: one thing out of the day's record (contract 0.124), read on the robot for serve.py and printed.
#
# It is sent on standard input (serve.py's RECORD_COMMAND: its length on one line, then itself), then the ask, one line of
# JSON: {"id": ID, "at_ms": T} is the thing that id is of, {"id": ID} the same with its time looked for, the newest file
# first, and {"at_ms": T} alone the thing nearest that time. It runs once,
# as root since the record is `pai-memory`'s alone, at the lowest priority, and only when a person opened that moment.
# It writes nothing on the robot. What it prints is one line, for the page on the computer's loopback:
#   {"id": ..., "rows": [row, ...], "prior": [row, ...], "beside": [row, ...], "last": [row, ...], "parts": {hash: text},
#    "before_ms": T, "after_ms": T}
#         before and after: the times of the things next to it; prior: what the thought before this one was told and
#         answered, for what is new in this one; beside: the small questions asked beside a thought (whether a skill fits, what
#         a picture shows), and last: the question of each of these kinds before them, for what is new in each
#   {"why": "forget" | "no_record" | "not_there" | "too_much"}                            nothing to show, and why
#
# A thing is all that hangs together by its ids: a line someone said, the decision made of it, its acts and how each
# ended. The rule is os/crates/memory/src/day_read.rs's (issue 12857, Quiet 2). A small question ("...-15-fits") is told apart: its
# number is its own count and no thought's (of a day's skill questions, one in nine was asked within 2 s of the thought of that number), so the time
# says which thought it was asked beside. One that nothing came of is no moment of its own.
import json
import os
import re
import sys
import zlib

FOLDER = "/var/lib/pai-memory/Record"
FORGETS = "forgets"                         # there while a forget isn't finished: nothing is shown
FILE = re.compile(r"^day\.(\d{10,13})\.jsonl$")
HOUR_MS = 3600 * 1000
LOOSE = ("voice", "light", "stop")          # not ids: each such row is a thing of its own
READ_MOST = 64 << 20                        # bytes of the hour files read for one ask, as they lie on the disk
READ_AT_ONCE = 1 << 16
SEND_MOST = 4 << 20


def came_from(row):
    """The id a row came from, as the row says it."""
    facts = row.get("facts") if isinstance(row.get("facts"), dict) else {}
    asked = facts.get("asked") if isinstance(facts.get("asked"), dict) else {}
    first = facts.get("cause") if row.get("by") == "act" else facts.get("cause_id")
    for one in (first, asked.get("cause"), facts.get("answers")):
        if isinstance(one, str) and one and one != row.get("id"):
            return one
    return None


def begun_ms(number):
    """When a file's first row was, by the number in its name: a build before 28 Dec 2026 wrote one plain file an hour and
    named it by the hour, since then it is packed, named by that time, and there is another after each start."""
    return number * HOUR_MS if number < HOUR_MS else number


def lines(f):
    """(where it begins, the line) of each line of a file, plain or packed. A packed one is never held whole: an hour of the
    lamp at work is 80 MB of text. One still being written, or cut, has no end and is read up to its last whole row."""
    f.seek(0)
    packed = f.read(2) == b"\x1f\x8b"
    f.seek(0)
    at = 0
    if not packed:
        for line in f:
            yield at, line
            at += len(line)
        return
    packs, rest = zlib.decompressobj(wbits=31), b""
    while True:
        some = f.read(READ_AT_ONCE)
        try:
            text = packs.decompress(some) if some else b""
        except zlib.error:
            text = b""
        if not text and (not some or packs.eof):
            break
        *whole, rest = (rest + text).split(b"\n")
        for line in whole:
            yield at, line + b"\n"
            at += len(line) + 1
    if rest:
        yield at, rest


class Marks:
    """Where each row and part is, and what each came from: the rows themselves are read again only for the one shown."""

    def __init__(self, files):
        self.files, self.rows, self.parts, self.up, self.thoughts, self.later = files, [], {}, {}, {}, {}
        self.asked, self.small, self.others = [], set(), set()      # each question; the small ones' ids; the ids of what other parts wrote
        for n, f in enumerate(files):
            for at, line in lines(f):
                here = (n, at, len(line))
                try:
                    row = json.loads(line)
                except ValueError:                  # the last line, half written or cut by a power loss
                    continue
                if isinstance(row, dict):
                    self.add(row, here)
        ids = {i for i, _, _ in self.rows}
        # what no row is of ties nothing together: a face's track begins many steps, for hours
        self.up = {i: up for i, up in self.up.items() if up in ids}
        for i in ids - set(self.up) - self.small:
            cut = i.rfind("-")
            while cut > 0:                          # an act's id begins with that of what asked it
                if i[:cut] in ids:
                    self.up[i] = i[:cut]
                    break
                cut = i.rfind("-", 0, cut)
        # What it looked up is told as an answer of its own, seconds on: its cause is the look, which leads nowhere, and only
        # `answers` says whose question it was. One that a thought began stays with the thought.
        for i, (cause, line) in self.later.items():
            if line in ids and i not in self.thoughts and (i not in self.up or cause == self.up[i] and cause not in self.up and cause not in self.thoughts):
                self.up[i] = line
                if cause in ids:
                    self.up[cause] = line

    def add(self, row, here):
        if row.get("what") == "part":
            if isinstance(row.get("is"), str):
                self.parts.setdefault((here[0], row["is"]), here)
            return
        i, at_ms = row.get("id"), row.get("at_ms")
        if not isinstance(i, str) or not isinstance(at_ms, int):
            return
        if i in LOOSE:
            i = "%s@%d.%d" % (i, here[0], here[1])
        up = came_from(row)
        if up:
            self.up.setdefault(i, up)
        facts = row.get("facts")
        if row.get("by") == "talker" and isinstance(facts, dict) and isinstance(facts.get("answers"), str) and facts["answers"] != i:
            self.later.setdefault(i, (facts.get("cause_id"), facts["answers"]))
        self.rows.append((i, at_ms, here))
        if row.get("by") != "stream":
            self.others.add(i)
        else:
            if not i[-1:].isdigit():
                self.small.add(i)
            if row.get("what") == "asked":
                self.asked.append((at_ms, here, kind(i)))
        # a thought's own number ends its id; its other questions ("…-15-fits") are no thoughts
        if row.get("by") == "stream" and i[-1:].isdigit() and row.get("what") in ("facts", "answered"):
            self.thoughts.setdefault(i, []).append((at_ms, here))

    def root(self, i):
        seen = []
        while i in self.up and i not in seen:
            seen.append(i)
            i = self.up[i]
        return min(seen[seen.index(i):]) if i in seen else i       # a ring: the same one wherever it is come at

    def thought(self, i):
        """The rows of the thought that `i` is, or came from, and those of the one before it."""
        seen = set()
        while i not in self.thoughts and i in self.up and i not in seen:
            seen.add(i)
            i = self.up[i]
        if i not in self.thoughts:
            return [], []
        began = min(self.thoughts[i])
        before = [rows for rows in self.thoughts.values() if min(rows) < began]
        return sorted(self.thoughts[i]), sorted(max(before, key=min)) if before else []

    def questions(self, thought, prior):
        """The small questions asked beside a thought: since the one before it had ended, until it had. And the newest question of
        each kind before them, the thought's own too."""
        if not thought:
            return [], []
        began, ended = thought[0][0], thought[-1][0]
        since = min(prior[-1][0], began) if prior else began - 1
        asked = sorted(self.asked)
        beside = [one for one in asked if one[2] != THOUGHT and since < one[0] <= ended]
        first = {THOUGHT: began}
        for at_ms, _, of in beside:
            first.setdefault(of, at_ms)
        last = {}
        for one in asked:
            if one[2] in first and one[0] < first[one[2]]:
                last[one[2]] = one
        return beside, sorted(last.values())

    def read(self, wanted):
        """The rows and parts at these places, by place: each file they are in is gone through once."""
        found, wanted = {}, set(wanted)
        for n in {here[0] for here in wanted}:
            for at, line in lines(self.files[n]):
                here = (n, at, len(line))
                if here in wanted:
                    found[here] = json.loads(line)
        return found


THOUGHT = "thought"


def kind(i):
    """What a question of the thinking is: a thought's id ends in its number, any other's in its name."""
    return THOUGHT if i[-1:].isdigit() else i.rsplit("-", 1)[-1]


def parts_of(words, found):
    if isinstance(words, list):
        for one in words:
            parts_of(one, found)
    elif isinstance(words, dict):
        if len(words) == 1 and isinstance(words.get("part"), str):
            found.append(words["part"])
        else:
            for one in words.values():
                parts_of(one, found)


def one_thing(marks, ask):
    things = {}
    for i, at_ms, here in marks.rows:
        things.setdefault(marks.root(i), []).append((at_ms, here))
    if not things:
        return {"why": "not_there"}
    first = {i: min(rows)[0] for i, rows in things.items()}
    alone = marks.small - {marks.root(i) for i in marks.others}
    moments = [x for x in first if x not in alone] or list(first)
    if ask.get("id"):
        i = marks.root(ask["id"])
        if i not in things:
            return {"why": "not_there"}
    else:
        i = min(moments, key=lambda x: (abs(first[x] - ask["at_ms"]), x))
    order = sorted({i, *moments}, key=lambda x: (first[x], x))
    n = order.index(i)
    out = {"id": i, "rows": [], "prior": [], "beside": [], "last": [], "parts": {}, "before_ms": first[order[n - 1]] if n else None,
           "after_ms": first[order[n + 1]] if n + 1 < len(order) else None}
    left = SEND_MOST
    thought, prior = marks.thought(ask.get("id") or i)
    beside, last = marks.questions(thought, prior)
    send = [("rows", here) for _, here in things[i]] + [("prior", here) for _, here in prior]
    send += [("last", one[1]) for one in last] + [("beside", one[1]) for one in beside]
    rows, named = marks.read(here for _, here in send), {}
    for here, row in rows.items():
        parts_of(row.get("words"), named.setdefault(here, []))
    where = {(here[0], name) for here, names in named.items() for name in names}
    parts = marks.read(marks.parts[one] for one in where if one in marks.parts)
    for to, here in send:
        row, texts = rows[here], {}
        for name in named[here]:
            if name not in out["parts"] and (here[0], name) in marks.parts:
                texts[name] = parts[marks.parts[(here[0], name)]].get("text")
        size = here[2] + sum(len(t) for t in texts.values() if isinstance(t, str))
        if size > left:
            row.pop("words", None)
            row["too_long"] = True
        else:
            left -= size
            out["parts"].update(texts)
        out[to].append(row)
    return out


def when(folder, names, i):
    """When the newest row of this id was, or None. A line without it is passed over unread."""
    named = json.dumps(i).encode()
    for _, name in reversed(names):
        with open(os.path.join(folder, name), "rb") as f:
            for _, line in lines(f):
                if named in line:
                    try:
                        row = json.loads(line)
                    except ValueError:
                        continue
                    if isinstance(row, dict) and row.get("id") == i and isinstance(row.get("at_ms"), int):
                        return row["at_ms"]
    return None


def folder():
    """The record as pai-memory itself sees it. A lamp that runs on a test memory has another folder in that place, for pai-memory alone."""
    try:
        for one in filter(str.isdigit, os.listdir("/proc")):
            try:
                with open("/proc/%s/cgroup" % one) as f:      # by its unit: any program can call itself pai-memory
                    if not f.read().rstrip().endswith("/pai-memory.service"):
                        continue
            except OSError:
                continue
            seen = "/proc/%s/root%s" % (one, FOLDER)
            if os.path.isdir(seen):
                return seen
    except OSError:
        pass
    return FOLDER


def read(folder, ask):
    def forgetting():
        return os.path.lexists(os.path.join(folder, FORGETS))
    if forgetting():
        return {"why": "forget"}
    try:
        names = sorted((begun_ms(int(m.group(1))), m.group(0)) for m in map(FILE.match, os.listdir(folder)) if m)
    except OSError:
        return {"why": "no_record"}
    files, size = [], 0
    try:
        if ask.get("at_ms") is None:
            ask = dict(ask, at_ms=when(folder, names, ask["id"]))
            if ask["at_ms"] is None:
                return {"why": "forget" if forgetting() else "not_there"}
        hour = ask["at_ms"] // HOUR_MS
        for one in (hour, hour - 1, hour + 1):      # a thing can begin before the hour, and end after it
            opened = [(begun, open(os.path.join(folder, name), "rb")) for begun, name in names if begun // HOUR_MS == one]
            files += opened
            size += sum(os.fstat(f.fileno()).st_size for _, f in opened)
            if size > READ_MOST:
                if one == hour:
                    return {"why": "too_much"}
                for _, f in opened:
                    files.pop()[1].close()
                break
        if not files:
            return {"why": "not_there"}
        out = one_thing(Marks([f for _, f in sorted(files, key=lambda x: x[0])]), ask)
        # a forget while it was read: the mark is there, or the files are gone
        if forgetting() or any(os.fstat(f.fileno()).st_nlink == 0 for _, f in files):
            return {"why": "forget"}
        return out
    except FileNotFoundError:
        return {"why": "forget"}
    finally:
        for _, f in files:
            f.close()


if __name__ == "__main__":
    print(json.dumps(read(folder(), json.loads(sys.stdin.buffer.readline())), separators=(",", ":")), flush=True)
