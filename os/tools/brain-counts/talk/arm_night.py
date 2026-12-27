"""Read a lamp night's arm evidence. Only dates, ordinals and fixed counters leave the reader.
See arm_night.md. Python 3.9+, standard library, offline.
"""
import argparse
import csv
import gzip
import json
import sys
from contextlib import nullcontext
from bisect import bisect_right
from collections import Counter, defaultdict
from datetime import datetime
from pathlib import Path
from zoneinfo import ZoneInfo

MIN = 60_000
LASTS = 3000  # WorldState::LASTS in msgs/src/world.rs, milliseconds
STANDS = ("folded", "rising", "standing", "folding")
SEATS = ("hot_until_cool", "hot_until_hold", "strained_until_hold")
KINDS = ("body", "act")
TOPICS = {
    "body/posture", "body/now", "body/hand", "body/motors", "robot/health", "world/state",
    "mind/decision", "hearing/line", "thought/step", "voice/line", "act/library", "act/request", "act/turns", "act/progress",
}


# Do not retain chats, raw model contexts, names or bus payloads.
def objects(seq):
    if isinstance(seq, list):
        yield from (x for x in seq if isinstance(x, dict))


def obj(x):
    return x if isinstance(x, dict) else {}


def stamp(x):
    if type(x) in (int, float) and 0 < x < 10**14:
        return int(x)
    return None


def rows(path, stats):
    opener = gzip.open if path.suffix == ".gz" else open
    with opener(path, "rb") as f:
        for raw in f:
            try:
                row = json.loads(raw)
                if isinstance(row, dict):
                    yield row
                else:
                    stats["bad_rows"] += 1
            except (ValueError, UnicodeError, RecursionError):
                stats["bad_rows"] += 1


def posture(m, prefix, value):
    p = obj(value)
    stand = p.get("stand")
    if stand not in STANDS:
        m[prefix + "_missing"] += 1
        return
    m[prefix + "_" + stand] += 1
    if p.get("by_hand"):
        m[prefix + "_by_hand"] += 1
    if stand == "folded" and p.get("share", 0) != 0:
        m[prefix + "_folded_nonzero"] += 1
    if p.get("waits_for_hand"):
        m[prefix + "_needs_hand"] += 1


def seat(m, prefix, body):
    why = obj(body.get("arm_seat")).get("reason")
    if why in SEATS:
        m[prefix + "_" + why] += 1


def refusal(own, which):
    return any(x.get("why") == "not_there" and str(x.get("act", "")).split(".")[0]
               in ("move", "act", "look", "stand", "fold") for x in objects(own.get(which)))


def world(m, b):
    m["world"] += 1
    own = obj(b.get("self"))
    if not own:
        m["self_absent"] += 1
        return
    posture(m, "self", own.get("posture"))
    seat(m, "self", obj(b.get("signals")))
    issue = next((x for x in objects(own.get("unwell")) if x.get("part") == "body"), None)
    if issue:
        key = "body_warn" if issue.get("level") == "warn" else "body_down"
        m[key] += 1
        if issue.get("says") == "has never reported":
            m["body_never_reported"] += 1
        if issue.get("level") in ("error", "stale"):
            m["body_" + issue["level"]] += 1
        if issue.get("says"):
            m["body_reason"] += 1
        if key == "body_down" and not own.get("posture"):
            m["down_no_pose"] += 1
    if own.get("motors"):
        m["temperatures"] += 1
    for history in ("last", "passed"):
        if refusal(own, history):
            m[history + "_not_there"] += 1


def facts(b):
    """The arm part of Now::words_with_gate (mind/src/now.rs), common to both minds."""
    own = obj(b.get("self"))
    p = obj(own.get("posture"))
    if p.get("stand") not in STANDS:
        p = {}
    waits = p.get("waits_for_hand")
    out = set()
    if waits:
        out.update(("needs_hand", "cannot_move"))
    elif p.get("stand") in STANDS:
        out.add(p["stand"])
        if p.get("by_hand"):
            out.add("by_hand")
    for issue in objects(own.get("unwell")):
        if issue.get("part") != "body":
            continue
        if issue.get("says"):
            out.add("reason")
            if waits:
                continue  # The reason goes with the wait, not in the list of faults.
        if issue.get("level") == "warn":
            out.add("warn")
        else:
            out.add("down")
            if not p:
                out.add("cannot_move")
    if not out:
        out.add("no_fact")
    return frozenset(out)


class Evidence:
    """Snapshots, never prompts. Don't carry anything between lists."""
    def __init__(self):
        self.latest = None
        self.epoch = 0
        self.prior = False
        self.context = defaultdict(set)
        self.lines = {}
        self.times = []
        self.views = []
        self.catalog = None

    def snapshot(self, b, at):
        view = facts(b)
        if not self.latest or at - self.latest[0] >= LASTS or self.latest[1] != view:
            self.epoch += 1
        self.latest = at, view
        self.prior = any(refusal(obj(b.get("self")), h) for h in ("last", "passed"))
        if ms := stamp(b.get("at_ms")):
            if self.times and ms < self.times[-1]:
                # A monotonic clock can reset after a reboot.
                self.times.clear()
                self.views.clear()
            self.times.append(ms)
            self.views.append((view, self.catalog))

    def recent(self, at):
        if self.latest and 0 <= at - self.latest[0] < LASTS:
            return self.latest[1]
        return None

    def heard(self, b, at):
        if b.get("final") and (line := ref(b.get("line"))):
            self.lines.setdefault(line, (self.epoch, self.recent(at), self.catalog))
            if self.recent(at) and self.prior:
                self.context[line].add("prior_not_there")

    def talk(self, m, line, at):
        # The start isn't written. Only use a stable view across the recorded
        # interval. Without the heard line, identify the decision-only proxy.
        view, catalog = self.recent(at), self.catalog
        if line in self.lines:
            epoch, first, before = self.lines[line]
            if before != catalog:
                catalog = None
            if epoch != self.epoch or first != view:
                m["talk_changed"] += 1
                view = None
        else:
            m["talk_decision_only"] += 1
        self.count(m, "talk_", view, catalog)
        if line in self.lines and view:
            if "cannot_move" in view:
                self.context[line].add("warned")
                if catalog:
                    self.context[line].add("warned_with_catalog")
            else:
                self.context[line].add("no_warning")
        else:
            self.context[line].add("uncertain")

    def thought(self, m, b, at):
        # Step.at_us is the beginning, not the picture time or publication.
        us = stamp(b.get("at_us"))
        if us is None or not self.times:
            m["thought_step_only"] += 1
            self.count(m, "thought_", self.recent(at), self.catalog)
            return
        ms = us // 1000
        i = bisect_right(self.times, ms) - 1
        view, catalog = (None, None)
        if i >= 0 and ms - self.times[i] < LASTS:
            view, catalog = self.views[i]
        self.count(m, "thought_", view, catalog)

    @staticmethod
    def count(m, prefix, view, catalog):
        m[prefix + "events"] += 1
        for key in view or ("unknown",):
            m[prefix + key] += 1
        if catalog is None:
            m[prefix + "catalog_unknown"] += 1
        elif catalog:
            m[prefix + "catalog"] += 1
            if view and "cannot_move" in view:
                m[prefix + "blocked_with_catalog"] += 1


def ref(value):
    return value if isinstance(value, str) and value else None


class Run:
    """IDs are local to one capture. Link only with explicit references, never by nearness."""
    def __init__(self, minutes, stats):
        self.minutes, self.stats = minutes, stats
        self.evidence = Evidence()
        self.withheld = set()
        self.links = defaultdict(set)
        self.moves = defaultdict(set)
        self.spoken = {}  # group all pieces of a reply by answered line, even after a tool
        self.decisions = set()
        self.voice_only = set()

    def feed(self, t, b, at):
        m = self.minutes[at // MIN]
        if t == "robot/health":
            m["health"] += 1
            if isinstance(b.get("missing"), list) and "body" in b["missing"]:
                m["health_body_missing"] += 1
            for item in objects(b.get("items")):
                if item.get("name") == "body" and item.get("level") in ("ok", "warn", "stale", "error"):
                    m["health_body_" + item["level"]] += 1
        elif t == "body/posture":
            m["posture"] += 1
            posture(m, "raw", b)
            m["moving"] += bool(b.get("moving"))
        elif t == "body/hand":
            m["hand"] += 1
            m["wanted"] += bool(b.get("wanted"))
        elif t == "body/motors":
            m["motor_reports"] += 1
        elif t == "body/now":
            m["now"] += 1
            direction = b.get("stand_motion")
            m["controller_" + (direction if direction in ("still", "rising", "folding") else "unknown")] += 1
            seat(m, "now", b)
            m["body_busy"] += bool(b.get("ask") or b.get("other") or b.get("reflex"))
            if ask := ref(b.get("ask")):
                self.moves[ask].add("body_playing")
        elif t == "world/state":
            world(m, b)
            self.evidence.snapshot(b, at)
        elif t == "hearing/line":
            self.evidence.heard(b, at)
        elif t == "thought/step":
            self.evidence.thought(m, b, at)
        elif t == "act/library":
            m["library"] += 1
            self.voice_only = {a.get("name") for a in objects(b.get("acts")) if a.get("voice_only")}
            self.evidence.catalog = any(not (a.get("voice_only") or a.get("reflex"))
                                        for a in objects(b.get("acts")))
            m["library_nonempty"] += self.evidence.catalog
        elif t == "voice/line":
            self.line(m, b, at)
        elif t == "mind/decision":
            self.decision(m, b, at)
        else:
            self.action(m, t, b)

    def line(self, m, b, at):
        if b.get("source") != "reply" or b.get("by") != "lamp":
            return
        text = b.get("text")
        if not isinstance(text, str) or not text.strip():
            return
        ask, line = ref(b.get("ask")), ref(b.get("answers"))
        if not line:
            m["unaddressed"] += 1
            return
        if ask:
            self.links[ask].add(line)
        if line not in self.spoken:
            self.spoken[line] = (at // MIN, set())
        flags = self.spoken[line][1]
        if b.get("cut"):
            flags.add("cut")

    def decision(self, m, b, at):
        if b.get("cause") != "line" or not (line := ref(b.get("cause_id"))):
            return
        if b.get("withheld"):
            self.withheld.add(line)
        if b.get("said") or b.get("acts"):  # MindDecision::model_answered
            self.evidence.talk(m, line, at)
        if ident := ref(b.get("id")):
            self.links[ident].add(line)
        for ask in b.get("says") or []:
            if ref(ask):
                self.links[ask].add(line)
        if any(a.get("actor") == "body" and a.get("setting") not in self.voice_only
               for a in objects(b.get("acts"))):
            self.decisions.add(line)
            m["decision_body"] += 1

    def action(self, m, t, b):
        if not (aid := ref(b.get("id"))):
            return
        action = obj(b.get("action"))
        for parent in (b.get("cause"), b.get("asked_by"), b.get("of"),
                       obj(b.get("when")).get("of"), action.get("answers")):
            if ref(parent) and parent != aid:
                self.links[aid].add(parent)
        if t == "act/progress":
            if b.get("kind") != "move":
                return
            flags = self.moves[aid]
            if b.get("status") in ("started", "done", "failed", "stopped") and b.get("began", True):
                flags.add("progress_began")
                m["move_began_events"] += 1
            if b.get("status") in ("started", "done", "failed", "stopped", "waits"):
                flag = "move_" + b["status"]
                flags.add(flag)
                m[flag] += 1
            if b.get("began") is False:
                flags.add("not_started")
                m["move_not_started"] += 1
            if b.get("why") == "not_there" or any(
                    x.get("why") == "not_there" and str(x.get("what", "")).startswith("move.")
                    for x in objects(b.get("undone"))):
                m["move_not_there"] += 1
                flags.add("move_not_there")
        elif (action or b).get("kind") in KINDS:
            kind = (action or b)["kind"]
            flag = kind + "_asked"
            if flag not in self.moves[aid]:
                m[flag] += 1
            self.moves[aid].add(flag)
            if b.get("turn") == "passed":
                self.moves[aid].add("passed")
            if b.get("why") == "not_there":
                m["turn_not_there"] += 1
                self.moves[aid].add("move_not_there")

    def finish(self):
        for aid, flags in self.moves.items():
            seen, todo, found = set(), [aid], set()
            while todo:
                now = todo.pop()
                if now in seen:
                    continue
                seen.add(now)
                if now in self.spoken:
                    found.add(now)
                else:
                    todo.extend(self.links.get(now, ()))
            if len(found) == 1:
                self.spoken[found.pop()][1].update(flags)
            else:
                self.stats["ambiguous" if found else "unlinked"] += 1
        for line, (minute, flags) in self.spoken.items():
            flags.update(self.evidence.context.get(line, {"uncertain"}))
            if line in self.withheld:
                flags.add("withheld")
            if line in self.decisions:
                flags.add("decision_body")
            yield minute, flags

# A spoken promise is a meaning, not an act code. A local reader can label each
# delivered reply as promise, failed, both, neither or unknown. Never echo its output.
LABELS = {"promise", "failed", "both", "neither", "unknown"}
FLAGS = ("cut", "withheld", "warned", "warned_with_catalog", "no_warning", "uncertain",
         "prior_not_there", "attempt_despite_warning", "attempt_after_refusal",
         "decision_body", "body_asked", "act_asked", "passed", "body_playing",
         "move_started", "move_done", "move_failed", "move_stopped", "move_not_there",
         "not_started", "progress_began", "any_ask", "attempt", "promise", "failure_words", "unread",
         "promise_or_attempt", "promised_or_tried_or_reported_failure")


def add_answer(m, flags):
    if "both" in flags:
        flags.update(("failed", "promise"))
    if "failed" in flags:
        flags.add("failure_words")
    if not flags.intersection(LABELS) or "unknown" in flags:
        flags.add("unread")
    # A choice/request is an attempt to command a move, not proof of movement.
    if flags.intersection(("body_asked", "decision_body", "body_playing", "progress_began",
                           "move_not_there")):
        flags.add("attempt")
        if "warned" in flags:
            flags.add("attempt_despite_warning")
        if "prior_not_there" in flags:
            flags.add("attempt_after_refusal")
    if "attempt" in flags or "act_asked" in flags:
        flags.add("any_ask")
    if "promise" in flags or "attempt" in flags:
        flags.add("promise_or_attempt")
    if "promise_or_attempt" in flags or "failure_words" in flags:
        flags.add("promised_or_tried_or_reported_failure")
    m["answers"] += 1
    m["unread_no_attempt"] += "unread" in flags and "attempt" not in flags
    for key in FLAGS:
        if key in flags:
            m["answer_" + key] += 1


def source(path):
    if path.is_dir():
        candidates = [path / leaf for leaf in ("bus.jsonl", "bus.jsonl.gz") if (path / leaf).is_file()]
        if len(candidates) != 1:
            raise ValueError("name exactly one bus file")
        return candidates[0]
    return path


def read_run(path, minutes, stats):
    run = Run(minutes, stats)
    found = False
    for row in rows(source(path), stats):
        at = stamp(row.get("at"))
        if at is None:
            stats["no_clock"] += 1
            continue
        found = True
        minutes[at // MIN]["bus"] += 1
        minutes[at // MIN]["_seconds"] |= 1 << (at // 1000 % 60)
        t, b = row.get("t"), row.get("b")
        if not isinstance(t, str) or t not in TOPICS:
            continue
        if not isinstance(b, dict):
            stats["no_body"] += 1
            continue
        run.feed(t, b, at)
    stats["lists"] += 1
    stats["empty_lists"] += not found
    return run.finish()


def result(m, expected_off):
    if not m["bus"]:
        return "gap"
    if not expected_off:
        return "no_reference"
    if any(m[p + "_" + s] for p in ("raw", "self", "talk", "thought")
           for s in ("rising", "standing", "folding")) or any(
               m[k] for k in ("moving", "controller_rising", "controller_folding", "body_busy")):
        return "check_motion"
    if not m["world"] or m["self_absent"] or not (m["down_no_pose"] or m["self_folded"]):
        return "unknown"
    if m["down_no_pose"] == m["world"] and not (m["posture"] or m["now"]):
        return "unavailable"
    if m["raw_folded"] == m["posture"] and m["posture"] and m["self_folded"] == m["world"]:
        return "folded"
    return "partial"


def report(minutes, stats, expected_off, zone, out):
    if not minutes:
        raise ValueError("no timestamped data")
    lo, hi = min(minutes), max(minutes)
    # A mixed clock should fail visibly, not create millions of blank rows.
    if hi - lo > 31 * 24 * 60:
        raise ValueError("incompatible clocks")
    for m in minutes.values():
        m["observed_seconds"] = bin(m.pop("_seconds", 0)).count("1")
    columns = ["minute", "check", "observed_seconds", "bus", "posture", "raw_folded", "now",
               "world", "self_folded", "body_down", "body_reason", "body_never_reported",
               "talk_events", "talk_cannot_move", "thought_events", "thought_cannot_move",
               "answers", "answer_attempt", "answer_move_not_there", "answer_unread"]
    always = {"raw_standing", "self_standing", "self_absent", "body_never_reported",
              "last_not_there", "passed_not_there", "raw_folded", "self_folded", "self_missing", "body_down", "body_reason",
              "down_no_pose", "controller_still", "controller_unknown", "raw_needs_hand",
              "self_needs_hand", "wanted", "library_nonempty", "move_not_there"}
    for role in ("talk", "thought"):
        always.update(role + "_" + key for key in
                      ("events", "folded", "standing", "no_fact", "unknown", "down", "reason",
                       "needs_hand", "cannot_move", "catalog", "catalog_unknown", "blocked_with_catalog"))
    always.update("answer_" + key for key in FLAGS)
    columns += sorted((always.union(*(m.keys() for m in minutes.values()))) - set(columns))
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow(columns)
    total, checks = Counter(), Counter()
    for minute in range(lo, hi + 1):
        m = minutes.get(minute, Counter())
        check = result(m, expected_off)
        checks[check] += 1
        total.update(m)
        dt = datetime.fromtimestamp(minute * 60, tz=zone)
        writer.writerow([dt.isoformat(timespec="minutes"), check, *(m[k] for k in columns[2:])])
    lower = total["answer_promise_or_attempt"]
    inclusive = total["answer_promised_or_tried_or_reported_failure"]
    # Only verdicts missing on answers with no linked attempt can raise this count.
    upper = lower + total["unread_no_attempt"]
    return dict(minutes=dict(checks), counts={k: total[k] for k in columns[2:]},
                input=dict(stats), reference="folded_off" if expected_off else "none",
                motor_power="not_measured", promise_or_attempt=[lower, upper],
                including_failure_words=[inclusive, inclusive + total["unread_no_attempt"]],
                context="reconstructed", all_answers_read=bool(total["answers"]) and not total["answer_unread"])


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("runs", type=Path, nargs="+", help="list folders or bus.jsonl[.gz] files")
    p.add_argument("--folded-off", action="store_true",
                   help="the operator independently confirmed folded and motors off throughout")
    p.add_argument("--zone", default="Asia/Ho_Chi_Minh")
    p.add_argument("--answers", type=Path, help="new file of numbered reply flags, no words or ids")
    p.add_argument("--labels", type=Path, help="one private semantic verdict per answer, in run order")
    args = p.parse_args()
    labels = None
    if args.labels:
        labels = iter(args.labels.read_text().splitlines())
    minutes, stats = defaultdict(Counter), Counter()
    paths = [source(path).resolve() for path in args.runs]
    if len(paths) != len(set(paths)):
        raise ValueError("duplicate run")
    zone = ZoneInfo(args.zone)
    serial = 0
    with args.answers.open("x", newline="") if args.answers else nullcontext() as output:
        if output:
            writer = csv.writer(output)
            writer.writerow(("ordinal", "run", "minute", *FLAGS))
        for run_no, path in enumerate(paths, start=1):
            for minute, flags in read_run(path, minutes, stats):
                if labels is not None:
                    label = next(labels, None)
                    if label not in LABELS or ("withheld" in flags and label != "unknown"):
                        raise ValueError("invalid verdict")
                    flags.add(label)
                add_answer(minutes[minute], flags)
                serial += 1
                if output:
                    dt = datetime.fromtimestamp(minute * 60, tz=zone).isoformat(timespec="minutes")
                    writer.writerow((serial, run_no, dt, *(int(k in flags) for k in FLAGS)))
    if labels is not None and next(labels, None) is not None:
        raise ValueError("extra verdict")
    summary = report(minutes, stats, args.folded_off, zone, sys.stdout)
    print(json.dumps(summary, sort_keys=True), file=sys.stderr)


if __name__ == "__main__":
    try:
        main()
    except (OSError, EOFError, ValueError, TypeError, KeyError, OverflowError):
        sys.exit("Input error. Check the files, timestamp units, zone and label count. No rows echoed.")
