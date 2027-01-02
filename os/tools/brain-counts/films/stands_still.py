"""stands_still.py REC.jsonl [SECONDS] [BEFORE]: each answer that stood still for SECONDS (3) or more, message by message: what came on the bus from BEFORE (6) s before it to 3 s after.
No word anybody said, no clock time, no line's own id: lines are L1, L2 ..., talks T1, T2 ..., and words are a count of letters. Times are seconds from where it fell silent."""
import base64
import json
import sys

TOPICS = {"hearing/turn", "hearing/line", "hearing/word", "call/pause", "call/verdict", "call/open", "mind/decision", "voice/saying", "voice/now", "speaker/played", "gate/hold", "gate/stop", "stop/heard", "stop/settled", "stop/maybe", "voice/progress", "speak/say/result"}
SHOWN = {"line", "state", "words", "since_us", "kind", "settled", "again", "called", "open", "to_others", "leaves", "answers", "owed", "silent", "heard", "of", "from", "to", "start_us", "end_us", "by", "care", "reason", "outcome", "status", "until_us", "at_us", "says", "whose", "holds", "decision", "faint", "beside", "over_voice", "score", "probability", "source"}
names = {}


def name(value, letter):
    return names.setdefault(value, f"{letter}{sum(1 for one in names.values() if one[0] == letter) + 1}")


def shown(key, value, zero):
    if value is None:
        return None
    if isinstance(value, bool):
        return value
    if isinstance(value, (int, float)):
        return f"{(value - zero) / 1e6:+.2f}s" if key.endswith("_us") and value > 1e7 else value
    if isinstance(value, dict):
        return {k: shown(k, v, zero) for k, v in value.items() if v is not None}
    if isinstance(value, list):
        return [shown(key, one, zero) for one in value[-3:]] if len(value) < 40 else f"<{len(value)} of them>"
    if key in ("line", "leaves", "answers", "newest"):
        return name(value, "L")
    if key in ("of", "id", "say", "goal"):
        return name(value, "T")
    # A name of ours is one short word; anything else may be what somebody said.
    return value if key in SHOWN and len(value) <= 24 and " " not in value and value.replace("_", "").isalpha() and value.islower() and key not in ("words", "says", "heard") else f"<{len(value)} letters>"


def main(path, least=3.0, before=6.0):
    rows, began, still = [], None, []
    with open(path, encoding="utf-8", errors="replace") as file:
        for text in file:
            if not any(f'"{topic}"' in text for topic in TOPICS):
                continue
            try:
                row = json.loads(text)
            except ValueError:
                continue
            head = row.get("header") or {}
            topic = head.get("topic") or row.get("topic")
            if topic not in TOPICS or "declaration" in row:
                continue
            at = row["recv_us"]
            if "payload_b64" not in row:
                rows.append((at, topic, {"notice": row.get("notice")}))
                continue
            try:
                body = json.loads(base64.b64decode(row["payload_b64"]))
            except ValueError:
                continue
            rows.append((at, topic, body))
            if topic == "voice/now":
                if body.get("silent") and began is None:
                    began = at
                elif not body.get("silent") and began is not None:
                    still.append((began, at))
                    began = None
    print(f"{len(rows)} messages, {len(still)} times silent within an answer, {sum(b - a >= least * 1e6 for a, b in still)} of {least:g} s or more")
    for a, b in still:
        if b - a < least * 1e6:
            continue
        print(f"\n== silent for {(b - a) / 1e6:.2f} s")
        last = {}
        for at, topic, body in rows:
            if not a - before * 1e6 <= at <= b + 3e6:
                continue
            told = {k: shown(k, v, a) for k, v in body.items() if v is not None and k != "at_us"}
            # What only says the same again each tenth of a second is told once.
            if topic in ("voice/progress", "voice/now", "gate/hold", "call/open", "stop/settled") and last.get(topic) == json.dumps(told):
                continue
            last[topic] = json.dumps(told)
            print(f"{(at - a) / 1e6:+7.2f}  {topic:16} {json.dumps(told)[:420]}")


if __name__ == "__main__":
    main(sys.argv[1], *map(float, sys.argv[2:])) if len(sys.argv) > 1 else sys.exit(__doc__)
