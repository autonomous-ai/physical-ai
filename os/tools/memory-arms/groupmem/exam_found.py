#!/usr/bin/env python3
"""bench.py's found.jsonl in the form that os/tools/memory-exam/answer.py reads, so that every memory gets the exam's one page. Prints counts alone.

    exam_found.py FOUND OUT

What a memory told stands whole where ours tells what it remembers; nothing stands before it, as no other memory has notes that
are there unasked. `rows` are the lines it named, if it names any. A question it failed on stays a failed one."""
import json, os, sys

os.umask(0o077)
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8")]
with open(sys.argv[2], "x", encoding="utf-8") as out:
    for row in rows:
        told = {"failed": row["failed"]} if row.get("failed") else {"now_ms": row["at_ms"], "standing": "", "thinking_back": [row["found"]] if row["found"] else [],
                                                                     "rows": row.get("ids", []), "standing_rows": []}
        out.write(json.dumps({"id": row["id"], "q": row["text"], "ms": round(row.get("ms") or 0), **told}, ensure_ascii=False) + "\n")
print(len(rows), "questions,", sum(bool(row.get("failed")) for row in rows), "failed,", sum(not row.get("found") for row in rows), "with nothing found")
