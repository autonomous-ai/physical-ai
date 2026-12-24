# record_loop.py: one thing out of the day's record (contract 0.124), read on the robot for serve.py and printed.
#
# It is sent on standard input (serve.py's RECORD_COMMAND: its length on one line, then itself), then the ask, one line of
# JSON: {"id": ID, "at_ms": T} is the thing that id is of, and {"at_ms": T} alone the thing nearest that time. It runs once,
# as root since the record is `pai-memory`'s alone, at the lowest priority, and only when a person opened that moment.
# It writes nothing on the robot. What it prints is one line, for the page on the computer's loopback:
#   {"id": ..., "rows": [row, ...], "parts": {hash: text}, "before_ms": T, "after_ms": T}     before and after: the times
#                                                                                         of the things next to it
#   {"why": "forget" | "no_record" | "not_there" | "too_much"}                            nothing to show, and why
#
# A thing is all that hangs together by its ids: a line someone said, the decision made of it, its acts and how each
# ended. The rule is os/crates/memory/src/day_read.rs's (issue 12857, Quiet 2).
import json
import os
import re
import sys

FOLDER = "/var/lib/pai-memory/Record"
FORGETS = "forgets"                         # there while a forget isn't finished: nothing is shown
FILE = re.compile(r"^day\.(\d{10})\.jsonl$")
HOUR_MS = 3600 * 1000
LOOSE = ("voice", "light", "stop")          # not ids: each such row is a thing of its own
READ_MOST = 64 << 20                        # bytes of the hour files read for one ask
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


class Marks:
    """Where each row and part is, and what each came from: the rows themselves are read again only for the one shown."""

    def __init__(self, files):
        self.files, self.rows, self.parts, self.up = files, [], {}, {}
        for n, f in enumerate(files):
            at = 0
            for line in f:
                here, at = (n, at, len(line)), at + len(line)
                try:
                    row = json.loads(line)
                except ValueError:                  # the last line, half written or cut by a power loss
                    continue
                if isinstance(row, dict):
                    self.add(row, here)
        ids = {i for i, _, _ in self.rows}
        # what no row is of ties nothing together: a face's track begins many steps, for hours
        self.up = {i: up for i, up in self.up.items() if up in ids}
        for i in ids - set(self.up):
            cut = i.rfind("-")
            while cut > 0:                          # an act's id begins with that of what asked it
                if i[:cut] in ids:
                    self.up[i] = i[:cut]
                    break
                cut = i.rfind("-", 0, cut)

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
        self.rows.append((i, at_ms, here))

    def root(self, i):
        seen = []
        while i in self.up and i not in seen:
            seen.append(i)
            i = self.up[i]
        return min(seen[seen.index(i):]) if i in seen else i       # a ring: the same one wherever it is come at

    def line(self, here):
        f = self.files[here[0]]
        f.seek(here[1])
        return json.loads(f.read(here[2]))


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
    if ask.get("id"):
        i = marks.root(ask["id"])
        if i not in things:
            return {"why": "not_there"}
    else:
        i = min(first, key=lambda x: (abs(first[x] - ask["at_ms"]), x))
    order = sorted(first, key=lambda x: (first[x], x))
    n = order.index(i)
    out = {"id": i, "rows": [], "parts": {}, "before_ms": first[order[n - 1]] if n else None,
           "after_ms": first[order[n + 1]] if n + 1 < len(order) else None}
    left = SEND_MOST
    for _, here in things[i]:
        row, named = marks.line(here), []
        parts_of(row.get("words"), named)
        texts = {}
        for name in named:
            if name not in out["parts"] and (here[0], name) in marks.parts:
                texts[name] = marks.line(marks.parts[(here[0], name)]).get("text")
        size = here[2] + sum(len(t) for t in texts.values() if isinstance(t, str))
        if size > left:
            row.pop("words", None)
            row["too_long"] = True
        else:
            left -= size
            out["parts"].update(texts)
        out["rows"].append(row)
    return out


def read(folder, ask):
    def forgetting():
        return os.path.lexists(os.path.join(folder, FORGETS))
    if forgetting():
        return {"why": "forget"}
    try:
        hours = {int(m.group(1)): m.group(0) for m in map(FILE.match, os.listdir(folder)) if m}
    except OSError:
        return {"why": "no_record"}
    hour, files, size = ask["at_ms"] // HOUR_MS, [], 0
    try:
        for one in (hour, hour - 1, hour + 1):      # a thing can begin before the hour, and end after it
            if one not in hours:
                continue
            f = open(os.path.join(folder, hours[one]), "rb")
            files.append((one, f))
            size += os.fstat(f.fileno()).st_size
            if size > READ_MOST:
                if one == hour:
                    return {"why": "too_much"}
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
    print(json.dumps(read(FOLDER, json.loads(sys.stdin.buffer.readline())), separators=(",", ":")), flush=True)
