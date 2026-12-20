#!/usr/bin/env python3
"""Brain v3, the why tool: one act's chain, by id, from a bus recording.

Reads a `pai-bus record-all` file (one JSON object per line) and prints, for
one act, what led to it and what came of it, in order, with the time between
each step:

    impulse   a skill or the mood wanted something (skills/impulses, mood/impulses)
    line      or a person said something to the lamp (hearing/line)
    choice    pai-policy's verdict on the impulse, and why (policy/decisions)
    mind      pai-mind's decision (mind/decision)
    ask       the ask to an actor, from its outcome: when the actor began it
    outcome   how it went (robot/outcome)
    learned   what pai-learn noted the person did after it (learn/notes)

    why.py RECORDING ID      the chain of ID: an impulse's, a line's, a mind
                             decision's or an outcome's ask id
    why.py RECORDING --list  the impulses and lines in the recording

The links are the contract's (docs/brain-v3-contract.md): a choice names its
`impulse`; a mind decision its `cause_id` (the line's id, or the impulse it
took at a moment, or the outcome it repairs); the mind's asks are its
decision's id and a place (`<id>-a1`, `<id>-s1`); every other ask carries its
`cause`. An ask itself travels to its actor's socket and not on a topic, so
its step is read from its outcome: begun at `at_us` minus `took_ms`.

Times are the bus header's `at_us` (the scene's clock), or `recv_us` when a
header has none. Exit 0 when the id is found, 1 when it is not, 2 on wrong use.
"""
import argparse
import base64
import json
import sys

IMPULSE_TOPICS = ("skills/impulses", "mood/impulses")
TOPICS = IMPULSE_TOPICS + ("hearing/line", "policy/decisions", "mind/decision", "robot/outcome", "learn/notes")
FOLLOW_MOST = 8  # how many links back an id is followed to its root


class Message:
    def __init__(self, n, at_us, topic, payload):
        self.n, self.at_us, self.topic, self.payload = n, at_us, topic, payload


def read(lines):
    """The recording's messages on the chain's topics, in time order, and how many could not be read."""
    messages, unreadable = [], 0
    for raw in lines:
        raw = raw.strip()
        if not raw:
            continue
        try:
            row = json.loads(raw)
        except ValueError:
            unreadable += 1
            continue
        header = row.get("header") if isinstance(row, dict) else None
        if not isinstance(header, dict) or header.get("topic") not in TOPICS or "payload_b64" not in row:
            continue  # the recording's head, declarations, notices, other topics
        try:
            payload = json.loads(base64.b64decode(row["payload_b64"]))
        except (ValueError, TypeError, UnicodeDecodeError):
            unreadable += 1
            continue
        if not isinstance(payload, dict):
            unreadable += 1
            continue
        at = header.get("at_us") or row.get("recv_us") or 0
        messages.append(Message(row.get("n") or 0, at, header["topic"], payload))
    messages.sort(key=lambda m: (m.at_us, m.n))
    return messages, unreadable


def on(messages, topic):
    return [m for m in messages if m.topic == topic]


def impulses_in(message):
    found = message.payload.get("impulses")
    return [i for i in found if isinstance(i, dict) and i.get("id")] if isinstance(found, list) else []


def asked_of(decision_id, outcome):
    """The mind's asks are its decision's id and a place."""
    return str(outcome.payload.get("ask", "")).startswith(decision_id + "-")


class Recording:
    def __init__(self, messages):
        self.messages = messages
        self.impulses = {}  # id: (first message, the impulse)
        for m in messages:
            if m.topic in IMPULSE_TOPICS:
                for impulse in impulses_in(m):
                    self.impulses.setdefault(impulse["id"], (m, impulse))
        self.lines = {}  # id: [its messages]
        for m in on(messages, "hearing/line"):
            if m.payload.get("line"):
                self.lines.setdefault(m.payload["line"], []).append(m)
        self.decisions = {m.payload["id"]: m for m in on(messages, "mind/decision") if m.payload.get("id")}
        self.outcomes = [m for m in on(messages, "robot/outcome") if m.payload.get("ask")]

    def root(self, ident):
        """What the chain of `ident` began with: ("impulse" | "line" | "outcome", id), or None."""
        for _ in range(FOLLOW_MOST):
            if ident in self.impulses:
                return "impulse", ident
            if ident in self.lines:
                return "line", ident
            decision = self.decisions.get(ident)
            if decision is not None:
                ident = decision.payload.get("cause_id")
                continue
            choice = next((m for m in on(self.messages, "policy/decisions") if m.payload.get("impulse") == ident), None)
            if choice is not None:
                return "impulse", ident  # chosen on, though its impulse was not recorded
            outcome = next((m for m in self.outcomes if m.payload["ask"] == ident), None)
            if outcome is None:
                return None
            # The mind's own ask leads to its decision; any other ask to its cause.
            by = next((d for d in self.decisions if asked_of(d, outcome)), None)
            cause = outcome.payload.get("cause")
            if by is not None:
                ident = by
            elif cause and self.known(cause):
                ident = cause
            else:
                return "outcome", ident
        return None

    def known(self, ident):
        return (ident in self.impulses or ident in self.lines or ident in self.decisions
                or any(m.payload["ask"] == ident for m in self.outcomes)
                or any(m.payload.get("impulse") == ident for m in on(self.messages, "policy/decisions")))

    def chain(self, kind, ident):
        """The steps of the chain from its root: (message, step name, what it says), in time order."""
        steps = []
        if kind == "impulse":
            if ident in self.impulses:
                first, impulse = self.impulses[ident]
                steps.append((first.at_us, first.n, "impulse", describe_impulse(impulse)))
            for m in on(self.messages, "policy/decisions"):
                if m.payload.get("impulse") == ident:
                    steps.append((m.at_us, m.n, "choice", describe_choice(m.payload)))
        elif kind == "line":
            heard = self.lines[ident]
            steps.append((heard[0].at_us, heard[0].n, "line", describe_line(heard[0].payload)))
            final = next((m for m in heard if m.payload.get("final")), None)
            if final is not None and final is not heard[0]:
                steps.append((final.at_us, final.n, "line", describe_line(final.payload)))
        outcomes, seen = [], set()

        def take_outcome(m):
            if id(m) not in seen:
                seen.add(id(m))
                outcomes.append(m)

        decided = [d for d in self.decisions.values() if d.payload.get("cause_id") == ident]
        for m in self.outcomes:
            if m.payload.get("cause") == ident or (kind == "outcome" and m.payload["ask"] == ident):
                take_outcome(m)
        # Each decision's asks; and a repair of an outcome is followed once.
        for _ in range(2):
            for decision in decided:
                steps.append((decision.at_us, decision.n, "mind", describe_mind(decision.payload)))
                for m in self.outcomes:
                    if asked_of(decision.payload["id"], m) or m.payload.get("cause") == decision.payload["id"]:
                        take_outcome(m)
            asks = {m.payload["ask"] for m in outcomes}
            decided = [d for d in self.decisions.values() if d.payload.get("cause") == "repair"
                       and d.payload.get("cause_id") in asks
                       and not any(s[1] == d.n and s[2] == "mind" for s in steps)]
        for m in outcomes:
            o = m.payload
            took_us = int(o.get("took_ms") or 0) * 1000
            at = int(o.get("at_us") or m.at_us)
            steps.append((max(at - took_us, 0), m.n, "ask", "%s to %s: %s (begun; read from its outcome)"
                          % (o["ask"], o.get("who"), o.get("what"))))
            steps.append((at, m.n, "outcome", describe_outcome(o)))
            for note in on(self.messages, "learn/notes"):
                if note.payload.get("after") == o["ask"]:
                    steps.append((note.at_us, note.n, "learned", "%s, %s ms after"
                                  % (note.payload.get("what"), note.payload.get("within_ms"))))
        order = {"impulse": 0, "line": 0, "choice": 1, "mind": 2, "ask": 3, "outcome": 4, "learned": 5}
        steps.sort(key=lambda s: (s[0], s[1], order[s[2]]))
        return steps


def describe_impulse(i):
    said = [i.get("kind") or "?", "for words" if i.get("words") else "no words"]
    if i.get("plain"):
        said.append("its skill can say it plain")
    return "%s from %s: %s" % (i["id"], i.get("skill"), ", ".join(said))


def describe_choice(c):
    said = "%s, why: %s" % (c.get("verdict"), c.get("why"))
    if c.get("to"):
        said += ", to the %s" % c["to"]
    if c.get("opening"):
        said += ", opening: %s" % c["opening"]
    if c.get("deadline_ms") is not None:
        said += ", within %s ms" % c["deadline_ms"]
    return said


def describe_line(line):
    called = line.get("called") or {}
    said = "%s %s" % (line.get("line"), "final" if line.get("final") else "begun")
    said += ", to the lamp (%s)" % called.get("why") if called.get("open") else ", not to the lamp"
    return said


def describe_mind(d):
    acts = ", ".join("%s %s%s" % (a.get("actor"), a.get("verb"), " " + a["setting"] if a.get("setting") else "")
                     for a in d.get("acts") or [] if isinstance(a, dict))
    said = "%s on the %s %s: %s" % (d.get("id"), d.get("cause"), d.get("cause_id"),
                                     "said" if d.get("said") else "quiet (%s)" % d.get("quiet"))
    return said + (", acts: " + acts if acts else "")


def describe_outcome(o):
    said = "%s %s: %s, took %s ms" % (o.get("who"), o.get("what"), o.get("outcome"), o.get("took_ms"))
    if o.get("why"):
        said += ", why: %s" % o["why"]
    if o.get("by"):
        said += ", by %s" % o["by"]
    return said


def print_chain(kind, ident, steps, out):
    print("the chain of %s %s, %d steps" % (kind, ident, len(steps)), file=out)
    before = None
    for at, n, name, said in steps:
        gap = "" if before is None else "+%d ms" % round((at - before) / 1000)
        print("  %10.3f s %10s  %-8s %s  (n %s)" % (at / 1e6, gap, name, said, n), file=out)
        before = at


def main(argv=None, out=sys.stdout):
    parser = argparse.ArgumentParser(description="One act's chain, by id, from a pai-bus record-all file.")
    parser.add_argument("recording")
    parser.add_argument("id", nargs="?", help="an impulse's, a line's, a mind decision's or an outcome's ask id")
    parser.add_argument("--list", action="store_true", help="the impulses and lines in the recording")
    args = parser.parse_args(argv)
    if not args.list and not args.id:
        parser.print_usage(sys.stderr)
        return 2
    try:
        with open(args.recording, encoding="utf-8", errors="replace") as lines:
            messages, unreadable = read(lines)
    except OSError as error:
        print("why: %s" % error, file=sys.stderr)
        return 2
    if unreadable:
        print("(%d lines could not be read and are left out)" % unreadable, file=out)
    recording = Recording(messages)
    if args.list:
        for ident, (m, impulse) in recording.impulses.items():
            print("impulse %s  %s  (n %s)" % (ident, impulse.get("skill"), m.n), file=out)
        for ident, heard in recording.lines.items():
            print("line    %s  (n %s)" % (ident, heard[0].n), file=out)
        return 0
    root = recording.root(args.id)
    if root is None:
        print("why: %s is not in the recording as an impulse, a line, a mind decision or an ask" % args.id,
              file=out)
        return 1
    steps = recording.chain(*root)
    print_chain(root[0], root[1], steps, out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
