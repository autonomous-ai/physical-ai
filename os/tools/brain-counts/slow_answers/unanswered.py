#!/usr/bin/env python3
"""Lines said to the lamp that nobody ever answered: which were they, and who let them go?

    python3 -B unanswered.py [--from HH:MM] [--to HH:MM] [--journal FILE]... RUN...        RUN and FILE as slow.py reads them; the record alone is enough
    python3 -B unanswered.py --test

It prints counts, clocks, codes and the ends of line ids: no word anybody said, no name, no place.

Every line settled as said to the lamp (`call/verdict`, settled and open) is looked at, but no typed one, and no stop and no "wait": those want no answer.
  heard           words for it were begun aloud, by any answer that names it, among the lines answered together (`also`) too
  acted           no word, and an act for it was begun or done
  with a newer    its answer gave way to a newer line, and that one was heard or acted on: what they said is in that answer
  taken back      it was settled once more, as not for the lamp, or as a stop
  stopped         they stopped, muted or made it forget before the answer
  never answered  all else, by who had it last:
    the voice       words were asked of the voice, and none was begun: with the voice's own code
    the mind        it decided to say nothing: with its code (`quiet`)
    newer unheard   its answer gave way to a newer line, and that one came to nothing either
    no decision     settled, and the mind never said what became of it
Whether a line that was let go as *not* for the lamp was for it after all, no record knows. Three signs of it are counted beside: its name was confirmed in the
words, it was first taken as for the lamp, or the same voice called the lamp within 15 s after it."""
import argparse
import bisect
import collections
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow

slow.WANTED += ("call/pause", "world/state")
ENDED = {"stop", "pause", "stopped", "shut", "forgotten"}
AGAIN_MS, TRAIL_MS = 15_000, 20_000


def read(told):
    told = sorted(told, key=lambda one: one[0])
    lines = collections.defaultdict(lambda: {"first": None, "final": None, "verdicts": [], "decisions": [], "voice": None, "words": 0, "ms": 0, "again": None, "typed": False, "faced": False})
    decisions, acts, views, leaves = {}, collections.defaultdict(list), [], {}
    for at, topic, body in told:
        if topic == "hearing/line":
            line = lines[body["line"]]
            line["first"] = line["first"] or at
            line["typed"] |= body.get("opened") == "typed"
            if body.get("final"):
                line["final"] = line["final"] or at
                line["words"], line["again"] = len((body.get("words") or "").split()), body.get("again")
                line["faced"] |= bool(body.get("faced"))
                sound = body.get("sound") or {}
                line["voice"], line["ms"] = sound.get("voice", line["voice"]), sound.get("for_ms", line["ms"])
        elif topic == "call/verdict" and body.get("line"):
            lines[body["line"]]["verdicts"].append((at, body))
        elif topic == "call/pause" and body.get("leaves"):
            leaves[body["line"]] = body["leaves"]
        elif topic == "mind/decision" and body.get("cause") == "line":
            # Said at its first words, and once more as it is over: the newest counts, and a word said stays said.
            before = decisions.get(body["id"], (at, {}))
            decisions[body["id"]] = (at, {**body, "said": body.get("said") or before[1].get("said", False)})
        elif topic == "act/progress":
            acts[body["id"]].append((at, body))
        elif topic == "world/state":
            views.append((at, body.get("people_in_view") or 0))
    for at, body in decisions.values():
        for name in {body["cause_id"], *body.get("also", [])}:
            if name in lines:
                lines[name]["decisions"].append((at, body))
    for some in acts.values():
        names = {body[key] for _, body in some for key in ("cause", "asked_by") if body.get(key)}
        of = {line for name in names for line in ([decisions[name][1]["cause_id"], *decisions[name][1].get("also", [])] if name in decisions else [name]) if line in lines}
        for line in of:
            lines[line].setdefault("acts", []).append(some)
    return told, lines, views, leaves


def own_end(line):
    """What came of it by itself: ("heard" | "acted" | "stopped" | "newer" | "the voice" | "the mind" | "no decision", code)."""
    speech = [some for some in line.get("acts", []) if some[0][1]["kind"] == "speech"]
    other = [some for some in line.get("acts", []) if some[0][1]["kind"] != "speech"]
    if any(body["status"] in ("started", "done") for some in speech for _, body in some):
        return "heard", None
    if any(body["status"] in ("started", "done") for some in other for _, body in some):
        return "acted", None
    quiet = [body.get("quiet") for _, body in sorted(line["decisions"], key=lambda one: one[0])]
    if any(code in ENDED for code in quiet):
        return "stopped", next(code for code in quiet if code in ENDED)
    if speech:
        last = speech[-1][-1][1]
        return "the voice", " ".join(filter(None, (last["status"], last.get("why"), f"by {last['by']}" if last.get("by") else None)))
    if any(body.get("said") for _, body in line["decisions"]):
        return "the voice", "said by the mind, and the voice told nothing"
    if quiet:
        return ("newer" if quiet[-1] == "superseded" else "the mind"), quiet[-1] or "no code"
    return "no decision", None


def ends(lines):
    """Each line that was once settled as for the lamp, with what came of it."""
    by_time = sorted((name for name in lines if lines[name]["first"]), key=lambda name: lines[name]["first"])
    place, out = {name: n for n, name in enumerate(by_time)}, []
    for name in by_time:
        line = lines[name]
        settled = [(at, body) for at, body in line["verdicts"] if body.get("settled")]
        opened = [at for at, body in settled if body["called"]["open"]]
        if line["typed"] or not opened or any(body.get("kind") in ("stop", "pause") and body["called"]["open"] for _, body in settled):
            continue
        end, code = own_end(line)
        if end not in ("heard", "acted") and not settled[-1][1]["called"]["open"]:
            end, code = "taken back", settled[-1][1].get("kind")
        elif end in ("newer", "no decision"):
            # The next line for the lamp that anything came of, if none between ended by itself in nothing.
            for later in by_time[place[name] + 1:]:
                other = lines[later]
                if other["first"] - opened[0] > 60_000:
                    break
                if not any(body.get("settled") and body["called"]["open"] for _, body in other["verdicts"]):
                    continue
                theirs = own_end(other)[0]
                if theirs in ("heard", "acted") and end == "newer":
                    end, code = "with a newer", theirs
                    break
                if theirs != "newer":
                    break
            if end == "newer":
                end = "newer unheard"
        out.append((name, opened[0], end, code))
    return out


def doubtful(lines):
    """Settled as not for the lamp, with a sign that it was."""
    calls = sorted((line["first"], line["voice"]) for line in lines.values() if line["first"] and line["voice"] and any(body.get("settled") and body["called"]["open"] and body.get("name_confirmed") for _, body in line["verdicts"]))
    count, some = collections.Counter(), []
    for name, line in lines.items():
        settled = [body for _, body in line["verdicts"] if body.get("settled")]
        if line["typed"] or not line["final"] or not settled or any(body["called"]["open"] or body.get("kind") in ("stop", "pause") for body in settled):
            continue
        count["settled as not for it"] += 1
        signs = [sign for sign, so in (("name confirmed", any(body.get("name_confirmed") for body in settled)), ("first taken as for it", any(body["called"]["open"] for _, body in line["verdicts"])),
                 ("the same voice called soon after", line["voice"] and any(voice == line["voice"] for _, voice in calls[bisect.bisect_right(calls, (line["final"], 1 << 62)):bisect.bisect_right(calls, (line["final"] + AGAIN_MS, 1 << 62))]))) if so]
        count.update(signs)
        count["two of these signs"] += len(signs) > 1
        if len(signs) > 1:
            some.append((line["final"], name, signs, line["words"]))
    return count, sorted(some)


def trail(told, lines, views, leaves, name, since, journal):
    names, line, rows = {name: "this"}, lines[name], []
    short = lambda one: names.setdefault(one, f"line {len(names) + 1}") if one in lines else "none"
    decided = {body["id"]: body["cause_id"] for _, topic, body in told if topic == "mind/decision" and body.get("cause") == "line"}
    begins = line["first"] - 5_000
    for at, topic, body in told[bisect.bisect_left(told, begins, key=lambda one: one[0]):]:
        if at > since + TRAIL_MS:
            break
        if topic == "act/progress" and (body["kind"] == "speech" or name in (body.get("asked_by"), decided.get(body.get("cause"), body.get("cause")))):
            cause = decided.get(body.get("cause"), body.get("cause"))
            whose = f"to {short(cause)}" if cause in lines else "of its own"
            rows.append((at, f"{body['kind']} {whose}: {body['status']}" + "".join(f", {key} {body[key]}" for key in ("why", "by") if body.get(key))))
        elif topic == "call/verdict" and body.get("line") and (body.get("settled") or body["line"] == name):
            if body["called"]["open"] or body["line"] == name or body["line"] in names:
                rows.append((at, f"{short(body['line'])} {'settled' if body.get('settled') else 'for now'} {'for it, ' + str(body['called'].get('why')) if body['called']['open'] else 'not for it'}"
                             + (f", {body['kind']}" if body.get("kind") not in (None, "call") else "") + (f", said over {'+'.join(body['over'])}" if body.get("over") else "")))
        elif topic == "call/pause" and body.get("leaves"):
            rows.append((at, f"{short(body['line'])} leaves the answer to {short(body['leaves'])} as it is"))
        elif topic == "mind/decision" and body.get("cause") == "line":
            rows.append((at, f"answer to {short(body['cause_id'])}" + "".join(f" + {short(one)}" for one in body.get("also", [])) + f": {'said' if body.get('said') else 'quiet, ' + str(body.get('quiet'))}, {len(body.get('acts', []))} acts"))
        elif topic == "hearing/line" and body.get("final") and body.get("opened") != "typed":
            rows.append((at, f"{short(body['line'])} is over, {len((body.get('words') or '').split())} words, second reading {body.get('again')}{', another number of voice' if (body.get('sound') or {}).get('voice') not in (None, line['voice']) else ''}"))
    rows += [(at, "journal: " + what) for at, what in journal.get(name, [])]
    seen = bisect.bisect_right([at for at, _ in views], since) - 1
    out = [f"      {line['words']} words in {line['ms'] / 1000:.1f} s, {'turned to it' if line['faced'] else 'nobody turned to it'}, {views[seen][1] if seen >= 0 else None} in view, second reading {line['again']}"
           + (f", behind {short(leaves[name])}" if name in leaves else "")]
    last = None
    for at, what in sorted(rows):
        if what != last:
            out.append(f"      {(at - since) / 1000:+.1f} s  {what}")
        last = what
    return out


# How an answer ended, and what it waited for: codes and times of the mind's own. Its other lines of a line may hold a cause in free text, so none of them is printed.
CODES = re.compile(r"pai-mind: line (\S+): ((?:whole|cut|superseded|model_failed|model_empty|usage_limit|no_words|stop|pause|stopped|shut|forgotten); first words (?:\d+ ms|none), the end \d+ ms after it came; \d+ acts"
                   r"|its acts wait(?:: a newer line of the voice's is under way|ed \d+ ms on a newer line))")


def journal_of(names):
    out = collections.defaultdict(list)
    for name in names:
        with (slow.gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if (found := CODES.search(text)) and (head := re.match(r"\d+\.\d+", text)):
                    out[found[1]].append((float(head[0]) * 1000, found[2]))
    return out


def tell(told, journal):
    told, lines, views, leaves = read(told)
    came = ends(lines)
    never = [one for one in came if one[2] in ("the voice", "the mind", "newer unheard", "no decision")]
    count = collections.Counter(end for _, _, end, _ in came)
    out = [f"{len(came)} lines were settled as said to the lamp; never answered: {len(never)}", "", "| what came of it | lines | codes |", "|---|---:|---|"]
    for end in ("heard", "acted", "with a newer", "taken back", "stopped", "the voice", "the mind", "newer unheard", "no decision"):
        codes = collections.Counter(code for _, _, of, code in came if of == end and code)
        out.append(f"| {end} | {count[end]} | {', '.join(f'{code} {n}' for code, n in codes.most_common())} |")
    count, some = doubtful(lines)
    out += ["", f"let go as not for the lamp: {count['settled as not for it']}; of these with a sign that it was: " + ", ".join(f"{sign} {count[sign]}" for sign in ("name confirmed", "first taken as for it", "the same voice called soon after", "two of these signs"))]
    out += [f"  {slow.clock(at)}  {' + '.join(signs)}, {words} words   {name[-14:]}" for at, name, signs, words in some[:40]]
    known = {body["id"] for _, topic, body in told if topic == "mind/decision"} | set(lines)
    loose = {body["id"]: at for at, topic, body in told if topic == "act/progress" and body["kind"] == "speech" and body["status"] == "started" and str(body.get("cause", "")).startswith("d-") and body["cause"] not in known}
    near = sum(any(at < other <= at + 30_000 for other in loose.values()) for _, at, _, _ in never)
    out += ["", f"spoken for a decision nobody told of: {len(loose)}, within 30 s after one that was never answered: {near}", "", "each that was never answered:"]
    for name, at, end, code in never:
        next_ = [one for one in came if at < one[1] <= at + 30_000]
        out += [f"  {slow.clock(at)}  {end}{', ' + code if code else ''}; {'they said something to it again after ' + format((next_[0][1] - at) / 1000, '.1f') + ' s, ' + next_[0][2] if next_ else 'nothing was said to it for 30 s'}   {name[-14:]}"]
        out += trail(told, lines, views, leaves, name, at, journal)
    return out, came


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--journal", action="append", default=[])
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    told = [row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends]
    print("\n".join(tell(told, journal_of(args.journal))[0]))


def test():
    base = 1_798_000_000_000
    told = []
    row = lambda at, topic, **body: told.append((base + at, topic, body))

    def line(at, name, open_=True, voice=None, **more):
        row(at, "hearing/line", line=name, final=True, words="secret words", sound={"for_ms": 900, "voice": voice})
        row(at + 100, "call/verdict", line=name, settled=True, called={"open": open_, **({"why": "name"} if open_ else {})}, **more)

    def decided(at, name, quiet=None, also=(), acts=(), id_=None):
        row(at, "mind/decision", id=id_ or f"d-{name}", cause="line", cause_id=name, also=list(also), acts=list(acts), said=quiet is None, **({"quiet": quiet} if quiet else {}))

    speech = lambda at, name, status, **more: row(at, "act/progress", id=f"s-{name}", status=status, kind="speech", what="say", cause=f"d-{name}", **more)
    minute = 100_000
    line(0, "heard"), speech(900, "heard", "started"), decided(1_000, "heard")
    # Answered together with the next: the one answer names both.
    line(minute, "beside"), line(minute + 900, "both"), speech(minute + 1_900, "both", "started"), decided(minute + 2_000, "both", also=["beside"])
    line(2 * minute, "light"), row(2 * minute + 500, "act/progress", id="l", status="started", kind="light", what="light.warm", asked_by="light"), decided(2 * minute + 900, "light", "acted", acts=[{}])
    line(3 * minute, "gave way"), decided(3 * minute + 900, "gave way", "superseded"), line(3 * minute + 2_000, "newer"), speech(3 * minute + 3_000, "newer", "started"), decided(3 * minute + 3_100, "newer")
    line(4 * minute, "back"), row(4 * minute + 500, "call/verdict", line="back", settled=True, called={"open": False})
    line(5 * minute, "hushed"), decided(5 * minute + 500, "hushed", "stopped")
    line(6 * minute, "refused"), speech(6 * minute + 900, "refused", "stopped", why="late", by="pai-act"), decided(6 * minute + 950, "refused", "unsaid")
    line(7 * minute, "empty"), decided(7 * minute + 900, "empty", "model_empty")
    line(8 * minute, "lost"), decided(8 * minute + 900, "lost", "superseded"), line(8 * minute + 1_000, "lost too"), decided(8 * minute + 2_000, "lost too", "model_failed")
    line(9 * minute, "untold")
    # Heard at its first words, and told once more as it is over: one decision.
    line(10 * minute, "twice"), speech(10 * minute + 500, "twice", "started"), decided(10 * minute + 500, "twice"), decided(10 * minute + 2_000, "twice")
    line(11 * minute, "not for it", False, 5), line(11 * minute + 9_000, "calls", True, 5, name_confirmed=True), speech(11 * minute + 9_900, "calls", "started"), decided(11 * minute + 9_950, "calls")
    line(12 * minute, "a stop", False, kind="stop")
    # One that says nothing more of itself and is followed by one that was heard isn't excused by it.
    line(13 * minute, "passed over"), line(13 * minute + 5_000, "after it"), speech(13 * minute + 6_000, "after it", "started"), decided(13 * minute + 6_100, "after it")
    # Spoken for a decision nobody told of: said beside, as it may have been an answer.
    speech(14 * minute, "unknown", "started")
    out, came = tell(told, {"empty": [(base + 7 * minute + 800, "whole; first words none")]})
    assert {name: (end, code) for name, _, end, code in came} == {
        "heard": ("heard", None), "beside": ("heard", None), "both": ("heard", None), "light": ("acted", None), "gave way": ("with a newer", "heard"), "newer": ("heard", None),
        "back": ("taken back", None), "hushed": ("stopped", "stopped"), "refused": ("the voice", "stopped late by pai-act"), "empty": ("the mind", "model_empty"),
        "lost": ("newer unheard", "superseded"), "lost too": ("the mind", "model_failed"), "untold": ("no decision", None), "twice": ("heard", None), "calls": ("heard", None),
        "passed over": ("no decision", None), "after it": ("heard", None)}, came
    text = "\n".join(out)
    assert "17 lines were settled as said to the lamp; never answered: 6" in text and "let go as not for the lamp: 1;" in text and "the same voice called soon after 1" in text, text
    assert "spoken for a decision nobody told of: 1, within 30 s after one that was never answered: 0" in text, text
    assert "journal: whole; first words none" in text and "secret" not in text, text
    assert not CODES.search("pai-mind: line a: its yes waits: whatever they said")
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
