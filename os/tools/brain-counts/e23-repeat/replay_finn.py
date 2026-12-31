"""E23 on #13317: Finn's own skill questions of a stretch, asked again as they were sent. Run ON the lamp, as root; no word leaves it.

    sudo KEY=... URL=... python3 -I replay_finn.py --day 2026-12-31 --from 14:00 --to 14:55 [--repeat 10] [--arm exact|no-parts|both]
    sudo KEY=... URL=... python3 -I replay_finn.py --day 2026-12-31 --at 14:09:14 [--at ...] [--before 2] [--repeat 5] [--arm both]

With `--at` (the time of a journal line "the skill NAME fits this moment"; more than one may be given) it takes, for each, the question
whose answer came at that second or just before it, and the BEFORE questions asked before that one. FROM and TO, HH:MM or HH:MM:SS,
narrow either way.

It reads the day's record (`/var/lib/pai-memory/Record/day.*.jsonl`, gzip, `docs/memory.md` "The day's record"). It takes each
question whether a skill fits (an `asked` row of cause `skills`, round 1) written by the wall clock between FROM and TO, rebuilds its
messages as sent (each named part from its `part` row), and asks the model REPEAT times with `reasoning_effort: low`, as
`route::thinking_first` does. The model is the row's own (`facts.model`), or MODEL. KEY and URL are the lamp's relay key and the
`pai-thought` base: neither is printed.

Arms: `exact` as sent. `no-parts` is the same question, with every "Last run ..., PARTS." told as "Last run ...." and every
" Of its last run: ...." left out: whether its own run's parts are what bring a skill back.

It prints, for each question, only codes and counts: its time, the skill its first answer named (a name of the list it was offered,
`none` or `other`), whether its list told how a run's parts went (`parts`), and how often each name came back in each arm. No words of
the record, of the question or of an answer are printed or written."""
import argparse, collections, datetime, glob, gzip, json, os, re, sys, urllib.error, urllib.request, zlib

RECORD = "/var/lib/pai-memory/Record"
# The base's words for how a run's parts went (`thought/src/fits.rs` `opening`).
LAST_RUN = re.compile(r"(Last run [^,.\n]+), [^.\n]*\.")
OF_LAST = re.compile(r" Of its last run: [^.\n]*\.")
OFFERED = re.compile(r"(?m)^- ([a-z0-9][a-z0-9_-]*): ")


def rows(path):
    """Each whole row of a file; one still being written, or cut, ends where it does."""
    raw = open(path, "rb").read()
    text = zlib.decompressobj(16 + zlib.MAX_WBITS).decompress(raw)
    for line in text.split(b"\n"):
        try:
            yield json.loads(line)
        except ValueError:
            continue


def named(answer, names):
    """The skill an answer names, as `fits.rs` `named` reads it: its first word; `none`, or `other` for a name it wasn't offered."""
    word = re.match(r"[^A-Za-z0-9]*([A-Za-z0-9_-]*)", answer or "")[1]
    if word.lower() == "none":
        return "none"
    return word if word in names else "other"


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--day", required=True, help="the lamp's local day, YYYY-MM-DD")
    p.add_argument("--from", dest="since", help="HH:MM or HH:MM:SS, local")
    p.add_argument("--to", dest="until", help="HH:MM or HH:MM:SS, local")
    p.add_argument("--at", action="append", default=[], help="HH:MM:SS, local: a pick's journal time; may be given more than once")
    p.add_argument("--before", type=int, default=0, help="with --at: this many questions before each one taken")
    p.add_argument("--repeat", type=int, default=10)
    p.add_argument("--arm", choices=("exact", "no-parts", "both"), default="both")
    p.add_argument("--record", default=RECORD)
    args = p.parse_args()
    key, url = os.environ.get("KEY"), os.environ.get("URL")
    if not key or not url:
        sys.exit("KEY and URL must be set (the lamp's relay key and the pai-thought base); neither is printed")
    def at(hhmm):
        for form in ("%H:%M:%S", "%H:%M"):
            try:
                return int(datetime.datetime.strptime(f"{args.day} {hhmm}", f"%Y-%m-%d {form}").timestamp() * 1000)
            except ValueError:
                pass
        sys.exit(f"not a time, HH:MM or HH:MM:SS: {hhmm}")

    if not (args.at or (args.since and args.until)):
        sys.exit("give --at, or --from and --to")
    since = at(args.since) if args.since else 0
    until = at(args.until) + (999 if args.until.count(":") == 2 else 59_999) if args.until else 1 << 62

    parts, asks = {}, []
    for path in sorted(glob.glob(os.path.join(args.record, "day.*.jsonl"))):
        for row in rows(path):
            if row.get("what") == "part":
                parts[row.get("is")] = row.get("text")
            elif (row.get("what") == "asked" and row.get("facts", {}).get("cause") == "skills"
                  and row.get("facts", {}).get("round") == 1 and since <= row.get("at_ms", 0) <= until):
                asks.append(row)
    answers, answered_ms = {}, {}
    ids = {a["id"] for a in asks}
    for path in sorted(glob.glob(os.path.join(args.record, "day.*.jsonl"))):
        for row in rows(path):
            if row.get("what") == "answered" and row.get("id") in ids and row["id"] not in answered_ms:
                answered_ms[row["id"]] = row.get("at_ms", 0)
                answers[row["id"]] = (row.get("words") or {}).get("text")
    asks.sort(key=lambda row: row.get("at_ms", 0))
    if args.at:
        chosen = set()
        for when in args.at:
            # The journal's line comes as the answer is taken: the answer's own time is at that second or a little before.
            by = at(when) + 999
            came = [n for n, one in enumerate(asks) if answered_ms.get(one["id"], 1 << 62) <= by]
            if not came:
                print(f"{when}: no question answered by then", flush=True)
                continue
            last = max(came, key=lambda n: answered_ms[asks[n]["id"]])
            chosen.update(range(max(0, last - args.before), last + 1))
        asks = [asks[n] for n in sorted(chosen)]
    print(f"{len(asks)} questions whether a skill fits chosen", flush=True)

    failed = []

    def ask(messages, model):
        body = {"model": os.environ.get("MODEL", model), "stream": False, "reasoning_effort": "low", "messages": messages}
        request = urllib.request.Request(url.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + key, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=120) as response:
                return (json.load(response)["choices"][0]["message"].get("content") or "").strip()
        except (urllib.error.URLError, TimeoutError, ValueError, KeyError) as why:
            failed.append(type(why).__name__)
            print(f"call failed: {type(why).__name__}", flush=True)
            if len(failed) > 1:
                sys.exit("ended: two calls failed")
            return None

    arms = ("exact", "no-parts") if args.arm == "both" else (args.arm,)
    totals = {arm: collections.Counter() for arm in arms}
    for one in asks:
        if one.get("withheld"):
            print(f"{datetime.datetime.fromtimestamp(one['at_ms'] / 1000):%H:%M:%S} withheld ({one['withheld']}): not asked", flush=True)
            continue
        messages, whole = [], True
        for message in one["words"].get("messages", []):
            content = message.get("content")
            if isinstance(content, dict) and "part" in content:
                text = parts.get(content["part"])
                whole &= text is not None
                content = text or ""
            messages.append({"role": message.get("role"), "content": content})
        if not whole:
            print(f"{datetime.datetime.fromtimestamp(one['at_ms'] / 1000):%H:%M:%S} a part is missing: not asked", flush=True)
            continue
        system = messages[0]["content"] if messages else ""
        names = set(OFFERED.findall(system))
        told_parts = bool(LAST_RUN.search(system) or OF_LAST.search(system))
        first = named(answers.get(one["id"]), names) if one["id"] in answers else "unknown"
        line = [f"{datetime.datetime.fromtimestamp(one['at_ms'] / 1000):%H:%M:%S}", f"first={first}", f"parts={'yes' if told_parts else 'no'}",
                f"offered={len(names)}"]
        for arm in arms:
            sent = messages
            if arm == "no-parts":
                sent = [dict(messages[0], content=OF_LAST.sub("", LAST_RUN.sub(r"\1.", system))), *messages[1:]]
            came = collections.Counter()
            for _ in range(args.repeat):
                said = ask(sent, one.get("facts", {}).get("model", ""))
                if said is not None:
                    came[named(said, names)] += 1
            totals[arm].update(came)
            line.append(f"{arm}: " + ", ".join(f"{name} {n}" for name, n in came.most_common()))
        print(" | ".join(line), flush=True)
    for arm in arms:
        print(f"all, {arm}: " + ", ".join(f"{name} {n}" for name, n in totals[arm].most_common()))


if __name__ == "__main__":
    main()
