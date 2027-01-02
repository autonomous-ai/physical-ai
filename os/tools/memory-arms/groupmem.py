#!/usr/bin/env python3
"""GroupMemBench (github.com/UCSB-NLP-Chang/GroupMemBench, data CC BY 4.0) as a record for bench.py.

    groupmem.py CHECKOUT DOMAIN OUT     writes OUT/lines.jsonl and OUT/questions.jsonl, prints counts and no words

Written from the field list in its README, before anybody here had opened a question or an answer.

- All channels of a domain are one record, in the order of time, given whole before the first question.
- A line's speaker is told as the test's own baselines tell it to their model: user, role, channel, phase and topic. The marks
  that give an answer away or help nobody (`is_noise`, `is_decision_point`, ids, tone) are left out. Every arm gets the same.
- The lines come in pieces of 20, as they would while people talk: a memory that takes notes as it goes may do so.
- `asking_user_id` asks, one minute after the last message. The key is the test's own answer, as it is."""
import html, json, os, sys
from datetime import datetime
from zoneinfo import ZoneInfo

ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))  # the times have no zone; they are told as they stand
KINDS = ("multi_hop", "knowledge_update", "temporal", "user_implicit", "term_ambiguity", "abstention")
PIECE = 20


def main(checkout, domain, out):
    with open(os.path.join(checkout, "data/final", domain, f"synthetic_domain_channels_rolevariants_{domain}.json"), encoding="utf-8") as file:
        channels = json.load(file)
    lines = []
    for channel, messages in channels.items():
        for m in messages:
            text = " ".join(html.unescape(m["content"]).split())
            who = " / ".join([m["author"], *(str(tag) for tag in (m.get("role"), channel, m.get("phase_name"), m.get("topic")) if tag)])
            at = datetime.fromisoformat(m["timestamp"]).replace(tzinfo=ZONE)
            lines.append({"id": m["msg_node"], "at_ms": round(at.timestamp() * 1000), "who": who, "room": [], "heard": None, "text": text})
    lines.sort(key=lambda line: (line["at_ms"], int(line["id"].rsplit("_", 1)[1])))
    lines = [{**line, "talk": f"t{at // PIECE}"} for at, line in enumerate(lines)]
    questions = []
    for kind in KINDS:
        with open(os.path.join(checkout, "questions", domain, kind + ".jsonl"), encoding="utf-8") as rows:
            for q in map(json.loads, filter(str.strip, rows)):
                questions.append({"id": q["id"], "category": kind, "after": lines[-1]["id"], "text": q["question"], "at_ms": lines[-1]["at_ms"] + 60_000,
                                  "who": q["asking_user_id"], "rule": {"key": str(q["answer"]), "old": []}, "evidence": []})
    os.umask(0o077)
    os.makedirs(out)
    for name, rows in (("lines", lines), ("questions", questions)):
        with open(os.path.join(out, name + ".jsonl"), "x", encoding="utf-8") as file:
            file.writelines(json.dumps(row, ensure_ascii=False) + "\n" for row in rows)
    print(domain, "lines", len(lines), "characters", sum(len(line["who"]) + len(line["text"]) for line in lines), "questions",
          {kind: sum(q["category"] == kind for q in questions) for kind in KINDS}, "without an asker", sum(not q["who"] for q in questions),
          "ids twice", len(questions) - len({q["id"] for q in questions}))


main(*sys.argv[1:])
