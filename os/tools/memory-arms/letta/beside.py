#!/usr/bin/env python3
"""What has to stand beside Letta Code's number, counted after a run; no word of anybody's is printed.

    beside.py OUT CALLS     OUT of bench.py, and the broker's file of calls

`found` is only its reply and its look-ups. What it really had before it are the tokens of its calls: here for each question the
largest of its calls and the sum of them. The questions are told from the pieces by the clock: for a record asked at its end alone."""
import glob, json, os, statistics, subprocess, sys

out, calls = sys.argv[1:]
found = [json.loads(row) for row in open(os.path.join(out, "found.jsonl"), encoding="utf-8")]
calls = sorted((row for row in map(json.loads, open(calls, encoding="utf-8")) if row["for"] == "letta"), key=lambda row: row["at"])
state = os.path.join(out, "arm/letta/state")
entries = [json.loads(row) for path in glob.glob(f"{state}/conversations/*/messages.jsonl") for row in open(path, encoding="utf-8")]
pieces = 0
where = []
for entry in entries:
    pieces += entry["type"] == "message" and entry["message"]["role"] == "user"
    if entry["type"] == "compaction":
        where.append(pieces - 1)  # its first message is ours, before the record
notes = [path for path in glob.glob(f"{state}/memfs/*/memory/**/*.md", recursive=True)]
written = sum(len(subprocess.run(["git", "-C", path, "log", "--format=%h"], capture_output=True, text=True).stdout.split()) for path in glob.glob(f"{state}/memfs/*/memory"))

end, asked = calls[-1]["at"] + calls[-1]["s"], []
for row in reversed(found):                                  # back from the last one; a second or so lies between two of them
    begun = end - row["ms"] / 1000 - 1.5
    mine = [call for call in calls if begun <= call["at"] < end]
    asked.append([call["in"] or 0 for call in mine])
    end = min([call["at"] for call in mine], default=begun)
largest, total = [max(one, default=0) for one in asked], [sum(one) for one in asked]
taking_in = [call for call in calls if call["at"] < end]
print(json.dumps({
    "questions": len(found), "tokens_before_it_at_a_question_median": round(statistics.median(largest)), "most": max(largest),
    "tokens_read_for_a_question_in_all_median": round(statistics.median(total)), "calls_for_a_question_median": statistics.median(map(len, asked)),
    "questions_without_a_call_found": sum(not one for one in asked),
    "characters_handed_on_median": round(statistics.median(len(row["found"]) for row in found)), "only_a_reply_and_no_look_up": sum("\n\nWhat it looked up:\n\n" not in row["found"] for row in found),
    "made_its_conversation_smaller_at_piece": where, "calls_to_take_the_record_in": len(taking_in),
    "tokens_in": sum(call["in"] or 0 for call in taking_in), "tokens_out": sum(call["out"] or 0 for call in taking_in), "calls_that_failed": sum(call["status"] != 200 for call in calls),
    "notes_files": len(notes), "notes_characters": sum(os.path.getsize(path) for path in notes), "times_it_wrote_notes_down": written}, indent=1))
