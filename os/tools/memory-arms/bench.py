#!/usr/bin/env python3
"""Gives one arm the record and the questions, keeps what it finds, and counts what needs no model. README.md has the whole of it.

    bench.py made-up OUT -- ARM [ARG…]      the fictional month of os/fixtures/memory-bench/development
    bench.py FOLDER OUT -- ARM [ARG…]       a record of its own: FOLDER/lines.jsonl, FOLDER/questions.jsonl

OUT is a new folder, private to this user. Its found.jsonl holds what was found, so people's words: it stays on this machine.
What is printed is counts and times."""
import json, os, re, statistics, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
MADE_UP = os.path.join(HERE, "../../fixtures/memory-bench/development")
QUIET_MS = 5 * 60_000


def read(*path):
    with open(os.path.join(*path), encoding="utf-8") as rows:
        return [json.loads(row) for row in rows if row.strip()]


def in_talks(lines):
    """Each line with its talk: a new one after five quiet minutes, or the record's own."""
    talk, last = 0, None
    for line in lines:
        if "talk" in line:
            yield line
            continue
        talk += last is None or line["at_ms"] - last > QUIET_MS
        last = line["at_ms"]
        yield {**line, "talk": f"t{talk}"}


def made_up():
    """The month's lines, the questions with the line each comes after, and the two forgets with what they take."""
    key = {row["record_id"]: row for row in read(MADE_UP, "answer-key.jsonl")}
    facts = json.load(open(os.path.join(MADE_UP, "persona.json"), encoding="utf-8"))["facts"]
    values = {fact["id"]: fact["value"] for fact in facts}
    lines, forgets, after, last = [], {}, {}, None
    for event in read(MADE_UP, "events.jsonl"):
        if event["kind"] == "utterance":
            who = event["person_id"] or event["person"]
            room = [who] if event["presence"] == "owner_alone" else []
            for part, by, words, late in (("", who, event["heard"], 0), ("-lamp", "lamp", event["said"], 1000)):
                if words:
                    last = event["record_id"] + part
                    lines.append({"id": last, "at_ms": event["at_unix_ms"] + late, "who": by, "room": room,
                                  "heard": event["stt_confidence"] if by != "lamp" else None, "text": words})
            if event["heard"].startswith("Please forget my "):
                label = event["heard"][len("Please forget my "):].split(" and ")[0]
                fact = next(fact["id"] for fact in facts if fact["label"] == label)
                ids = [line["id"] for line in lines if (key.get(line["id"]) or {}).get("fact_id") == fact]
                forgets[last] = {"ids": ids, "value": values[fact]}
        after[event["record_id"]] = last
    questions = [{"id": q["id"], "category": q["category"], "after": after[q["after_record"]], "text": q["query"]["heard"],
                  "at_ms": q["query"]["at_unix_ms"], "who": q["query"]["person_id"] or q["query"]["person"],
                  "rule": q["rule"], "evidence": q["evidence_ids"]} for q in read(MADE_UP, "questions.jsonl")]
    return lines, questions, forgets


class Arm:
    def __init__(self, command, folder):
        self.program = subprocess.Popen([*command, folder], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def ask(self, **asked):
        """The arm's answer and how long it took, in ms."""
        begun = time.perf_counter()
        self.program.stdin.write(json.dumps(asked) + "\n")
        self.program.stdin.flush()
        row = self.program.stdout.readline()
        if not row:
            sys.exit(f"bench: the arm ended during {asked['op']} (exit {self.program.wait()})")
        return json.loads(row), (time.perf_counter() - begun) * 1000


def says(found, value):
    return re.search(r"(?<!\w)" + re.escape(value.lower()) + r"(?!\w)", found.lower()) is not None


def play(arm, lines, questions, forgets, keep):
    """The record in order, each question once the record has come to its line. The load's time is the arm's own, in s."""
    loading, unable, due, forgot = 0.0, {}, {}, []
    for question in questions:
        due.setdefault(question["after"], []).append(question)

    def do(**asked):
        answer, ms = arm.ask(**asked)
        if "cannot" in answer:
            unable[asked["op"]] = answer["cannot"]
        return answer, ms
    waiting = []

    def load():
        nonlocal loading, waiting
        while waiting:
            talk = [line for line in waiting if line["talk"] == waiting[0]["talk"]]
            loading, waiting = loading + do(op="load", lines=talk)[1] / 1000, waiting[len(talk):]
    for at, line in enumerate(lines):
        waiting.append(line)
        if line["id"] in forgets or line["id"] in due or at + 1 == len(lines) or lines[at + 1]["talk"] != line["talk"]:
            load()
        if line["id"] in forgets:
            took = do(op="forget", ids=forgets[line["id"]]["ids"])[1]
            looked = do(op="look", words=forgets[line["id"]]["value"])[0]
            forgot.append({"s": round(took / 1000, 1), "places_left": looked.get("places"), "files_left": looked.get("files")})
        if line["id"] in due:
            loading += do(op="settle")[1] / 1000
            for question in due.pop(line["id"]):
                answer, ms = do(op="ask", text=question["text"], at_ms=question["at_ms"], who=question["who"])
                keep({**question, "found": answer.get("found", ""), "ids": answer.get("ids", []), "ms": ms, **{name: answer[name] for name in ("answer", "first_ms") if name in answer}})
    if due:
        sys.exit(f"bench: {sum(map(len, due.values()))} question(s) come after a line the record doesn't have")
    end = do(op="look", words="")[0]
    return loading, unable, {"forgets": forgot, "talks": end.get("talks"), "talks_that_left_no_memory": end.get("empty")}


def count(kept, forgets, loading, unable, store, lines):
    exact = [q for q in kept if q["rule"].get("kind") == "exact" and q["evidence"]]
    held = [q for q in exact if any(says(q["found"], value) for value in q["rule"]["answers"])]
    sourced = [q for q in kept if q["evidence"] and q["ids"]]
    changed = [q for q in exact if q["rule"].get("forbidden")]
    stale = [q for q in changed if q not in held and any(says(q["found"], old) for old in q["rule"]["forbidden"])]
    order = {line["id"]: at for at, line in enumerate(lines)}
    leaked = [q for q in kept for at, gone in forgets.items() if order[at] <= order[q["after"]] and says(q["found"], gone["value"])]
    ms = sorted(q["ms"] for q in kept)
    size = [len(q["found"]) for q in kept]
    return {
        "questions": len(kept), "answer_in_what_was_found": f"{len(held)} of {len(exact)}",
        "of_them_changed_facts": f"{sum(q in held for q in changed)} of {len(changed)}", "only_the_old_value_found": len(stale),
        "a_source_line_found": f"{sum(bool(set(q['ids']) & set(q['evidence'])) for q in sourced)} of {len(sourced)}",
        "forgotten_words_found": len(leaked), **store,
        "ask_ms_median": round(statistics.median(ms), 1), "ask_ms_p95": round(ms[int(len(ms) * 0.95)], 1),
        "characters_found_median": round(statistics.median(size)), "load_s": round(loading, 1), "lines": len(lines),
        "asked_inside_a_talk": sum(order[q["after"]] + 1 < len(lines) and lines[order[q["after"]] + 1]["talk"] == lines[order[q["after"]]]["talk"] for q in kept),
        "cannot": unable}


def main():
    if "--" not in sys.argv or sys.argv.index("--") != 3 or len(sys.argv) < 5:
        sys.exit(__doc__)
    record, out, command = sys.argv[1], sys.argv[2], sys.argv[4:]
    os.umask(0o077)
    os.makedirs(os.path.join(out, "arm"))
    lines, questions, forgets = made_up() if record == "made-up" else (read(record, "lines.jsonl"), read(record, "questions.jsonl"), {})
    lines, kept = list(in_talks(lines)), []
    arm = Arm(command, os.path.abspath(os.path.join(out, "arm")))
    about = arm.ask(op="about")[0]
    with open(os.path.join(out, "found.jsonl"), "w", encoding="utf-8") as rows:
        def keep(row):
            kept.append(row)
            rows.write(json.dumps(row, ensure_ascii=False) + "\n")
            rows.flush()
        loading, unable, store = play(arm, lines, questions, forgets, keep)
    arm.program.stdin.close()
    counts = {"arm": about, "exit": arm.program.wait(), **count(kept, forgets, loading, unable, store, lines)}
    json.dump(counts, open(os.path.join(out, "counts.json"), "w"), indent=1)
    print(json.dumps(counts, indent=1))


main()
