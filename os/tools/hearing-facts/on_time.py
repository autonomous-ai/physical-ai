"""Does what others know of a line's sound come before the line is told? Numbers only, no words, no ids of voices.
python3 -I on_time.py RUN... : a run's folder (bus.jsonl or bus.jsonl.gz, lines {"t","at","b"}), or a file of `pai-bus record-all`.
Of each final line of a person's (not its second reading): is there a number for its voice (`sound.voice`), and how sure the ears are
(`person_sure`). A voice under 1.5 s has none by its maker, nor has one over the lamp's own voice: these are counted apart, so that
"came too late, or nobody could tell" is what is left. With `voices/whose/done` in the run also how long its answers took."""
import base64, collections, gzip, json, os, sys
LEAST_MS = 1_500
def rows(name):
    if os.path.isdir(name): name = next((p for p in (os.path.join(name, "bus.jsonl"), os.path.join(name, "bus.jsonl.gz")) if os.path.exists(p)), name)
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as lines:
        for line in lines:
            if not any(t in line for t in ("hearing/line", "speaker/played", "/whose", "ears/somebody")): continue
            try: m = json.loads(line)
            except ValueError: continue
            if isinstance(m.get("b"), dict) and "t" in m: yield m["t"], m["b"]
            elif "payload_b64" in m and "header" in m:
                try: yield m["header"].get("topic"), json.loads(base64.b64decode(m["payload_b64"]))
                except ValueError: continue
def main(names):
    n, took, read = collections.Counter(), collections.defaultdict(list), 0
    for name in names:
        lines, own = {}, []
        for t, b in rows(name):
            if t == "speaker/played" and b.get("to", 0) > b.get("from", 0): own.append((b["start_us"], b["end_us"]))
            elif t == "hearing/line" and b.get("final") and b.get("again") in (None, "coming"): lines.setdefault(b["line"], b)
            elif t in ("voices/whose/done", "ears/somebody/done") and "elapsed_us" in b: took[t[:-5]].append(b["elapsed_us"] / 1000)
        read += bool(lines); own.sort()
        for b in lines.values():
            sound = b.get("sound") or {}; ms = sound.get("for_ms", 0); a, z = b.get("start_us", 0), b.get("start_us", 0) + ms * 1000
            kind = "under 1.5 s" if ms < LEAST_MS else "over the lamp's own voice" if any(s < z and e > a for s, e in own) else "could have one"
            n[kind] += 1; n[kind, "voice"] += "voice" in sound; n[kind, "sure"] += "person_sure" in b
    print(f"{read} of {len(names)} runs have lines")
    print("| lines | how many | with a number for the voice | with how sure the ears are |\n|---|---:|---:|---:|")
    for kind in ("could have one", "over the lamp's own voice", "under 1.5 s"): print(f"| {kind} | {n[kind]} | {n[kind, 'voice']} | {n[kind, 'sure']} |")
    for what, ms in took.items():
        ms.sort(); print(f"{what}: {len(ms)} answers, {ms[len(ms) // 2]:.0f} ms in the middle, {ms[len(ms) * 9 // 10]:.0f} in nine of ten, {ms[-1]:.0f} at most")
if __name__ == "__main__": main(sys.argv[1:])
