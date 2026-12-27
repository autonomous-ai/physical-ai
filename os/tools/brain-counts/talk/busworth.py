"""What each topic costs and what of it is new: for every topic of recorded runs how often it is said, how large, and how often its value changes.
usage (from the folder of the runs): python3 -B -I busworth.py RUN… --out FILE.json     then, anywhere: python3 -B -I busworth.py --with LIVE.json FILE.json
A run is a folder with bus.jsonl or bus.jsonl.gz, a line {"t": topic, "at": unix ms, "by": …, "b": body}. Names and numbers only come out, never a
word: a person's own topic is told as memory/people/<id>.

"New" is a value that differs from the one said before it by more than its times and counters (`TIMES`): a value said again is a heartbeat, and only
its times say so. LIVE.json is live-topics.py's: who is connected to each topic on the running lamp. A reader that looks at a kept value without
connecting is on no such list, so "nobody is connected" is asked of the code before it's called a ghost."""
import collections, gzip, json, os, re, sys

LINE = re.compile(r'^\{"t": ?"([^"]+)", ?"at": ?([\d.]+)(?:, ?"by": ?(?:"([^"]*)"|null))?, ?"b": ?')
TIMES = re.compile(r"(^|_)(us|ms|ns|at|seq|n|age|ago|since|now|took|clock|uptime)$|_ago_s$|_age_s$")


def bare(value):
    """`value` without its times and counters."""
    if isinstance(value, dict):
        return {k: bare(v) for k, v in value.items() if not TIMES.search(k)}
    return [bare(v) for v in value] if isinstance(value, list) else value


def lines(run):
    path = os.path.join(run, "bus.jsonl")
    return open(path, errors="replace") if os.path.exists(path) else gzip.open(path + ".gz", "rt", errors="replace")


def count(runs):
    """For each topic: messages, bytes, those that say something new, and by whom; and how many seconds the runs last together."""
    all_of, seconds = collections.defaultdict(lambda: {"said": 0, "bytes": 0, "new": 0, "by": collections.Counter()}), 0.0
    for run in runs:
        last, first_at, last_at = {}, None, None
        with lines(run) as rows:
            for row in rows:
                found = LINE.match(row)
                if not found:
                    continue
                topic, at, by = found[1], float(found[2]), re.sub(r"\.\d+.*$", "", found[3] or "?")
                first_at, last_at = at if first_at is None else min(first_at, at), at if last_at is None else max(last_at, at)
                body, name = row[found.end():], re.sub(r"^memory/people/.*", "memory/people/<id>", topic)
                one = all_of[name]
                one["said"] += 1
                one["bytes"] += len(body)
                one["by"][by] += 1
                before = last.get((topic, by))
                if before and before[0] == body:
                    continue
                try:
                    now = json.dumps(bare(json.loads(row)["b"]), sort_keys=True)
                except (ValueError, KeyError):
                    continue
                if not before or before[1] != now:
                    one["new"] += 1
                last[topic, by] = (body, now)
        seconds += (last_at - first_at) / 1000 if first_at is not None else 0
    return {"seconds": round(seconds, 1), "runs": len(runs), "topics": {t: {**v, "by": dict(v["by"])} for t, v in sorted(all_of.items())}}


def table(live, counted):
    """Every topic of either list, with what is sent for nothing: the values that aren't new, once for each connected reader, and all of a topic
    nobody is connected to."""
    rows = []
    for topic in sorted(set(live) | set(counted["topics"])):
        c, there = counted["topics"].get(topic), live.get(topic)
        subs = [s for s in (there or {}).get("sub", []) if s != "pai-bus" and not s.startswith("record")]
        said, new, size = (c["said"], c["new"], c["bytes"]) if c else (0, 0, 0)
        per_s = said / counted["seconds"] if counted["seconds"] else 0
        again = said - new
        sends = said if not subs else again * len(subs)
        rows.append({"topic": topic, "pub": (there or {}).get("pub", sorted((c or {}).get("by", []))), "sub": subs, "listed": there is not None, "recorded": c is not None,
                     "per_s": per_s, "new_per_min": 60 * new / counted["seconds"] if counted["seconds"] else 0, "again": again / said if said else None,
                     "for_nothing_per_s": sends / counted["seconds"] if counted["seconds"] else 0,
                     "bytes_for_nothing_per_s": (sends * size / said / counted["seconds"]) if said and counted["seconds"] else 0})
    return rows


def show(rows, seconds):
    talk = lambda names: ",".join(n.replace("pai-", "") for n in names) or "–"
    kinds = {"nobody connected, and it is said": [r for r in rows if not r["sub"] and r["listed"] and r["recorded"]],
             "nobody connected, never said on these lists": [r for r in rows if not r["sub"] and r["listed"] and not r["recorded"]],
             "never changes though somebody listens": [r for r in rows if r["sub"] and r["recorded"] and r["per_s"] * seconds >= 2 and r["new_per_min"] * seconds / 60 <= 1],
             "said often, new rarely (nine of ten are repeats)": [r for r in rows if r["sub"] and r["per_s"] >= 0.5 and (r["again"] or 0) >= 0.9 and r["new_per_min"] * seconds / 60 > 1]}
    print(f"{len(rows)} topics, {sum(r['recorded'] for r in rows)} said on the lists, {seconds:.0f} s of them")
    for kind, its in kinds.items():
        its.sort(key=lambda r: -r["for_nothing_per_s"])
        print(f"\n== {kind}: {len(its)}")
        for r in its[:40]:
            print(f"   {r['topic']:34} {r['per_s']:8.2f}/s  new {r['new_per_min']:7.2f}/min  for nothing {r['for_nothing_per_s']:8.2f} sends/s {r['bytes_for_nothing_per_s'] / 1024:8.1f} KiB/s  {talk(r['pub'])} -> {talk(r['sub'])}")
        if len(its) > 40:
            print("   and", ", ".join(r["topic"] for r in its[40:]))
    print("\n== the ten that cost the most for nothing")
    for r in sorted(rows, key=lambda r: -r["for_nothing_per_s"])[:10]:
        print(f"   {r['topic']:34} {r['for_nothing_per_s']:8.2f} sends/s {r['bytes_for_nothing_per_s'] / 1024:8.1f} KiB/s  {talk(r['pub'])} -> {talk(r['sub'])}")


def main(argv):
    if argv[:1] == ["--with"]:
        live, counted = (json.load(open(path)) for path in argv[1:3])
        return show(table(live, counted), counted["seconds"])
    out = argv.index("--out")
    found = count([a for n, a in enumerate(argv) if n not in (out, out + 1)])
    with open(argv[out + 1], "w") as file:
        json.dump(found, file, indent=0)
    print(f"{found['runs']} runs, {found['seconds']} s, {len(found['topics'])} topics -> {argv[out + 1]}")


if __name__ == "__main__":
    main(sys.argv[1:])
