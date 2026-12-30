"""For the counts, never for the lamp: which lines were a list's own, played from a loudspeaker while somebody sat in view. Nobody in view said those, so a face beside one is surely wrong: the only lines of a day whose speaker is known
without anybody writing it down. By the player's own record, `cases.jsonl` (or `.gz`) with `said`: [{from: ms, words}]. A line is one of them if it was over within half a minute of the play's beginning and three in four of its words, three at
least, are the play's: so one in which somebody in the room spoke along is left out, as they may be the one it was given to. What was typed made no sound and is none (`called.why`)."""
import collections
import gzip
import json
import pathlib
import re

EARLY_MS, LATE_MS, SHARE, LEAST = 3_000, 30_000, 0.75, 3


def split(words):
    return re.findall(r"[a-z0-9']+", (words or "").lower().replace("’", "'"))


def plays(folders):
    """[(ms, its words)] of what was played, in order. The clock is that of the record beside it."""
    out = []
    for folder in folders:
        path = pathlib.Path(folder) / "cases.jsonl"
        with (open(path, encoding="utf-8") if path.exists() else gzip.open(f"{path}.gz", "rt", encoding="utf-8")) as rows:
            for case in map(json.loads, filter(str.strip, rows)):
                out += [(one["from"], split(one["words"])) for one in case.get("said") or [] if one.get("words") and one.get("from") is not None and not one.get("refused")]
    return sorted(out)


def lines(rows, played, line_topic, verdict_topic):
    """The names of the lines that were played. `rows`: [(ms, topic, body)]."""
    typed = {body["line"] for _, topic, body in rows if topic == verdict_topic and body and (body.get("called") or {}).get("why") == "typed"}
    names = set()
    for at, topic, body in rows:
        if topic != line_topic or not body or not body.get("final") or body.get("line") in typed:
            continue
        said = split(body.get("words"))
        for begun, words in played:
            if len(said) >= LEAST and begun - EARLY_MS <= at <= begun + LATE_MS and sum((collections.Counter(said) & collections.Counter(words)).values()) >= SHARE * len(said):
                names.add(body["line"])
    return names
