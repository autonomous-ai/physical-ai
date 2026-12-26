#!/usr/bin/env python3
"""Whether each act in a recording has one right end (`act/progress`, contract 0.336).

    python3 -B ends_of_a_night.py RECORDING [RECORDING …]

The recordings are `pai-bus record`'s, the parts of one night in their order, plain or `.gz`. An ask is what stands on
`act/request`, on `act/progress` before its end, or on a part's list (`act/holds/<part>`). What no part does is none (NO_ACT),
and is counted beside them: a feeling and its light, a note, a stop, an ask taken back, an intention, a search. Its end is right when there is one, it says why where it must, and nothing else in the
recording says otherwise: `speaker/played` how much of its words sounded, `body/now` whether the body had it,
`tasks/progress` whether there is such work, and the last word of `act/now`, `body/now` and the lists that it is over.

It prints ids, kinds, names of acts and counts, never words: it runs where the recording is, and what it prints may leave.
What the recorder missed is told by its publisher's own count, and an ask that may have ended there is not judged.
Ends with 1 when an end is wrong or missing."""

import base64
import collections
import gzip
import json
import re
import sys

PROGRESS, OLD, HOLDS = "act/progress", "robot/outcome", "act/holds/"
READ = ("act/request", "act/turns", "act/now", PROGRESS, OLD, "speaker/played", "body/now", "tasks/progress", "tasks/status")
TOPIC = re.compile(r'"topic": ?"((?:%s)|act/holds/[a-z_-]+)"' % "|".join(READ))
# As `pai-act` has it (`Ended::of`): nothing of these is told on `act/progress`.
NO_ACT = ("feel", "note", "stop", "withdraw", "intention", "search")
ENDS = ("done", "failed", "stopped")
KIND = {"body": "move", "act": "move", "talk": "speech", "voice": "speech", "schedule": "timer", "actions": "setting", "skills": "skill",
        "tasks": "work"}
# What an end tells: the same one told twice, as a part does that began again, is the same in these.
SAYS = ("status", "kind", "what", "why", "by", "by_ask", "began", "at_us")


class Ask:
    def __init__(self, ident, kind, what, at, asker=None):
        self.id, self.kind, self.what, self.at, self.asker = ident, kind, what, at, asker
        self.began, self.ends, self.old, self.turn = False, [], None, None


class Night:
    def __init__(self):
        self.asks, self.last, self.at, self.none = {}, {}, 0, {}
        self.count, self.missed, self.lost_at = {}, collections.Counter(), {}
        self.played, self.whole, self.had, self.works = collections.Counter(), {}, set(), set()

    def ask(self, ident, kind, what, at, asker=None):
        if ident not in self.asks:
            self.asks[ident] = Ask(ident, kind, what, at, asker)
        return self.asks[ident]

    def take(self, row):
        """One line of a recording: `row` as `pai-bus record` writes it."""
        header = row.get("header")
        found = header and TOPIC.fullmatch('"topic":"%s"' % header.get("topic"))
        if not found or "payload_b64" not in row:
            return
        topic, at = found.group(1), header.get("at_us") or row.get("recv_us") or 0
        who, seq = (topic, header.get("source"), header.get("boot")), header.get("seq")
        if seq is not None:
            missed = seq - self.count.get(who, seq - 1) - 1
            if missed > 0:
                self.missed[topic] += missed
                self.lost_at[topic] = at
            self.count[who] = max(seq, self.count.get(who, seq))
        try:
            says = json.loads(base64.b64decode(row["payload_b64"]))
        except ValueError:
            return
        self.at = max(self.at, at)
        if topic == "act/request":
            action = says.get("action") or {}
            kind = action.get("kind")
            feelings = kind == "light" and says.get("cause") == "feeling"
            if kind in NO_ACT or feelings:
                self.none[says["id"]] = "a feeling's light" if feelings else kind
                return
            self.ask(says["id"], KIND.get(kind, kind), action.get("what"), at, says.get("from")).asker = says.get("from")
        elif topic == "act/turns" and says.get("id") in self.asks:
            self.asks[says["id"]].turn = " ".join(filter(None, (says.get("turn"), says.get("why"))))
        elif topic == PROGRESS:
            one = self.ask(says["id"], says["kind"], says["what"], at)
            one.kind, one.what = says["kind"], says["what"]
            if says["status"] in ENDS:
                one.ends.append(says)
            else:
                one.began |= says["status"] == "started"
                if one.ends:
                    one.ends.append({"status": says["status"], "after": True})
        elif topic == OLD and says.get("ask") in self.asks:
            self.asks[says["ask"]].old = says.get("outcome")
        elif topic.startswith(HOLDS):
            self.last[topic] = [ask["id"] for ask in says.get("asks") or []]
            for ask in says.get("asks") or []:
                self.ask(ask["id"], KIND.get(ask["who"], ask["who"]), ask["what"], at)
        elif topic == "act/now":
            self.last[topic] = [one["id"] for part in says.values() if isinstance(part, dict)
                                for one in [part.get("now"), *(part.get("waiting") or [])] if one]
        elif topic == "body/now":
            self.last[topic] = [says["ask"]] if says.get("ask") else []
            self.had.update(self.last[topic])
        elif topic == "speaker/played" and says.get("of"):
            self.played[says["of"]] += says["to"] - says["from"]
            if says.get("ended"):
                self.whole.setdefault(says["of"], says["ended"])
        elif topic.startswith("tasks/"):
            self.works.update(task.get("task") for part in ("tasks", "settled") for task in says.get(part) or [])

    def judge(self, one):
        """(verdict, why) of an ask: `right`, `going`, `not recorded`, or `wrong`."""
        held = [topic for topic, ids in self.last.items() if one.id in ids]
        if not one.ends:
            if self.lost_at.get(PROGRESS, -1) >= one.at:
                return "not recorded", ""
            if held:
                return "going", ""
            if one.old is not None:
                return "wrong", f"an end on {OLD} alone"
            return "wrong", f"no end, its turn: {one.turn}" if one.turn else "no end, and no turn told"
        first = one.ends[0]
        if any(end.get("after") for end in one.ends):
            return "wrong", "goes on after its end"
        if any(end.get(say) != first.get(say) for end in one.ends for say in SAYS):
            return "wrong", "two ends that differ"
        if held:
            return "wrong", f"ended, and still on {held[0]}"
        status, began, why = first["status"], first.get("began", True), first.get("why")
        if why == "not_known":
            return "wrong", "nobody knows how it ended"
        if status != "done" and not why and not first.get("by"):
            return "wrong", f"{status}, and not why"
        if status == "stopped" and not began and (self.played[one.id] or one.id in self.had or one.began):
            return "wrong", "never begun, it says, and it was"
        if status == "done" and self.whole.get(one.id, "whole") != "whole":
            return "wrong", "done, it says, and it didn't sound to its end"
        if status == "done" and one.kind == "work" and first.get("task") and self.works and first["task"] not in self.works:
            return "wrong", "done, it says, and there is no such work"
        return "right", ""


def lines(path):
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8") as handle:
        for raw in handle:
            if not TOPIC.search(raw):
                continue
            try:
                yield json.loads(raw)
            except ValueError:
                if raw.endswith("\n"):
                    raise
                # The recorder was stopped while it wrote its last line.


def table(night, out=print):
    """Prints the count by kind and every ask whose end is wrong. Gives how many are."""
    kinds, wrong = collections.defaultdict(collections.Counter), []
    for one in night.asks.values():
        verdict, why = night.judge(one)
        kinds[one.kind][verdict] += 1
        if verdict == "wrong":
            wrong.append((why, one))
    out("| kind | asks | right | still going | not recorded | wrong |")
    out("|---|---:|---:|---:|---:|---:|")
    everything = sum(kinds.values(), collections.Counter())
    for kind, had in [*sorted(kinds.items(), key=lambda kind: str(kind[0])), ("all", everything)]:
        out(f"| {kind} | {sum(had.values())} | {had['right']} | {had['going']} | {had['not recorded']} | {had['wrong']} |")
    if night.none:
        out("No acts, so with no end: " + ", ".join(f"{kind} {many}" for kind, many in collections.Counter(night.none.values()).most_common()))
    why = collections.Counter((why, one.kind, one.what, one.asker) for why, one in wrong)
    for (why_wrong, kind, what, asker), times in why.most_common():
        first = next(one for reason, one in wrong if (reason, one.kind, one.what, one.asker) == (why_wrong, kind, what, asker))
        out(f"- {times} times: {why_wrong}: {kind} `{what}`" + (f" of {asker}" if asker else "") + f", first {first.id} at {first.at}")
    told = {topic for topic, _, _ in night.count}
    unseen = [topic for topic in READ if topic not in told] + ([] if any(topic.startswith(HOLDS) for topic in told) else [HOLDS + "*"])
    if unseen:
        out("Not in the recording: " + ", ".join(unseen))
    if night.missed:
        out("Missed by the recorder: " + ", ".join(f"{topic} {many}" for topic, many in sorted(night.missed.items())))
    return len(wrong)


def main(paths):
    if not paths or paths[0].startswith("-"):
        print(__doc__)
        return 2
    night = Night()
    for path in paths:
        for row in lines(path):
            night.take(row)
    return 1 if table(night) else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
