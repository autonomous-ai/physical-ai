"""Compare two core D22 blocks on the recording Mac. See LAMP.md for evidence requirements.

The bars, set on 30 December before anything had played. Over the 40 English prompts, of which at least 36 have to be read with both voices:
  wrong words   Phonon at most 1 in 100 more than the usual voice: held. More, and chance alone gives as much between these very pairs in over 1 of 20: not to be said. Else missed.
  a word left out with Phonon alone: the reader only finds it. An ear hears that clip: --heard ID=said or ID=missing. One missing: missed. One nobody has heard: open.
"held" wants both. "not to be said" and "open" are no green. Two voices exactly alike would have missed the first form of these bars 7 to 9 times in 10 (Echo, 8206333593)."""
import argparse
import base64
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import sys
import unicodedata

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "how_it_speaks")]
import lamp_score
import own_sound as audio


def load_run(folder):
    meta = json.loads((folder / "run.json").read_text())
    rows = list(audio.R.lines(folder / "plays.jsonl"))
    if meta["block"] != "core" or not meta["lamp"] or not meta["build"]:
        raise ValueError("Expected a core block")
    if len(rows) > 50 or len({r["id"] for r in rows}) != len(rows):
        raise ValueError("Duplicate or extra prompts")
    return (meta["lamp"], meta["build"]), rows


def clips(rows, bus):
    """Use the independent bus recording. Join by the exact SDK start, never by position."""
    ids = Counter(a["id"] for row in rows for a in row["events"]["act/progress"])
    starts, played, blocks = defaultdict(list), defaultdict(list), defaultdict(dict)
    bad, totals = set(), {}
    for path in audio.files(bus) if bus.is_dir() else [bus]:
        for rec in audio.R.lines(path):
            if not isinstance(rec, dict):
                continue
            header = rec.get("header") or {}
            topic = header.get("topic")
            if topic not in ("act/progress", "speaker/played", "speaker/play"):
                continue
            raw = base64.b64decode(rec["payload_b64"], validate=True)
            if topic == "speaker/play":
                head, _, pcm = raw.partition(b"\n")
                play = json.loads(head)
                key = play.get("of")
                if key in ids and play.get("last"):
                    totals[key] = play["from"] + len(pcm) // 2
                if key in ids and pcm:
                    offset = play["from"]
                    if (offset < 0 or len(pcm) % 2 or play.get("drop")
                            or blocks[key].setdefault(offset, pcm) != pcm):
                        bad.add(key)
                continue
            body = json.loads(raw)
            if topic == "speaker/played":
                if body.get("of") in ids:
                    played[body["of"]].append(body)
            elif (body.get("id") in ids and body.get("status") == "started"
                  and body.get("kind") == "speech" and body.get("what") == "say"):
                starts[body["id"]].append({k: body[k] for k in ("id", "at_us", "took_ms")})

    for row in rows:
        acts = row["events"]["act/progress"]
        if len(acts) != 1:
            continue
        key = acts[0]["id"]
        if ids[key] != 1 or starts[key] != acts or key in bad:
            continue
        samples = played[key]
        # The end may say no place of its own, 0 to 0, where the last stretch was told just before it (`own_sound.nowhere`): it's all of it then.
        if samples and samples[-1].get("ended") and audio.nowhere(samples[-1]) and key in totals:
            samples = samples[:-1] + [dict(samples[-1], **{"from": totals[key], "to": totals[key]})]
        evidence = {"act/progress": acts, "speaker/played": samples}
        timing, errors = lamp_score.inspect(dict(row, events=evidence))
        # A lost message of what was played is a hole in the record and none in the words: the end says how much sounded, and the
        # sound itself has to be whole. 44 of 456 answers had such a hole on 29 December, so of 80 clips hardly ever all would be left.
        if set(errors) - {"first", "sample-range"} or timing["first_ms"] < 0:
            continue
        sounding = [body for body in samples if body["to"] > body["from"]]
        if any(after["from"] < before["to"] for before, after in zip(sounding, sounding[1:])):
            continue
        # Its samples sounded, so its time was no gap either, as `silence` in by_kind.py has it.
        timing["largest_step_ms"] = max([0] + [(after["start_us"] - before["end_us"]) / 1000 - (after["from"] - before["to"]) / 24
                                                for before, after in zip(sounding, sounding[1:])])
        pcm = audio.whole(blocks[key], samples[-1]["to"])
        if pcm and any(pcm):
            yield row["id"], (key, acts[0]["at_us"]), audio.to_16k(pcm), timing


# Match spoken numbers to common written forms in the fixed core list.
SMALL = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = "zero ten twenty thirty forty fifty sixty seventy eighty ninety".split()


def number(n):
    if n < 20:
        return SMALL[n]
    unit, rest = (TENS[n // 10], n % 10) if n < 100 else (SMALL[n // 100] + " hundred", n % 100)
    return unit + (" " + number(rest) if rest else "")


def words(text):
    def expand(m):
        n, minutes = m.groups()
        hour = number(int(n))
        if minutes is None:
            return hour
        if minutes == "00":
            return hour + " oclock"
        return hour + (" oh " if minutes[0] == "0" else " ") + number(int(minutes))

    text = unicodedata.normalize("NFC", text.casefold()).replace("’", "'")
    text = re.sub(r"\$(\d+)\.(\d\d)\b", r"\1 dollars and \2 cents", text)
    text = re.sub(r"\$(\d+)", r"\1 dollars", text).replace("%", " percent")
    text = re.sub(r"\b(\d{1,3})(?::(\d\d))?\b", expand, text)
    text = re.sub(r"\bo[' ]clock\b", "oclock", text)
    units = "|".join(SMALL[1:] + TENS[2:])
    text = re.sub(rf"\bhundred and (?=(?:{units})\b)", "hundred ", text)
    return re.findall(r"[^\W_]+", text)


def edits(target, heard):
    """Unit-cost word distance, with deleted source positions. Prefer matches on tied paths."""
    prev = [(j, 0, ()) for j in range(len(heard) + 1)]
    for i, word in enumerate(target):
        row = [(i + 1, 0, tuple(range(i + 1)))]
        for j, actual in enumerate(heard):
            cost, matches, lost = prev[j]
            d, dm, dl = prev[j + 1]
            a, am, al = row[j]
            row.append(min((cost + (word != actual), matches - (word == actual), lost),
                           (d + 1, dm, dl + (i,)), (a + 1, am, al)))
        prev = row
    cost, _, lost = prev[-1]
    return cost, set(lost)


def read(rows, bus, cli, model):
    results = {}
    for i, _, pcm, timing in clips(rows, bus):
        text = audio.R.listen(pcm, "en", cli, model)
        tokens = words(text) if text and not text.strip().startswith(("[", "(")) else []
        results[i] = tokens, timing
    return results


ENOUGH, MORE, CHANCE = 36, 1, 0.05


def by_chance(pairs):
    """Exact one-sided probability under independent swaps of the voices within each prompt."""
    seen = 0
    ways = Counter({0: 1})
    for phonon, usual in pairs:
        difference = phonon - usual
        if not difference:
            continue  # both assignments give the same total
        seen += difference
        following = Counter()
        for total, count in ways.items():
            following[total + difference] += count
            following[total - difference] += count
        ways = following
    return sum(count for total, count in ways.items() if total >= seen) / sum(ways.values())


def judged(pairs, words, only, heard):
    """The two bars, each by itself, and the word for both."""
    more = 100 * sum(phonon - usual for phonon, usual in pairs)
    first = "held" if more <= MORE * words else "not to be said" if by_chance(pairs) > CHANCE else "missed"
    second = "missed" if any(heard.get(one) == "missing" for one in only) else "open" if any(one not in heard for one in only) else "held"
    both = "missed" if "missed" in (first, second) else "held" if first == second == "held" else "not to be said" if first != "held" else "open"
    return first, second, both


def report(phonon, usual, verified, heard=None):
    # Neither the prompts nor the answer key are loaded until both reads have finished.
    from lamp_list import cases
    plan = cases("core")
    for reads in (phonon, usual):
        if reads.keys() - {c["id"] for c in plan}:
            raise ValueError("Wrong prompt set")
    totals = defaultdict(Counter)
    only, pairs = [], []
    for c in plan:
        i, kind = c["id"], c["kind"]
        english = kind not in ("German", "Vietnamese")
        group = "English" if english else kind
        p, u = phonon.get(i), usual.get(i)
        if not p or not u or not p[0] or not u[0]:
            print(i, group, "?")
            continue
        target = words(c["text"])
        pe, pd = edits(target, p[0])
        ue, ud = edits(target, u[0])
        missing = pd - ud
        if english:
            pairs.append((pe, ue))
            if missing:
                only.append(i)
        print(i, group, f"errors={pe}/{ue} unique_deletions={len(missing)}",
              "first_ms=" + "/".join(f'{r[1]["first_ms"]:.1f}' for r in (p, u)),
              "largest_gap_ms=" + "/".join(f'{r[1]["largest_step_ms"]:.1f}' for r in (p, u)))
        for label in ([group, lamp_score.KINDS[kind]] if english else [group]):
            totals[label].update(pairs=1, words=len(target), phonon=pe, usual=ue)
    for group in ("English", "short", "long", "names/numbers", "German", "Vietnamese"):
        t = totals[group]
        if t["words"]:
            delta = 100 * (t["phonon"] - t["usual"]) / t["words"]
            rates = "/".join(f'{100 * t[k] / t["words"]:.3f}' for k in ("phonon", "usual"))
            print(group, f'pairs={t["pairs"]} words={t["words"]} errors={t["phonon"]}/{t["usual"]}',
                  f"errors_per_100={rates} excess_per_100={delta:+.3f}")
    t = totals["English"]
    result = "incomplete"
    print("English Phonon-only deletion IDs", ",".join(only) or "none observed")
    if verified and t["pairs"] >= ENOUGH:
        first, second, result = judged(pairs, t["words"], only, heard or {})
        print("wrong words:", first)
        print("a word left out with Phonon alone:", second, "(for an ear: " + ",".join(one for one in only if one not in (heard or {})) + ")" if second == "open" else "")
    print("English paired reader", result)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("phonon", "usual", "phonon-bus", "usual-bus", "model"):
        parser.add_argument("--" + arg, type=Path, required=True)
    parser.add_argument("--cli", default="whisper-cli")
    parser.add_argument("--verified-pair", action="store_true", help="Operator verified both providers for the full runs")
    parser.add_argument("--heard", action="extend", nargs="+", default=[], metavar="ID=said|missing", help="What an ear heard in a clip the reader had a word less in")
    args = parser.parse_args()
    heard = dict(one.split("=", 1) for one in args.heard)
    if len(heard) != len(args.heard):
        raise ValueError("Duplicate listener decision")
    if not set(heard.values()) <= {"said", "missing"}:
        raise ValueError("An ear says said or missing")
    label, left = load_run(args.phonon)
    other, right = load_run(args.usual)
    if label != other or args.phonon.samefile(args.usual) or args.phonon_bus.samefile(args.usual_bus):
        raise ValueError("Need distinct runs and records from one lamp and build")

    def keys(rows):
        return {(a["id"], a["at_us"]) for row in rows for a in row["events"]["act/progress"]}

    if keys(left) & keys(right):
        raise ValueError("Reused speech starts")
    p = read(left, args.phonon_bus, args.cli, args.model)
    u = read(right, args.usual_bus, args.cli, args.model)
    print("Order Phonon/usual. Provider confirmation", "yes" if args.verified_pair else "pending")
    report(p, u, args.verified_pair, heard)


if __name__ == "__main__":
    try:
        main()
    except (KeyError, ValueError, OSError, TypeError, IndexError, EOFError):
        raise SystemExit("No result. Check both core runs, bus recordings, local reader and listener decisions.") from None
