#!/usr/bin/env python3
"""Asks our Qwen what "ours" would look up next, one question at a time, and keeps its replies. Begun again it goes on where it stopped.

    looks.py RECORDS QUESTIONS.jsonl REPLIES.jsonl     BENCH_MODEL_URL: broker.py's address

QUESTIONS is noted.py's: the ids of the question and of the lines shown, none of their words. Each question is put together from RECORDS and must have its checksum, else nothing is asked."""
import ast, hashlib, json, os, sys, time, urllib.request
from datetime import datetime
from zoneinfo import ZoneInfo

ARMS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "arms")
ZONE = ZoneInfo("Asia/Ho_Chi_Minh")


def taken(file, name):
    """A function's or a text's own source in an arm's program, so that there is no second copy of it here."""
    tree = ast.parse(open(os.path.join(ARMS, file), encoding="utf-8").read())
    one = next(x for x in tree.body if getattr(x, "name", None) == name or isinstance(x, ast.Assign) and getattr(x.targets[0], "id", None) == name)
    space = {"datetime": datetime, "ZONE": ZONE}
    exec(compile(ast.Module([one], []), file, "exec"), space)
    return space[name]


TOLD, LOOK = taken("search.py", "told"), taken("ask_again.py", "LOOK")


def told_lines(records, domain):
    with open(os.path.join(records, domain, "lines.jsonl"), encoding="utf-8") as rows:
        return {row["id"]: TOLD(row) for row in map(json.loads, rows)}


def heads(records, domain):
    """What stands above the lines, by the question's id: as ask_again.py writes it."""
    with open(os.path.join(records, domain, "questions.jsonl"), encoding="utf-8") as rows:
        return {row["id"]: f"Now: {datetime.fromtimestamp(row['at_ms'] / 1000, ZONE):%A %Y-%m-%d %H:%M}\n{row['who']} asks: {row['text']}" for row in map(json.loads, rows)}


def rebuilt(row, lines, above):
    shown = "\n".join(lines[key] for key in row["ids"]) or "(none)"
    return [{"role": "system", "content": LOOK}, {"role": "user", "content": f"{above[row['question']]}\n\nLines found:\n{shown}\n\n{row['after']}"}]


def main(records, questions, replies):
    rows = [json.loads(row) for row in open(questions, encoding="utf-8")]
    had = {json.loads(row)["sum"] for row in open(replies, encoding="utf-8")} if os.path.exists(replies) else set()
    lines = {domain: told_lines(records, domain) for domain in sorted({row["domain"] for row in rows})}
    above = {domain: heads(records, domain) for domain in lines}
    asked = [(row["sum"], rebuilt(row, lines[row["domain"]], above[row["domain"]])) for row in rows]
    wrong = sum(hashlib.sha256(json.dumps(messages, ensure_ascii=False).encode()).hexdigest() != name for name, messages in asked)
    if wrong:
        sys.exit(f"looks: {wrong} of {len(asked)} questions don't come out as they were: another record? Nothing was asked")
    print(f"{len(asked)} questions, all as they were; {sum(name in had for name, _ in asked)} have a reply already", flush=True)
    begun = time.time()
    for at, (name, messages) in enumerate(asked, 1):
        if name in had:
            continue
        body = {"model": "bench", "temperature": 0, "response_format": {"type": "json_object"}, "messages": messages}
        ask = urllib.request.Request(os.environ["BENCH_MODEL_URL"].rstrip("/") + "/chat/completions", json.dumps(body).encode(), {"content-type": "application/json"})
        with urllib.request.urlopen(ask, timeout=900) as answer:
            reply = json.loads(answer.read())["choices"][0]["message"]["content"] or ""
        with open(replies, "a", encoding="utf-8") as file:
            file.write(json.dumps({"sum": name, "reply": reply}, ensure_ascii=False) + "\n")
        if at % 50 == 0:
            print(f"{at} of {len(asked)}, {time.time() - begun:.0f} s", flush=True)
    print(f"all {len(asked)} have a reply, {time.time() - begun:.0f} s", flush=True)


if __name__ == "__main__":
    main(*sys.argv[1:])
