#!/usr/bin/env python3
"""Counts, from what play.py kept, whether every message reached every reader: count.py FOLDER [--json OUT] | count.py --sum OUT... --build SHA

A message is right when each reader that listened as it was sent took it whole: once, in order, and within 200 ms (bus.md asks a reader to look
at least that often) or its own lifespan when that is shorter. A question to a service is right when its asker took its answer before
the limit the asker gave. What a program that was being ended had not taken yet is no loss of the bus's, and is said apart."""

import argparse
import base64
import collections
import io
import json
import os
import re
import sys
import tarfile

# The page's rows, in its order. A row that ends in `/` is each topic below it.
TOPICS = ("camera/image", "mic1/audio", "mic2/audio", "humans/faces/tracked", "ears/classes", "hearing/line", "name/heard", "stop/heard",
          "controls/touch", "controls/touch_state", "air/state", "body/posture", "schedule/due", "world/state", "memory/today", "memory/week",
          "memory/people/", "tasks/request", "tasks/progress", "act/request", "act/progress")
SERVICES = ("memory/recall", "search/ask")
# Whether the lamp speaks, by its voice's own word: no row, but what tells the situation.
SPEAKS = "voice/state"
LOOKS_WITHIN_S = 0.2
# So long after its program began, a writer or a reader is one that has started anew; and after it began to listen, for one that listens on and
# off, as the kit's bridge does for whoever asks it.
FRESH_S = 60.0
FRESH_SOCKET_S = 5.0
LAMP = "a lamp's own hours"
KINDS = ("quiet", "talks", "dances", "writer anew", "reader anew", LAMP)
OTHERS = ("sockets.tsv", "marks.jsonl", "rec.jsonl")
# A program of the test's own. It counts as a reader only where the lamp has none.
OWN = ("record", "lamp_bus_cli")

LINE = re.compile(r'^(\d+\.\d+) (\w+)\((.*)\) += (-?\d+)(?: (E\w+))?[^<]*(?:<([\d.]+)>)?\s*$')
OVER = re.compile(r"^(\d+\.\d+) \+\+\+ (?:exited|killed)")
HEADER = re.compile(r'\{\\"topic\\":\\"([a-z0-9_/]+)\\",\\"kind\\":\\"(\w+)\\"(.*)')
ROWS = re.compile(r'\{\\"topic\\":\\"(?:' + "|".join((*TOPICS, *SERVICES, SPEAKS)) + ")")
FIELD = {name: re.compile(r'\\"' + name + r'\\":\\?"?([^\\",}]+)') for name in ("source", "boot", "seq", "expires_ms")}
TO = re.compile(r'\\"to\\":\{\\"source\\":\\"(\w+)\\",\\"boot\\":\\"(\w+)\\",\\"seq\\":(\d+)\}(?:,\\"ok\\":(\w+))?')
BOUND = re.compile(r'(\w+\.\d+\.\d+)\.new"')
NAMED = re.compile(r'"(\w+\.\d+\.\d+)\.new", .*"\1\.sock"')
GONE = re.compile(r'"(\w+\.\d+\.\d+\.sock)"')
SOCKET = re.compile(r'(\w+)\.(\d+)\.(\d+)\.sock$')


def row_of(topic):
    for name in TOPICS:
        if topic == name or (name.endswith("/") and topic.startswith(name)):
            return name
    return topic if topic in SERVICES else None


def service_of(topic):
    name, _, end = topic.rpartition("/")
    return (name, end) if name in SERVICES and end in ("request", "reply") else None


Message = collections.namedtuple("Message", "topic boot seq")


def files(play):
    """A play's files, name and lines: from its folder, or from the archive the workflow keeps, which is never unpacked."""
    if os.path.isdir(play):
        for folder, _, names in os.walk(play):
            for name in names:
                if folder.endswith("/trace") or name in OTHERS:
                    with open(os.path.join(folder, name), errors="replace") as lines:
                        yield name, lines
        return
    with tarfile.open(play, "r|gz") as archive:
        for member in archive:
            name = os.path.basename(member.name)
            if member.isfile() and ("/trace/" in member.name or name in OTHERS):
                yield name, io.StringIO(archive.extractfile(member).read().decode(errors="replace"))


def read(play):
    """Every thread's calls, as (time, thread, call, rest): readers' sockets made, sends and receives of the rows, starts and ends."""
    events, parents, others = [], {}, {name: [] for name in OTHERS}
    for name, lines in files(play):
        if name in OTHERS:
            # Of the listener's record only the acts' own words are read.
            others[name] = [line for line in lines if name != "rec.jsonl" or '"act/progress"' in line]
            continue
        thread = int(name.rsplit(".", 1)[1])
        for line in lines:
            # Most lines are a look at an empty queue, or a topic that is no row: passed over before anything is parsed.
            words = line[18:23]
            if words.startswith(("recv", "send", "write")) and not ROWS.search(line, 0, 400):
                continue
            found = LINE.match(line)
            if not found:
                if over := OVER.match(line):
                    events.append((float(over[1]), thread, "exit", None))
                continue
            at, call, given, result, error, took = found.groups()
            at, result = float(at), int(result)
            if call.startswith("recv"):
                if result <= 0:
                    continue
                header = HEADER.search(given)
                if row_of(header[1]) or service_of(header[1]):
                    events.append((at + float(took or 0), thread, "took", (int(given.split(",", 1)[0]), header)))
            elif call.startswith("send") or call == "write":
                header = HEADER.search(given)
                if header[1] == SPEAKS:
                    events.append((at, thread, "speaks", '\\"speaking\\"' in header[3]))
                elif row_of(header[1]) or service_of(header[1]):
                    events.append((at, thread, "sent", (None, header, error)))
            elif call == "bind" and result == 0 and (name := BOUND.search(given)):
                # A reader's socket is bound as `<name>.new`, and called `<name>.sock` once it can be sent to.
                events.append((at, thread, "bound", (int(given.split(",", 1)[0]), name[1] + ".sock")))
            elif call == "linkat" and result == 0 and (name := NAMED.search(given)):
                events.append((at + float(took or 0), thread, "named", name[1] + ".sock"))
            elif call == "unlinkat" and result == 0 and (name := GONE.search(given)):
                events.append((at, thread, "gone", name[1]))
            elif call == "execve" and result == 0:
                words = re.findall(r'"((?:[^"\\]|\\.)*)"', given)
                events.append((at, thread, "program", words))
            elif call in ("clone", "clone3", "fork", "vfork") and result > 0:
                parents[result] = (thread, "CLONE_THREAD" in given)
    events.sort(key=lambda event: event[0])
    return events, parents, others


class Play:
    """One play's record, put together."""

    def __init__(self, folder):
        events, parents, self.others = read(folder)
        self.process = {}

        def process(thread):
            if thread not in self.process:
                parent, same = parents.get(thread, (None, False))
                self.process[thread] = process(parent) if same else thread
            return self.process[thread]

        self.program, self.born, self.ended = {}, {}, {}
        self.sent = {}                                     # message -> {at, source, kind, lifespan, by}
        self.to = collections.defaultdict(list)            # message -> what each send of it returned: an error or None
        self.took = collections.defaultdict(dict)          # message -> {socket, or (process, descriptor) for a service's: when}
        self.order = collections.defaultdict(list)         # (process, descriptor, topic, boot) -> [seq]
        self.answers = collections.defaultdict(list)       # (source, boot, seq) of a question -> [(time, process, ok)]
        self.bound, self.gone = {}, {}                     # socket -> when
        takers = self.takers = collections.defaultdict(set)  # message -> processes
        socket_at, self.speaks = {}, []
        for at, thread, call, rest in events:
            its = process(thread)
            if call == "program":
                names = [os.path.basename(word) for word in rest]
                name = names[0] if names else "?"
                if name == "pai-sim" and len(names) > 2:
                    name = {"hear-lines": "pai-voice (stand-in)", "scene": "senses (stand-in)", "run": "pai-sim"}.get(names[2], "pai-sim")
                self.program[its] = name
                self.born[its] = at
            elif call == "exit":
                if thread == its:
                    self.ended[its] = at
            elif call == "speaks":
                self.speaks.append((at, rest))
            elif call == "bound":
                socket_at[its, rest[0]] = rest[1]
                self.bound[rest[1]] = at
            elif call == "named":
                self.bound[rest] = at
            elif call == "gone":
                self.gone[rest] = at
            else:
                header = rest[1]
                fields = {name: found[1] for name, pattern in FIELD.items() if (found := pattern.search(header[3]))}
                if "seq" not in fields or "boot" not in fields:
                    continue
                message = Message(header[1], fields["boot"], int(fields["seq"]))
                if call == "sent":
                    if message not in self.sent:
                        to = TO.search(header[3])
                        self.sent[message] = {"at": at, "source": fields.get("source", "?"), "kind": header[2], "by": its,
                                              "lifespan": int(fields["expires_ms"]) / 1000 if "expires_ms" in fields else None,
                                              "answers": (to[1], to[2], int(to[3])) if to else None}
                    self.to[message].append(rest[2])
                else:
                    takers[message].add(its)
                    self.took[message].setdefault(socket_at.get((its, rest[0]), (its, rest[0])), at)
                    self.order[its, rest[0], message.topic, message.boot].append(message.seq)
                    to = TO.search(header[3])
                    if to:
                        self.answers[to[1], to[2], int(to[3])].append((at, its, to[4]))
        # Once the play is over every program is ended, and what is sent then is nobody's loss.
        self.last = min([events[-1][0] if events else 0.0] + [json.loads(line)["at"] for line in self.others["marks.jsonl"] if '"over"' in line])
        self.sockets()
        self.situations()

    def sockets(self):
        """Each reader's socket on each row: when it was there, and when it was gone."""
        self.listens = collections.defaultdict(dict)       # topic -> socket name -> [from, to]
        for line in self.others["sockets.tsv"]:
            at, what, topic, name = line.rstrip("\n").split("\t")
            if what == "there":
                self.listens[topic][name] = [self.bound.get(name, float(at)), float("inf")]
            elif name in self.listens[topic]:
                self.listens[topic][name][1] = float(at)
        # The folder is looked at ten times a second, and the look is stamped before it: the kernel's word on a socket's coming and going, to the
        # microsecond, goes before it.
        for names in self.listens.values():
            for name, times in names.items():
                times[1] = self.gone.get(name, times[1])

    def situations(self):
        """When it talked, by its voice's own word, when it danced, by the ends and starts told on `act/progress`, and when each program
        started anew."""
        when = {(message.boot, message.seq): said["at"] for message, said in self.sent.items() if message.topic == "act/progress"}
        self.spans, open_acts, since = [], {}, None
        for at, speaks in self.speaks:
            if speaks and since is None:
                since = at
            elif not speaks and since is not None:
                self.spans.append((since, at, "talks"))
                since = None
        for line in self.others["rec.jsonl"]:
            try:
                row = json.loads(line)
                said = json.loads(base64.b64decode(row["payload_b64"]))
            except (ValueError, KeyError):
                continue
            at = when.get((row["header"]["boot"], row["header"]["seq"]))
            if at is None:
                continue
            kind = "dances" if "dance" in said["what"] or "music" in said["what"] else None
            if said["status"] == "started":
                open_acts[said["id"]] = (at, kind)
            elif said["status"] in ("done", "failed", "stopped") and said["id"] in open_acts:
                began, kind = open_acts.pop(said["id"])
                if kind:
                    self.spans.append((began, at, kind))
        self.anew = {}
        marks = [json.loads(line) for line in self.others["marks.jsonl"]]
        for mark in marks:
            # Ended by a signal, which `strace` was asked not to tell.
            if "was" in mark:
                self.ended.setdefault(mark["was"], mark["at"] - mark["took_s"])
        self.begins = next((mark["began"] for mark in marks if mark.get("scene") == 0), 0.0)
        # A program that had an earlier process: the same one, started again (the second scene's senses are one too).
        first = {}
        for its, at in sorted(self.born.items(), key=lambda item: item[1]):
            name = self.program[its]
            if name in first:
                self.anew[its] = at
            elif name.startswith(("pai-", "senses")):
                first[name] = its

    def situation(self, message, readers, just_came=False):
        at, by = self.sent[message]["at"], self.sent[message]["by"]
        if at - self.anew.get(by, float("-inf")) < FRESH_S:
            return "writer anew"
        if just_came or any(at - self.anew.get(reader, float("-inf")) < FRESH_S for reader in readers):
            return "reader anew"
        for kind in ("dances", "talks"):
            if any(began <= at <= ended and its == kind for began, ended, its in self.spans):
                return kind
        return "quiet"

    def ends(self, its):
        return self.ended.get(its, float("inf"))

    def count(self):
        """Every row's count: {row: {situation: [right, all]}}, its readers' losses, and the ages."""
        rows = {}
        for message in sorted(self.sent, key=lambda message: self.sent[message]["at"]):
            said = self.sent[message]
            if said["at"] < self.begins:
                continue
            service = service_of(message.topic)
            name = service[0] if service else row_of(message.topic)
            row = rows.setdefault(name, {"by": {}, "readers": {}, "ages_ms": [], "writers": [], "faults": []})
            if service:
                if service[1] == "request":
                    self.question(message, said, row)
                continue
            self.told(message, said, row)
        for key, seqs in self.order.items():
            name = row_of(key[2])
            if name in rows and any(b <= a for a, b in zip(seqs, seqs[1:])):
                rows[name]["faults"].append(f"out of order or twice: {self.program.get(key[0])} on {key[2]}")
        return rows

    def told(self, message, said, row):
        writer = self.program.get(said["by"], "?")
        if writer not in row["writers"]:
            row["writers"].append(writer)
        whole, readers, any_reader, just_came = True, [], False, False
        took = {socket: at for socket, at in self.took[message].items() if isinstance(socket, str)}
        there = {name for name, (began, ended) in self.listens[message.topic].items() if began <= said["at"] < ended}
        found_all = [(socket, found) for socket in sorted(there | set(took)) if (found := SOCKET.search(socket))]
        # Who took it was sent it. What the other sends returned is said of those who didn't, in turn.
        returned = self.to[message]
        full = sum(error in ("EAGAIN", "ENOBUFS") for error in returned)
        # (A `latest` topic's value is written once more, into its file.)
        left = sum(error is None for error in returned) - len(took) - (said["kind"] == "latest")
        of_the_lamp = [(socket, found) for socket, found in found_all if found[1] not in OWN]
        if not of_the_lamp and any(SOCKET.search(name) and SOCKET.search(name)[1] not in OWN for name in self.listens[message.topic]):
            # The lamp reads this topic, though nothing of it did just now.
            found_all = []
        for socket, found in of_the_lamp or found_all:
            its = int(found[2])
            program = self.program.get(its, "?")
            name = f"{program} as {found[1]}" + ("" if of_the_lamp else ", the test's own: no part of the lamp reads it")
            reader = row["readers"].setdefault(name, collections.Counter())
            limit = min(LOOKS_WITHIN_S, said["lifespan"] or LOOKS_WITHIN_S)
            if socket in took:
                age = took[socket] - said["at"]
                row["ages_ms"].append(round(age * 1000, 2))
                fault = None if age <= limit else "late"
            elif self.ends(its) - said["at"] < LOOKS_WITHIN_S or self.last - said["at"] < 1.0:
                fault = "ended"
            elif full > 0:
                fault, full = "lost: its queue was full", full - 1
            elif left > 0:
                fault, left = "sent, and never taken", left - 1
            else:
                # It was there, and its writer didn't know of it yet. (A kept value is in the topic's file too, but whether this reader looked
                # there isn't seen here, and one that takes a topic from its writer alone never does.)
                fault = "not sent: the writer hadn't found it yet"
            if fault == "ended":
                reader["ended before it could"] += 1
                continue
            any_reader = True
            readers.append(its)
            began = self.listens[message.topic].get(socket, [float("-inf")])[0]
            just_came |= began > self.begins and said["at"] - began < FRESH_SOCKET_S
            reader["all"] += 1
            if fault is None:
                reader["right"] += 1
                continue
            whole = False
            reader[fault] += 1
            if len(row["faults"]) < 40:
                row["faults"].append(f"{fault}: {program}, {message.topic} {message.seq} of {writer}, {said['at'] - self.begins:.1f} s"
                                     + (f", {age * 1000:.0f} ms" if fault == "late" else ""))
        kind = self.situation(message, readers, just_came)
        tally = row["by"].setdefault(kind if any_reader else "no reader", [0, 0])
        tally[0] += whole
        tally[1] += 1

    def question(self, message, said, row):
        asker = self.program.get(said["by"], "?")
        served = sorted(self.takers[message])
        row["writers"] = sorted({*row["writers"], *(self.program.get(its, "?") for its in served)})
        reader = row["readers"].setdefault(asker, collections.Counter())
        if self.last - said["at"] < 1.0 or self.ends(said["by"]) - said["at"] < LOOKS_WITHIN_S:
            reader["ended before it could"] += 1
            return
        answers = [(at, ok) for at, its, ok in self.answers.get((said["source"], message.boot, message.seq), []) if its == said["by"]]
        reader["all"] += 1
        limit = said["lifespan"] or float("inf")
        right = bool(answers) and answers[0][0] - said["at"] <= limit
        if right:
            reader["right"] += 1
            reader["an error for an answer"] += answers[0][1] == "false"
            row["ages_ms"].append(round((answers[0][0] - said["at"]) * 1000, 2))
        else:
            fault = "no answer" if not answers else "answered too late"
            if not served:
                fault = "nobody took the question"
            reader[fault] += 1
            row["faults"].append(f"{fault}: {asker}, {message.topic} {message.seq}, {said['at'] - self.begins:.1f} s, its limit {limit:g} s")
        # For a service the writer is who answers, and the reader is who asked.
        at = said["at"]
        if any(at - self.anew.get(its, float("-inf")) < FRESH_S for its in served):
            kind = "writer anew"
        elif at - self.anew.get(said["by"], float("-inf")) < FRESH_S:
            kind = "reader anew"
        else:
            kind = next((its for its in ("dances", "talks") for began, ended, of in self.spans if of == its and began <= at <= ended), "quiet")
        tally = row["by"].setdefault(kind, [0, 0])
        tally[0] += right
        tally[1] += 1


def add(files):
    whole = {}
    for path in files:
        with open(path) as handle:
            for name, row in json.load(handle)["rows"].items():
                to = whole.setdefault(name, {"by": {}, "readers": {}, "ages_ms": [], "writers": [], "faults": []})
                for kind, (right, all_) in row["by"].items():
                    tally = to["by"].setdefault(kind, [0, 0])
                    tally[0] += right
                    tally[1] += all_
                for reader, counts in row["readers"].items():
                    to["readers"].setdefault(reader, collections.Counter()).update(counts)
                to["ages_ms"] += row["ages_ms"]
                to["writers"] = sorted({*to["writers"], *row["writers"]})
                to["faults"] += [f"{os.path.basename(path)}: {fault}" for fault in row["faults"]]
    return whole


def lamp(path, rows):
    """What lamp.sh wrote, added to the rows: what came to its own reader and what it missed, and what a publisher said it couldn't give one."""
    since, until, dropped, looks, answered, silent = None, None, {}, 0, 0, {}
    with open(path) as lines:
        for line in lines:
            what, at, *rest = line.rstrip("\n").split("\t")
            if what in ("HZ", "NO ANSWER"):
                since, until = min(int(at), since or int(at)), max(int(rest[0]), until or 0)
            if what == "NO ANSWER":
                ended, topic, why = rest
                lost = silent.setdefault(topic, [0, why])
                lost[0] += int(ended) - int(at)
            elif what == "HZ":
                ended, topic, came, missed, age, gap = rest
                row = rows.setdefault(topic, {"by": {}, "readers": {}, "ages_ms": [], "writers": [], "faults": []})
                tally = row["by"].setdefault(LAMP, [0, 0])
                tally[0] += int(came)
                tally[1] += int(came) + int(missed)
            elif what == "LOOKED":
                looks += 1
                answered += rest[0] == "0"
            elif what == "DROPS":
                topic, reader, number = rest
                dropped[topic, reader] = max(int(number), dropped.get((topic, reader), 0))
    lost = "its publishers named no loss" if answered else "nothing is known of its publishers' losses"
    if dropped:
        lost = "its publishers lost for their readers: " + ", ".join(f"{topic} {reader} {number}" for (topic, reader), number in sorted(dropped.items()))
    print(f"on a lamp: {((until or 0) - (since or 0)) / 3600:.2f} h; asked what was lost {looks} times, and answered {answered}; {lost}")
    for topic, (seconds, why) in sorted(silent.items()):
        print(f"    NOT COUNTED for {seconds / 3600:.2f} h: {topic}: {why}")


def report(rows, build, plays):
    for name in (*TOPICS, *SERVICES):
        row = rows.get(name)
        if not row:
            print(f"ROW | {name} | 0 of 0 | virtual 0, lamp 0 | kinds: none, nothing said it here | build {build}")
            continue
        read = {kind: tally for kind, tally in row["by"].items() if kind != "no reader"}
        right, all_ = (sum(tally[place] for tally in read.values()) for place in (0, 1))
        kinds = ", ".join(f"{kind} {read[kind][0]}/{read[kind][1]}" for kind in KINDS if kind in read) or "none"
        unread = row["by"].get("no reader", [0, 0])[1]
        on_lamp = read.get(LAMP, [0, 0])[1]
        print(f"ROW | {name} | {right} of {all_} | virtual {all_ - on_lamp}, lamp {on_lamp} | kinds: {kinds}" + (f"; {unread} more with no reader" if unread else "")
              + f" | build {build}")
        ages = sorted(row["ages_ms"])
        if ages:
            at = lambda share: ages[min(len(ages) - 1, int(share * len(ages)))]
            print(f"    taken after {at(0.5):g} ms in the middle, {at(0.99):g} at 99 in 100, {ages[-1]:g} at most; written by {', '.join(row['writers'])}")
        for reader, counts in sorted(row["readers"].items()):
            faults = ", ".join(f"{what} {number}" for what, number in sorted(counts.items()) if what not in ("all", "right") and number)
            print(f"    {reader}: {counts.get('right', 0)} of {counts.get('all', 0)}" + (f" ({faults})" if faults else ""))
        kinds_of_fault = collections.Counter(re.sub(r"^[^:]*\.json: ", "", fault).split(":")[0] for fault in row["faults"])
        for fault in kinds_of_fault:
            shown = [line for line in row["faults"] if re.sub(r"^[^:]*\.json: ", "", line).startswith(fault)][:4]
            print("".join(f"    FAULT {line}\n" for line in shown), end="")
    print(f"{plays} plays")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("folders", nargs="*")
    parser.add_argument("--lamp", help="add what lamp.sh wrote on a lamp")
    parser.add_argument("--json")
    parser.add_argument("--sum", action="store_true", help="add up what `--json` wrote for each play")
    parser.add_argument("--build", default="?")
    arguments = parser.parse_args()
    if arguments.sum or arguments.lamp:
        rows = add(arguments.folders)
        if arguments.lamp:
            lamp(arguments.lamp, rows)
        report(rows, arguments.build, len(arguments.folders))
        return
    if not arguments.folders:
        parser.error("a play's folder, or --sum, or --lamp")
    play = Play(arguments.folders[0])
    rows = play.count()
    if not rows:
        sys.exit("count: not one message found in this play: the record isn't read right, and nothing is counted")
    if arguments.json:
        with open(arguments.json, "w") as out:
            json.dump({"rows": rows, "spans": play.spans}, out)
    report(rows, arguments.build, 1)


if __name__ == "__main__":
    main()
