#!/usr/bin/env python3
"""Can one thing be known again by one name, so that a program can count it? On EgoLife's week (egolife.py), for its questions on habits and on who with whom.

    how_often.py name RECORD OUT          the model goes through the week once, a part at a time, and says who does what in which half minutes. It is shown
                                          the names it has used already and takes one of them where it fits. OUT/named.jsonl; begun again it goes on
    how_often.py choose RECORD OUT        each question twice: with nothing, and with the count alone. OUT/blind.jsonl, OUT/counted.jsonl
    how_often.py score RECORD OUT [ARM…]  the numbers against the bar; ARM is an arm's folder with its chosen.jsonl (egolife.py choose)

The count is arithmetic: how many half minutes, on how many days, between which hours, up to the moment of the question. Who said how much is
counted from the record's own speakers, with no model. Questions with an odd number were looked at while this was written, those with an
even one were not: the bar is on the even ones."""
import collections, concurrent.futures, json, os, re, sys, urllib.request
from datetime import datetime

from egolife import CHOOSE, ZONE, rows, write

PART, ROWS, KINDS = 60, 400, ("HabitInsight", "RelationMap")
NAME = """You keep the list of what people do, so that a program can count it. Below are numbered half minutes, seen by a camera that Jake wears. For each \
thing that somebody does in them write one line: who | does what | the numbers of all half minutes in which they do it. "Does what" is a short name of two to \
five words, with the thing or the person it is done with: "cooks", "drinks coffee", "shops with Tasha", "rides in a taxi". Under it are the names used so far. \
Where one of them means the same, write it letter for letter, also if the words in the half minute are others; only for something new make a new name. Leave \
out mere movements of a hand, a head or the camera. Write the lines alone."""


def ask(system, words, most):
    body = {"model": "bench", "temperature": 0, "max_tokens": most, "messages": [{"role": "system", "content": system}, {"role": "user", "content": words}]}
    request = urllib.request.Request(f"{os.environ['BENCH_MODEL_URL'].rstrip('/')}/chat/completions", json.dumps(body).encode(), {"content-type": "application/json", "authorization": "Bearer none"})
    with urllib.request.urlopen(request, timeout=300) as answer:
        said = json.loads(answer.read())["choices"][0]
    return said["message"]["content"] or "", said.get("finish_reason")


def name(record, out):
    os.makedirs(out, exist_ok=True)
    path = os.path.join(out, "named.jsonl")
    done = rows(path) if os.path.exists(path) else []
    seen = [line for line in rows(record, "lines.jsonl") if line["who"] == "camera" and not line["id"].startswith("day")]
    parts = [seen[at:at + PART] for at in range(0, len(seen), PART)]
    used = collections.Counter(one["does"] for row in done for one in row["what"])
    with open(path, "a", encoding="utf-8") as file:
        for n in range(len(done), len(parts)):
            part = parts[n]
            words = "\n".join(f"{at}. {line['text']}" for at, line in enumerate(part, 1)) + "\n\nNames used so far:\n" + ("\n".join(one for one, _ in used.most_common(1500)) or "(none)")
            said, ended = ask(NAME, words, 4000)
            what, odd = [], 0
            for row in filter(str.strip, said.splitlines()):
                cells = [cell.strip(" *-`") for cell in row.split("|")]
                which = sorted({int(x) for x in re.findall(r"\d+", cells[2])} & set(range(1, len(part) + 1))) if len(cells) == 3 else []
                if not which or not cells[0] or not cells[1]:
                    odd += 1
                    continue
                what.append({"who": cells[0], "does": cells[1].lower(), "at_ms": [part[at - 1]["at_ms"] for at in which], "known": cells[1].lower() in used})
            used.update(one["does"] for one in what)
            file.write(json.dumps({"part": n, "what": what, "odd": odd, "ended": ended}, ensure_ascii=False) + "\n")
            file.flush()
    print("parts", len(parts), "names", len(used))


def counted(named, lines, question):
    """The count as it stands when the question is asked; of more than ROWS rows those that share a word with the question, then the most frequent."""
    at, held = question["at_ms"], collections.defaultdict(set)
    for row in named:
        for one in row["what"]:
            held[one["who"], one["does"]].update(ms for ms in one["at_ms"] if ms < at)
    for line in lines:
        if line["who"] != "camera" and line["at_ms"] < at:
            held[line["who"], "says something"].add(line["at_ms"] // 30_000 * 30_000)
    asked = {word[:5] for word in re.findall(r"[a-z]{4,}", question["text"].lower())} | ({"jake"} if re.search(r"\b(I|me|my)\b", question["text"]) else set())
    order = sorted(((who, does, when) for (who, does), when in held.items() if when),
                   key=lambda one: (-len(asked & {word[:5] for word in re.findall(r"[a-z]{4,}", f"{one[0]} {one[1]}".lower())}), -len(one[2])))[:ROWS]
    clock = lambda ms: datetime.fromtimestamp(ms / 1000, ZONE)  # noqa: E731
    told = []
    for who, does, when in order:
        hours = sorted(clock(ms).strftime("%H:%M") for ms in when)
        told.append(f"{who} | {does} | {len(when)} half minutes | on {len({clock(ms).date() for ms in when})} days | {hours[0]} to {hours[-1]}")
    return "who | does what | how long in all | on how many days | between\n" + "\n".join(told)


def choose(record, out):
    named, lines, key = rows(out, "named.jsonl"), rows(record, "lines.jsonl"), {row["id"]: row for row in rows(record, "choices.jsonl")}
    asked = [q for q in rows(record, "questions.jsonl") if q["category"] in KINDS]

    def one(question, table):
        now = datetime.fromtimestamp(question["at_ms"] / 1000, ZONE)
        answers = "\n".join(f"{letter}. {text}" for letter, text in zip("ABCD", key[question["id"]]["answers"]))
        found = counted(named, lines, question) if table else "(nothing)"
        said, _ = ask(CHOOSE, f"Now: {now:%A %Y-%m-%d %H:%M}\nJake asks: {question['text']}\n{answers}\n\nWhat his memory found:\n{found}", 20)
        letter = re.match(r"\W*([ABCD])\b", said) or re.search(r"\b([BCD])\b", said)
        return {"id": question["id"], "chosen": letter[1] if letter else None, "letters": len(found)}
    for file, table in (("blind", False), ("counted", True)):
        with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("BENCH_AT_ONCE", "4"))) as pool:
            write(os.path.join(out, file + ".jsonl"), pool.map(lambda q, t=table: one(q, t), asked))


def score(record, out, *arms):
    key = {row["id"]: row for row in rows(record, "choices.jsonl")}
    named = rows(out, "named.jsonl")
    what = [one for row in named for one in row["what"]]
    often = collections.Counter(one["does"] for one in what)
    later = [one for row in named[len(named) // 2:] for one in row["what"]]
    print(f"lines {len(what)} · names {len(often)}, {sum(n == 1 for n in often.values())} of them once · in the week's second half {sum(one['known'] for one in later)} of {len(later)} lines "
          f"take a name already there · rows of another form {sum(row['odd'] for row in named)} · parts cut off {sum(row['ended'] != 'stop' for row in named)} of {len(named)}")
    right = {}
    for label, path in [("nothing", os.path.join(out, "blind.jsonl")), ("the count", os.path.join(out, "counted.jsonl"))] + [(os.path.basename(arm.rstrip("/")), os.path.join(arm, "chosen.jsonl")) for arm in arms]:
        chosen = {row["id"]: row["chosen"] for row in rows(path)}
        cells = []
        for kind in KINDS:
            for even in (False, True):
                ids = [n for n, row in key.items() if row["category"] == kind and (int(n) % 2 == 0) == even]
                hit = sum(chosen.get(n) == key[n]["right"] for n in ids)
                right[label, kind, even] = hit
                cells.append(f"{kind} {'even' if even else 'odd'} {hit} of {len(ids)}")
        print(f"{label:10} " + " · ".join(cells))
    sums = [sum(right[label, kind, True] for kind in KINDS) for label in ("nothing", "the count")]
    share = sum(one["known"] for one in later) / max(1, len(later))
    print(f"BAR, the even ones: the count {sums[1]}, nothing {sums[0]}, at least 15 more wanted: {'HELD' if sums[1] - sums[0] >= 15 else 'MISSED'} · "
          f"names taken again {share:.0%}, at least 50% wanted: {'HELD' if share >= 0.5 else 'MISSED'}")


if __name__ == "__main__":
    if len(sys.argv) < 4 or sys.argv[1] not in ("name", "choose", "score"):
        sys.exit(__doc__)
    os.umask(0o077)
    globals()[sys.argv[1]](*sys.argv[2:])
