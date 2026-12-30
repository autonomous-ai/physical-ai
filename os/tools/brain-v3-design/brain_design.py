#!/usr/bin/env python3
"""The Brain v3 design as data: every topic's and every ask's links, read from the design's own tables.

Reads, from a checkout:
  os/docs/brain-v3-contract.md   its topics table and its services table: kinds, shapes, who writes,
                                 who reads, who serves, who calls
  os/docs/brain-v3.md            section 3's table of programs: each program's status and role, and
                                 every topic and ask in and out, with the design's own words
                                 "not yet", "later" and "today"
and gives the programs, and each topic's and each service's links, one per writer and reader (or caller
and provider), each with a flag:
  design   the design expects it now
  awaited  the design itself says "not yet" or "later": its absence on a lamp is expected
  today    the design names it as how today's code does it, not as the design
and where it was read ("contract", "table"). Nothing is typed in by hand here: every program, topic and
link comes from those two tables. A cell this script cannot read is listed under "warnings", so a change
to the docs it does not understand is seen, not dropped.

A kept topic's value may be read when it's needed, so the bus shows no reader. For each link of a kept
topic, `named` says whether the reader's own code names the topic: its name in quotes, or a pai-msgs
type whose `TOPIC` it is, on a line that is neither a comment nor a test (os/crates/*, the crate whose
Cargo.toml names the program, and each library that only this crate links). It is None when the checkout
has no crate for the reader.

  python3 -I os/tools/brain-v3-design/brain_design.py            # this checkout's design, as a list
  python3 -I os/tools/brain-v3-design/brain_design.py --json     # as JSON
  python3 -I os/tools/brain-v3-design/brain_design.py --repo DIR # another checkout's
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
CONTRACT = "os/docs/brain-v3-contract.md"
NOTES = "os/docs/contract"    # the contract's changes, one 0.NN.md each
CRATES = "os/crates"
MSGS = "os/crates/msgs/src"
DESIGN = "os/docs/brain-v3.md"

TICK = re.compile(r"`([^`]+)`")
PROG = re.compile(r"^pai-[a-z]+$")
TOPIC = re.compile(r"^[a-z][a-z0-9_]*(?:/[a-z][a-z0-9_]*)+$")
# the design's words for "not now": a link so marked is awaited
AWAIT = re.compile(r"^(?:not yet|later|neither)\b|\bno sense reads it yet\b|\bneither reads it yet\b|\bnot yet published\b")
NOT_SERVED = re.compile(r"\bnot yet served\b|\bnothing serves it yet\b")
GROUPS_KEPT = ("every sense", "every program")          # named once, never drawn as one link per program
RANK = {"today": 0, "design": 1, "awaited": 2}

warnings = []


def warn(where, text):
    warnings.append({"where": where, "text": text})


def cells(row):
    """A markdown table row's cells; a `\\|` inside a cell is not a border."""
    row = row.strip()
    if row.startswith("|"):
        row = row[1:]
    if row.endswith("|"):
        row = row[:-1]
    return [c.strip().replace("\\|", "|") for c in re.split(r"(?<!\\)\|", row)]


def table_after(lines, header_start):
    """The rows of the first table whose header row begins with `header_start`."""
    for i, line in enumerate(lines):
        if line.startswith(header_start):
            rows = []
            for row in lines[i + 2:]:
                if not row.startswith("|"):
                    break
                rows.append(cells(row))
            return rows
    raise ValueError("no table starting %r" % header_start)


def without_asides(text):
    """"`pai-world`, for `self.light`, which `pai-thought` and `pai-mind` tell": the last two are no ends of the topic."""
    return re.sub(r"\bwhich `pai-[a-z]+`(?:(?:,| and) `pai-[a-z]+`)*", "which", text)


def split_top(text, seps):
    """`text` split at the first of `seps` outside parentheses: (head, sep, tail)."""
    depth = 0
    for i, ch in enumerate(text):
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth = max(0, depth - 1)
        elif depth == 0:
            for sep in seps:
                if text.startswith(sep, i):
                    return text[:i], sep, text[i + len(sep):]
    return text, "", ""


def split_all(text, pattern):
    """`text` split at every match of `pattern` outside parentheses."""
    out, depth, start, i = [], 0, 0, 0
    text = without_asides(text)
    rx = re.compile(pattern)
    while i < len(text):
        ch = text[i]
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth = max(0, depth - 1)
        elif depth == 0:
            m = rx.match(text, i)
            if m and m.end() > i:
                out.append(text[start:i])
                start = i = m.end()
                continue
        i += 1
    out.append(text[start:])
    return [x.strip() for x in out if x.strip()]


def parens(text):
    """The text inside each top-level pair of parentheses."""
    out, depth, start = [], 0, None
    for i, ch in enumerate(text):
        if ch == "(":
            if depth == 0:
                start = i + 1
            depth += 1
        elif ch == ")" and depth:
            depth -= 1
            if depth == 0:
                out.append(text[start:i].strip())
    return out


def names_in(text):
    """Programs and the design's group words in a piece of text, in order."""
    found = []
    text = without_asides(text)
    for m in re.finditer(r"`([^`]+)`|(every actor|every sense|every program|the choice|the bridge|the why tool)", text):
        if m.group(1) and PROG.match(m.group(1)):
            found.append(m.group(1))
        elif m.group(2):
            found.append(m.group(2))
    return found


class Design:
    def __init__(self):
        self.programs = {}
        self.topics = {}
        self.services = {}
        self.groups = {}
        self.contract_version = self.contract_date = None

    def topic(self, name):
        return self.topics.setdefault(name, {"contract": False, "kind": None, "cadence": None, "shape": None,
                                             "new": False, "links": [], "fans": [], "writers_only": [],
                                             "readers_only": [], "notes": []})

    def service(self, name):
        return self.services.setdefault(name, {"contract": False, "shape": None, "new": False, "links": [],
                                               "providers": [], "notes": []})

    # -- links ---------------------------------------------------------------------------------------
    @staticmethod
    def merge(entry, flag, src, note, via=None):
        # awaited (the design's own "not yet") outranks design, design outranks today
        if RANK[flag] > RANK[entry["flag"]]:
            entry["flag"] = flag
        if src not in entry["from"]:
            entry["from"].append(src)
        if note and note not in entry["notes"]:
            entry["notes"].append(note)
        if via:
            entry["via"] = via

    def expand(self, names):
        out = []
        for n in names:
            if n in self.groups:
                out.extend(self.groups[n])
            else:
                out.append(n)
        return out

    def link(self, topic, w, r, flag, src, note=None):
        """A topic's link from writer `w` to reader `r` (group words expanded where the design lists them)."""
        t = self.topic(topic)
        for ww in self.expand([w]):
            for rr in self.expand([r]):
                if rr in GROUPS_KEPT or rr in ("the bridge", "the why tool"):
                    self.fan(t, ww, rr, flag, src, note)
                    continue
                if not PROG.match(ww) or not PROG.match(rr):
                    warn("link %s" % topic, "%s -> %s" % (ww, rr))
                    continue
                if ww == rr:
                    continue
                for e in t["links"]:
                    if e["w"] == ww and e["r"] == rr:
                        self.merge(e, flag, src, note)
                        break
                else:
                    t["links"].append({"w": ww, "r": rr, "flag": flag, "from": [src], "notes": [note] if note else []})

    def fan(self, t, w, group, flag, src, note):
        for f in t["fans"]:
            if f["w"] == w and f["group"] == group:
                self.merge(f, flag, src, note)
                return
        t["fans"].append({"w": w, "group": group, "flag": flag, "from": [src], "notes": [note] if note else []})

    def end(self, topic, side, p, flag, src, note=None):
        """One end with no other end named ("today also `x`"): links are made at the end, to the design's
        own other ends."""
        t = self.topic(topic)
        lst = t["writers_only" if side == "w" else "readers_only"]
        for e in lst:
            if e["p"] == p:
                self.merge(e, flag, src, note)
                return
        lst.append({"p": p, "flag": flag, "from": [src], "notes": [note] if note else []})

    def ask(self, service, caller, provider, flag, src, note=None, via=None):
        s = self.service(service)
        for c in self.expand([caller]):
            for p in self.expand([provider]) if provider else [None]:
                if c == "the bridge":
                    if "today also called by the bridge" not in s["notes"]:
                        s["notes"].append("today also called by the bridge")
                    continue
                for e in s["links"]:
                    if e["c"] == c and e["p"] == p:
                        self.merge(e, flag, src, note, via)
                        break
                else:
                    e = {"c": c, "p": p, "flag": flag, "from": [src], "notes": [note] if note else []}
                    if via:
                        e["via"] = via
                    s["links"].append(e)

    def provide(self, service, p, flag, src, note=None):
        s = self.service(service)
        for e in s["providers"]:
            if e["p"] == p:
                self.merge(e, flag, src, note)
                return
        s["providers"].append({"p": p, "flag": flag, "from": [src], "notes": [note] if note else []})

    # -- the contract ----------------------------------------------------------------------------------
    def read_contract(self, text):
        lines = text.splitlines()
        rows = table_after(lines, "| Name | Kind |")
        for r in rows:                                   # "every actor: `pai-voice`, ...": the group, named once
            for c in r[2:4]:                             # up to the first ";": a writer after it is no actor
                g = re.match(r"every actor:\s*([^;]*)", c)
                if g:
                    self.groups["every actor"] = [p for p in TICK.findall(g.group(1)) if PROG.match(p)]
        for r in rows:
            if len(r) < 5:
                warn("contract topics", " | ".join(r))
                continue
            names = [x for x in TICK.findall(r[0]) if TOPIC.match(x)]
            kind = "kept" if r[1].startswith("kept") else ("event" if r[1].startswith("event") else None)
            if kind is None:
                warn("contract kind", r[1])
            cadence = r[1].split(";", 1)[1].strip() if ";" in r[1] else None
            # a cell naming two topics' readers gives them in the same order, split by ";"
            readers = [x.strip() for x in r[3].split(";")] if len(names) > 1 and r[3].count(";") == len(names) - 1 else [r[3]] * len(names)
            shapes = split_shapes(r[4], len(names))
            for i, name in enumerate(names):
                t = self.topic(name)
                t.update({"contract": True, "kind": kind, "cadence": cadence, "shape": shapes[i], "new": True})
                ws = self.contract_ends(r[2], "writers of " + name)
                rs = self.contract_ends(readers[i], "readers of " + name)
                if re.search(r"\balone\b", readers[i]):
                    t["notes"].append("read by %s alone" % ", ".join(p for p, _ in rs))
                for w, wl in ws:
                    for rd, rl in rs:
                        self.link(name, w, rd, "awaited" if (wl or rl) else "design", "contract",
                                  note="later" if (wl or rl) else None)
        for r in table_after(lines, "| Name | Provided by |"):
            if len(r) < 4:
                warn("contract services", " | ".join(r))
                continue
            for name in [x for x in TICK.findall(r[0]) if TOPIC.match(x)]:
                s = self.service(name)
                s["contract"] = True
                if r[1].strip() == "as today":
                    s["notes"].append("as today: its provider and callers are the table of programs'")
                    continue
                s["shape"], s["new"] = r[3], True
                ps = self.contract_ends(r[1], "providers of " + name)
                cs = self.contract_ends(r[2], "callers of " + name)
                for p, pl in ps:
                    self.provide(name, p, "awaited" if pl else "design", "contract")
                    for c, cl in cs:
                        self.ask(name, c, p, "awaited" if (pl or cl) else "design", "contract")

    def contract_ends(self, cell, where):
        """[(program or group word, later?)] of one contract cell."""
        cell = re.sub(r"^every actor:\s*", "", cell)
        out = []
        for part in split_all(cell, r",\s*|;\s*|\s+and\s+"):
            later = bool(re.search(r"\(later\)", part))
            head = re.sub(r"\(.*$", "", part).strip()
            progs = names_in(head)
            for p in progs:
                if p != "the choice":
                    out.append((p, later))
                    continue
                # "The choice" is the program whose role in the table of programs is the choice
                # (`pai-choice` since #11980), read before the contract.
                if not self.groups.get("the choice"):
                    warn("contract " + where, "no program in the table is the choice")
                out.extend((q, later) for q in self.groups.get("the choice", []))
            j = re.search(r"needs join later, from `(pai-[a-z]+)`", part)
            if j:
                out.append((j.group(1), True))
            if not progs and not j and head not in ("",):
                warn("contract " + where, part)
        return out

    # -- the table of programs -----------------------------------------------------------------------
    def read_programs(self, text):
        self.rows = table_after(text.splitlines(), "| Program | Status |")
        for r in self.rows:
            names = TICK.findall(r[0]) if r else []
            if len(r) < 5 or not names or not PROG.match(names[0]):
                warn("design table", " | ".join(r))
                continue
            role = r[0].split("<br>", 1)[1].strip() if "<br>" in r[0] else ""
            self.programs[names[0]] = {"role": role, "status": r[1].strip(), "hw_in": [], "hw_out": [], "notes": []}
        for p, d in self.programs.items():
            if d["role"].startswith("the choice"):
                self.groups["the choice"] = [p]

    def read_design(self):
        for r in self.rows:
            prog = TICK.findall(r[0])[0] if len(r) >= 5 and TICK.findall(r[0]) else None
            if prog not in self.programs:
                continue
            for way, col in (("in", 2), ("out", 3)):
                for line in r[col].split("<br>"):
                    self.design_line(prog, way, line.strip())
            for line in r[4].split("<br>"):
                if line.strip():
                    self.service_line(prog, line.strip())

    def design_line(self, prog, way, line):
        if not line:
            return
        where = "%s %s" % (prog, way)
        if line.startswith("today also"):
            return self.today_also(prog, way, line[len("today also"):].strip(" :"))
        if line.startswith("(") or "`" not in line:
            if "(hardware)" in line:
                self.programs[prog]["hw_in" if way == "in" else "hw_out"].append(line.replace("(hardware)", "").strip())
            else:
                self.programs[prog]["notes"].append(line.strip().strip("()"))
            return
        several = re.match(r"((?:`[^`]+`\s*,\s*)+)(`[^`]+`.*)$", line)
        if several and all(TOPIC.match(x) for x in TICK.findall(several.group(1))):
            # "`gate/senses`, `gate/hold` (new) from `pai-gate`": each topic has the line's other end
            last = re.sub(r"^`[^`]+`", "", several.group(2))
            for x in TICK.findall(several.group(1)):
                self.design_line(prog, way, "`%s`%s" % (x, last))
            line = several.group(2)
        m = re.match(r"`([^`]+)`((?:\s*\((?:ask|new)\))*)\s*(.*)$", line)
        if not m or not TOPIC.match(m.group(1)):
            warn(where, line)
            return
        name, marks, rest = m.group(1), m.group(2), m.group(3).strip()
        is_ask, new = "(ask)" in marks, "(new)" in marks
        d = re.match(r"(from|to)\s+(.*)$", rest)
        if not d:
            warn(where, line)
            return
        main, sep, tail = split_top(d.group(2), [" (", ": "])
        notes = parens("(" + tail) if sep == " (" else []
        if sep == ": ":
            notes.append(tail.strip())
        elif sep == " (":
            after = re.sub(r"^\([^()]*(?:\([^()]*\)[^()]*)*\)", "", "(" + tail).strip(" :")
            if after:
                notes.append(after)
        awaited_all = any(AWAIT.search(n) for n in notes)
        via = "socket" if any(n == "by its socket" for n in notes) else None
        note = "; ".join(notes) or None
        for gi, g in enumerate(split_all(main, r";\s*")):
            g = re.sub(r"^(to|from|by)\s+", "", g)
            awaited = awaited_all or bool(re.search(r"\bnot yet\s*$", g))
            progs = names_in(g)
            if not progs:
                warn(where, line)
                continue
            flag = "awaited" if awaited else "design"
            if is_ask:
                # an ask is listed under the program that carries it out (to `x`) or answers it (from `x`)
                s = self.service(name)
                s["new"] = s["new"] or new
                served_late = any(NOT_SERVED.search(n) for n in notes)
                for p in progs:
                    self.provide(name, p, "awaited" if served_late else "design", "table",
                                 note="nothing serves it yet" if served_late else None)
                    self.ask(name, prog, p, "design" if served_late else flag, "table", note=note, via=via)
            else:
                self.topic(name)["new"] |= new
                for p in progs:
                    if way == "in":
                        self.link(name, p, prog, flag, "table", note=note)
                    else:
                        self.link(name, prog, p, flag, "table", note=note)
        for n in notes:
            self.today_note(prog, way, name, n, is_ask)

    def today_note(self, prog, way, name, note, is_ask):
        """The words after "today" in a note: who does it today."""
        m = re.search(r"\btoday\b(.*)$", note)
        if not m:
            return
        text = m.group(1)
        topics = [x for x in TICK.findall(text) if TOPIC.match(x)]
        progs = [x for x in TICK.findall(text) if PROG.match(x)]
        if topics:
            # "today `attention/focus` to `pai-world`", "today `expression/light`, which nothing reads":
            # another topic does the job today
            for x in topics:
                self.end(x, "w", prog, "today", "table", note="today, instead of " + name)
                for p in progs:
                    self.link(x, prog, p, "today", "table", note="today, instead of " + name)
            return
        if is_ask or text.strip().startswith("by"):
            for p in progs:
                self.ask(name, p, None, "today", "table", note="today")
            return
        if re.search(r"\bread", text) or "draws" in text:
            for p in progs:
                if not (p == "pai-mind" and "obeys" in text):
                    self.end(name, "r", p, "today", "table", note="today")
        elif re.search(r"\bfrom\b|makes it|made by|says|'s\b", text):
            for p in progs:
                self.end(name, "w", p, "today", "table", note="today")

    def today_also(self, prog, way, text):
        """ "today also ..." lines: what a program does today that the design does not give it."""
        found = False
        for m in re.finditer(r"`([^`]+)`((?:\s*\((?:ask|new)\))*)(?:\s+(from|to)\s+`(pai-[a-z]+)`)?", text):
            name, marks, peer = m.group(1), m.group(2) or "", m.group(4)
            if not TOPIC.match(name):
                continue
            found = True
            if "(ask)" in marks:
                self.ask(name, prog, peer, "today", "table", note="today also")
                if peer:
                    self.provide(name, peer, "today", "table", note="today also")
            elif way == "in":
                if peer:
                    self.link(name, peer, prog, "today", "table", note="today also")
                else:
                    self.end(name, "r", prog, "today", "table", note="today also")
            else:
                if peer:
                    self.link(name, prog, peer, "today", "table", note="today also")
                else:
                    self.end(name, "w", prog, "today", "table", note="today also")
        if not found:
            warn("%s %s today also" % (prog, way), text)

    def service_line(self, prog, line):
        m = re.match(r"`([^`]+)`((?:\s*\((?:ask|new)\))*)\s*called by\s+(.*)$", line)
        if not m or not TOPIC.match(m.group(1)):
            warn("%s serves" % prog, line)
            return
        name, marks, body = m.group(1), m.group(2), m.group(3)
        s = self.service(name)
        s["new"] |= "(new)" in marks
        main, sep, tail = split_top(body, [" ("])
        notes = parens("(" + tail) if sep else []
        served_late = any(NOT_SERVED.search(n) for n in notes)
        self.provide(name, prog, "awaited" if served_late else "design", "table",
                     note="not yet served" if served_late else None)
        awaited_all = any(AWAIT.search(n) and not NOT_SERVED.search(n) for n in notes)
        for g in split_all(main, r";\s*"):
            g = re.sub(r"^by\s+", "", g)
            awaited = awaited_all or bool(re.search(r"\bnot yet\s*$", g))
            for piece in split_all(g, r",\s*"):
                for c in names_in(re.sub(r"\(.*$", "", piece)):
                    self.ask(name, c, prog, "awaited" if awaited else "design", "table",
                             note="; ".join(notes) or None, via="socket" if "(by its socket)" in piece else None)
        for n in notes:
            mm = re.search(r"\btoday\b(.*)$", n)
            if mm:
                for c in names_in(mm.group(1)):
                    self.ask(name, c, prog, "today", "table", note="today")
            elif n != "by its socket" and n not in s["notes"]:
                s["notes"].append(n)

    # -- the ends with no other end named, made into links -------------------------------------------
    def finish(self):
        for name, t in self.topics.items():
            design_w = sorted({e["w"] for e in t["links"] if e["flag"] != "today"} | {f["w"] for f in t["fans"]})
            design_r = sorted({e["r"] for e in t["links"] if e["flag"] != "today"})
            for e in t["writers_only"]:
                for r in design_r or []:
                    self.link(name, e["p"], r, "today", "table", note="; ".join(e["notes"]) or "today")
            for e in t["readers_only"]:
                for w in design_w:
                    self.link(name, w, e["p"], "today", "table", note="; ".join(e["notes"]) or "today")
            writers = {e["w"] for e in t["links"]} | {f["w"] for f in t["fans"]} | {e["p"] for e in t["writers_only"]}
            readers = {e["r"] for e in t["links"]} | {e["p"] for e in t["readers_only"]}
            today_only = all(e["flag"] == "today" for e in t["links"] + t["writers_only"] + t["readers_only"])
            if not writers:
                warn("no writer", name)
            if not readers and not t["fans"] and not today_only:
                warn("no reader", name)
            if not readers and today_only:
                t["notes"].append("the design says nothing reads it")
        for name, s in self.services.items():
            provs = [p["p"] for p in s["providers"] if p["flag"] != "today"] or [p["p"] for p in s["providers"]]
            for e in s["links"]:
                if e["p"] is None:
                    e["p"] = provs[0] if provs else None
            if not provs:
                warn("no provider", name)
        for p in self.groups.get("every actor", []):
            if p not in self.programs:
                warn("group", "every actor names %s, which the table of programs does not" % p)


def split_shapes(cell, n):
    """A shape cell for two topics: the first code span is the first topic's, the rest the second's."""
    if n == 1:
        return [cell]
    spans = re.findall(r"`[^`]*`", cell)
    if len(spans) >= n:
        return spans[:n - 1] + [cell[cell.find(spans[n - 1]):]]
    return [cell] * n


def git(repo, *args):
    try:
        return subprocess.run(["git", "-C", repo] + list(args), capture_output=True, text=True, timeout=20).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return ""


# The allow lists in code: a reader that takes a topic only from named units
# (`subscribe_from`). Each must be the list the contract's row gives that reader,
# "`reader` (only from the units it names: ...)", and every unit on it the topic's
# writer by the contract. A new allow list gets a line here.
ALLOW_LISTS = [
    ("act/progress", "pai-mind", "os/crates/msgs/src/act_progress.rs", "WRITERS"),
    ("body/gaze_command", "pai-body", "os/crates/body/src/targets.rs", "GAZE"),
    ("body/gaze_command", "pai-thought", "os/crates/thought/src/turning.rs", "SENDERS"),
    ("gate/senses", "pai-hear", "os/crates/msgs/src/brain_world.rs", "WRITERS"),
]


def allow_list_drift(repo=REPO, lists=None):
    """Each way an allow list in code differs from the contract's rows, as text; [] when none."""
    with open(os.path.join(repo, CONTRACT), encoding="utf-8") as fh:
        rows = table_after(fh.read().splitlines(), "| Name | Kind |")
    out = []
    for topic, reader, path, const in ALLOW_LISTS if lists is None else lists:
        row = next((r for r in rows if len(r) >= 4 and topic in TICK.findall(r[0])), None)
        if row is None:
            out.append("%s: no row in the contract" % topic)
            continue
        writers = {p for p in TICK.findall(row[2]) if PROG.match(p)}
        m = re.search(r"`%s` \(only from the units it names: ([^)]*)\)" % re.escape(reader), row[3])
        named = {p for p in TICK.findall(m.group(1)) if PROG.match(p)} if m else None
        with open(os.path.join(repo, path), encoding="utf-8") as fh:
            code = fh.read()
        block = re.search(r"const %s: &\[[^\]]*Writer\] = &\[(.*?)\];" % re.escape(const), code, re.S)
        if block is None:
            out.append("%s: %s has no allow list %s" % (topic, path, const))
            continue
        # a unit by name, or a `const NAME: Writer = Writer::new("pai-x.service", ..)` named in the list
        alone = dict(re.findall(r'const ([A-Z_]+): Writer = Writer::new\("(pai-[a-z]+)\.service"', code))
        units = set(re.findall(r'Writer::new\("(pai-[a-z]+)\.service"', block.group(1)))
        units |= {alone[n] for n in re.findall(r"\b([A-Z_]+)\b", block.group(1)) if n in alone}
        if named is None:
            out.append("%s: the contract's row doesn't say %s takes it only from named units" % (topic, reader))
        elif units != named:
            out.append("%s: %s's %s takes it from %s, the contract's row from %s"
                       % (topic, reader, const, sorted(units), sorted(named)))
        for u in sorted(units - writers):
            out.append("%s: %s's %s takes it from %s, which the contract doesn't name as a writer"
                       % (topic, reader, const, u))
    return out


def newest_note(repo):
    """The contract's version: its highest numbered note, 0.100 after 0.99; None without one."""
    try:
        names = os.listdir(os.path.join(repo, NOTES))
    except FileNotFoundError:
        return None
    numbers = [m.group(1) for m in (re.fullmatch(r"([0-9]+\.[0-9]+)\.md", n) for n in names) if m]
    return max(numbers, key=lambda n: [int(x) for x in n.split(".")], default=None)


def design(repo=REPO):
    """The design of the checkout at `repo`."""
    del warnings[:]
    texts = {}
    for f in (CONTRACT, DESIGN):
        with open(os.path.join(repo, f), encoding="utf-8") as fh:
            texts[f] = fh.read()
    d = Design()
    d.read_programs(texts[DESIGN])      # programs and roles first: "the choice" is a role
    d.read_contract(texts[CONTRACT])    # the contract names "every actor"
    d.contract_version = newest_note(repo)
    d.contract_date = git(repo, "log", "-1", "--format=%cs", "--", CONTRACT, NOTES) or None
    d.read_design()
    d.finish()
    for t in d.topics.values():
        del t["writers_only"], t["readers_only"]
        t["links"].sort(key=lambda e: (e["w"], e["r"]))
    mark_named(repo, d.topics)
    return {
        "source": {"commit": git(repo, "rev-parse", "HEAD"), "commit_date": git(repo, "log", "-1", "--format=%cI"),
                   "contract_version": d.contract_version, "contract_date": d.contract_date,
                   "files": {f: hashlib.sha256(texts[f].encode()).hexdigest()[:16] for f in texts}},
        "groups": d.groups,
        "programs": d.programs,
        "topics": dict(sorted(d.topics.items())),
        "services": dict(sorted(d.services.items())),
        "warnings": list(warnings),
    }


IMPL = re.compile(r"^\s*impl(?:<[^>]*>)?\s+([A-Z][A-Za-z0-9_]*)\b")
TOPIC_CONST = re.compile(r'const\s+TOPIC\s*:\s*&(?:\'static\s+)?str\s*=\s*(?:"([^"]+)"|([A-Z][A-Za-z0-9_]*)::TOPIC)')
CRATE_NAME = re.compile(r'^name\s*=\s*"(pai-[a-z0-9-]+)"\s*$', re.M)
# A crate's dependencies in its program (never its tests' or its build's), and each of this repository's among them.
DEPENDENCIES = re.compile(r"^\[(?:target\.[^\n]*\.)?dependencies\]\n(.*?)(?=^\[|\Z)", re.M | re.S)
CRATE_DEP = re.compile(r"^([\w-]+)\s*=\s*\{[^\n]*\bpath\s*=", re.M)


def rust_files(folder):
    for top, dirs, files in os.walk(folder):
        dirs[:] = sorted(x for x in dirs if x != "tests")
        for f in sorted(files):
            if f.endswith(".rs") and f != "tests.rs" and not f.endswith("_test.rs"):
                yield os.path.join(top, f)


def code_lines(folder):
    """A crate's code: its lines that are neither comments nor tests. After `#[cfg(test)]`, an item on one
    line (`mod tests;`) is passed over, and an item with a body ends the file's code."""
    lines = []
    for f in rust_files(folder):
        with open(f, encoding="utf-8", errors="replace") as fh:
            test = False
            for line in fh:
                s = line.strip()
                if s.startswith("#[cfg(test)]"):
                    test = True
                    continue
                if test and s.endswith(";"):
                    test = False
                    continue
                if test and not s.startswith("#[") and not s.startswith("//"):
                    break
                if not s.startswith("//"):
                    lines.append(line)
    return lines


def topic_types(repo):
    """{topic: pai-msgs types}: each type whose `TOPIC` is the topic, or another type's `TOPIC` that is."""
    types, aliases = {}, []
    for f in rust_files(os.path.join(repo, MSGS)):
        named = None
        with open(f, encoding="utf-8", errors="replace") as fh:
            for line in fh:
                if m := IMPL.match(line):
                    named = m.group(1)
                if named and (m := TOPIC_CONST.search(line)):
                    if m.group(1):
                        types.setdefault(m.group(1), set()).add(named)
                    else:
                        aliases.append((named, m.group(2)))
    for named, of in aliases:
        for kinds in types.values():
            if of in kinds:
                kinds.add(named)
    return types


def crates(repo):
    """{program: the src folders of its code}, from each crate's Cargo.toml: its own (its package or one of
    its binaries), and each library that no other crate links, as the ring's loop is the voice's code."""
    found, linked, libraries = {}, {}, {}
    root = os.path.join(repo, CRATES)
    for c in sorted(os.listdir(root)) if os.path.isdir(root) else []:
        folder = os.path.join(root, c)
        try:
            with open(os.path.join(folder, "Cargo.toml"), encoding="utf-8") as fh:
                text = fh.read()
        except OSError:
            continue
        names, src = CRATE_NAME.findall(text), os.path.join(folder, "src")
        for name in names:
            found.setdefault(name, [src])
        if names and "[[bin]]" not in text and not any(os.path.exists(os.path.join(src, b)) for b in ("main.rs", "bin")):
            libraries[names[0]] = src
        for table in DEPENDENCIES.findall(text):
            for name in CRATE_DEP.findall(table):
                linked.setdefault(name, set()).update(names[:1])
    for name, src in libraries.items():
        if len(users := linked.get(name, set())) == 1:
            found[min(users)].append(src)
    return found


def mark_named(repo, topics):
    """Each kept topic's links get `named`: whether the reader's own code names the topic (None: no crate)."""
    kept = {name: t for name, t in topics.items() if t["kind"] == "kept"}
    if not kept:
        return
    types, where, read = topic_types(repo), crates(repo), {}
    for name, t in kept.items():
        words = [re.compile(r'"%s"' % re.escape(name))] + [re.compile(r"\b%s\b" % x) for x in sorted(types.get(name, ()))]
        for e in t["links"]:
            if e["r"] not in where:
                e["named"] = None
                continue
            if e["r"] not in read:
                read[e["r"]] = [line for folder in where[e["r"]] for line in code_lines(folder)]
            e["named"] = any(w.search(line) for line in read[e["r"]] for w in words)


def links_to_judge(out):
    """The topics' links the design expects of a lamp, for a check on one: [[topic, writer, reader, flag,
    kept, named]...], without those that only say how today's code does it. `named`: a kept topic's
    reader's code names it (see the top)."""
    return [[name, e["w"], e["r"], e["flag"], t["kind"] == "kept", e.get("named") is True]
            for name, t in out["topics"].items() for e in t["links"] if e["flag"] != "today"]


def listed(out):
    """The design as lines of text."""
    def fl(e):
        return "" if e["flag"] == "design" else "[" + e["flag"] + "]"
    rows = []
    for name, t in out["topics"].items():
        rows.append("%-21s %-5s %s%s" % (name, t["kind"] or "-", "  ".join("%s>%s%s" % (e["w"][4:], e["r"][4:], fl(e)) for e in t["links"]),
                                         "".join("  %s>{%s}%s" % (f["w"][4:], f["group"], fl(f)) for f in t["fans"])))
    for name, s in out["services"].items():
        rows.append("%-21s ask   %s   served by %s" % (
            name, "  ".join("%s>%s%s%s" % (e["c"][4:], (e["p"] or "?")[4:], fl(e), "{socket}" if e.get("via") else "") for e in s["links"]),
            ", ".join(p["p"] + fl(p) for p in s["providers"])))
    rows += ["WARNING %s: %s" % (w["where"], w["text"]) for w in out["warnings"]]
    rows.append("%d programs, %d topics (%d links), %d services, %d warnings; contract %s, commit %s" % (
        len(out["programs"]), len(out["topics"]), sum(len(t["links"]) for t in out["topics"].values()), len(out["services"]),
        len(out["warnings"]), out["source"]["contract_version"], out["source"]["commit"][:10]))
    return rows


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--repo", default=REPO, help="the checkout to read (default: this one)")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args(argv)
    out = design(os.path.abspath(args.repo))
    print(json.dumps(out, indent=1) if args.json else "\n".join(listed(out)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
