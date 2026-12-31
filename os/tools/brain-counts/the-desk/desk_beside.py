#!/usr/bin/env python3
"""Does `world/state` say of the desk what the eyes' own topics say? For `pai-seen`, which takes two facts from both for one build (#13331, 31 December). A record of the bus, no model, nothing decided.

    python3 -B -I desk_beside.py [--day YYYY-MM-DD --from HH:MM --to HH:MM] REC...
    python3 -B -I desk_beside.py --test

REC: `pai-bus record-all`, plain, .gz or .xz, one recording's files in their order.
- **The sitting:** since when they've sat there, by `room/activity` (`sitting_s`) and by `signals.desk.sitting_since_us`, looked at every 100 ms as `pai-seen` does and by its own rule: more than 2 s apart, and still so at the next step. Only while both speak.
  How often it begins to be so, in how many of the steps it is, and which of the two says that nobody sits.
  **And why** (added after 30 December had 34 of them, 0.4 s each): the eyes say whole seconds, once a second, and `pai-seen` counts them back from now and not from when they were said. So with their word late the old way moves on by itself, and the world stands still.
  If that's all, then in every such step the two are apart by no more than the eyes' word is old and one second for the whole seconds, and held against each other as that word comes, they are the same. A step apart by more is another fault, and is counted.
- **The standing up:** each `room/stood_up`, and whether `signals.stood_up` has it, by the eyes' own time, before 2 s are over, and how soon.

**Bars, set before any run:** no difference of the sitting, and every standing up told within 2 s: then the eyes' topics go out of `pai-seen`. One of either: it's looked at by its place in the record first, and the old way stays.
Fewer than five sittings begun or three standings up: no verdict of that one. Counts alone are printed: not how long anybody sat, nor when."""
import argparse, base64, datetime, gzip, json, lzma, pathlib, re, statistics, subprocess, sys, tempfile  # noqa: E401

ICT = datetime.timezone(datetime.timedelta(hours=7))
NAMED, WHEN = re.compile(r'"topic": ?"([^"\\]+)"'), re.compile(r'"at_unix_ms": ?(\d+)')
WORLD, ACTIVITY, STOOD = "world/state", "room/activity", "room/stood_up"
STEP_US, SAME_US, LASTS_US = 100_000, 2_000_000, 3_000_000


def said(paths, window):
    """(when it came, the topic, when it was said, by which start of its writer, its words) of the three topics, in order."""
    for path in paths:
        name = str(path)
        with (lzma.open if name.endswith(".xz") else gzip.open if name.endswith(".gz") else open)(path, "rt", errors="replace") as rows:
            for row in rows:
                topic, when = NAMED.search(row, 0, 800), WHEN.search(row, 0, 800)
                if not topic or topic[1] not in (WORLD, ACTIVITY, STOOD) or when and window and not window[0] <= int(when[1]) < window[1]:
                    continue
                one = json.loads(row)
                head = one.get("header")
                if not head or "payload_b64" not in one:        # a declaration, or a notice
                    continue
                yield one.get("recv_us", head["at_us"]), head["topic"], head["at_us"], head.get("boot"), json.loads(base64.b64decode(one["payload_b64"]))


def count(rows):
    out = {"steps": 0, "apart": 0, "begins": 0, "the world says nobody sits": 0, "room/activity says nobody sits": 0, "sittings": 0, "states": 0, "stood": 0, "told_ms": [], "never": 0, "cut": 0, "explained": 0, "words": 0, "words_apart": 0}
    desk = world = None          # (when it was read, what it says)
    step = apart = 0
    sat, waits, last, heard = False, [], 0, None

    def looks(until):
        nonlocal step, apart
        while step and step < until:
            fresh = desk and world and step - desk[0] <= LASTS_US and step - world[1] <= LASTS_US
            if fresh:
                out["steps"] += 1
                # As `Inputs::arrived_us` has it: so many seconds before this step, and now where nobody sits.
                topic_us, world_us = step - desk[1] * 1_000_000, step if world[2] is None else world[2]
                far = abs(topic_us - world_us) > SAME_US
                apart = apart + 1 if far else 0
                if apart >= 2:
                    out["apart"] += 1
                    out["explained"] += world[2] is not None and desk[2] and abs(topic_us - world_us) <= step - desk[0] + 1_000_000 + STEP_US
                if apart == 2:
                    out["begins"] += 1
                    if world[2] is None:
                        out["the world says nobody sits"] += 1
                    elif not desk[2]:
                        out["room/activity says nobody sits"] += 1
            step += STEP_US

    for recv_us, topic, at_us, _, words in rows:
        if recv_us < last - 1_000_000:
            sys.exit("No count: the record goes back in time. One recording at a time, please.")
        last = recv_us = max(last, recv_us)         # laid together by another clock some lie a few milliseconds back
        step = step or recv_us
        looks(recv_us)
        if topic == ACTIVITY:
            sits = words.get("sitting_s", 0) > 0 or words.get("state") != "away"
            out["sittings"] += sits and not sat
            sat, desk = sits, (recv_us, words.get("sitting_s", 0), sits)
        elif topic == STOOD:
            out["stood"] += 1
            waits.append(at_us)
        else:
            out["states"] += 1
            signals = words.get("signals") or {}
            since = (signals.get("desk") or {}).get("sitting_since_us")
            if desk and desk[2] and desk is not heard and recv_us - desk[0] <= SAME_US:       # the world's first word behind the eyes'
                heard = desk
                out["words"] += 1
                out["words_apart"] += since is None or abs(desk[0] - desk[1] * 1_000_000 - since) > SAME_US
            world = (recv_us, at_us, since)
            has = (signals.get("stood_up") or {}).get("at_us")
            for one in [one for one in waits if one == has]:
                if recv_us - one <= SAME_US:
                    out["told_ms"].append((recv_us - one) / 1000)
                    waits.remove(one)
        for one in [one for one in waits if recv_us - one > SAME_US]:
            out["never"] += 1
            waits.remove(one)
    out["cut"] = len(waits)
    return out


def show(out):
    print(f"{out['states']} states of the world, {out['steps']} steps in which both spoke\n")
    print("| | |\n|---|---:|")
    print(f"| sittings begun, by `room/activity` | {out['sittings']} |\n| **times the two began to differ in the sitting** | **{out['begins']}** |")
    print(f"| … steps they did | {out['apart']} |")
    print(f"| … of these by the eyes' word being late alone | {out['explained']} |")
    print(f"| the eyes' words while somebody sits | {out['words']} |\n| **… apart from the world as they come** | **{out['words_apart']}** |")
    for who in ("the world says nobody sits", "room/activity says nobody sits"):
        print(f"| … {who} | {out[who]} |")
    told = sorted(out["told_ms"])
    print(f"| `room/stood_up` | {out['stood']} |\n| … told by the world within 2 s | {len(told)} |\n| **… not told** | **{out['never']}** |\n| … the record ends before | {out['cut']} |")
    if told:
        print(f"| … ms, middle · longest | {statistics.median(told):.0f} · {told[-1]:.0f} |")
    sitting = "no verdict, too few" if out["sittings"] < 5 and not out["begins"] else "the same" if not out["begins"] and out["steps"] else "to be looked at"
    stood = "no verdict, too few" if len(told) < 3 and not out["never"] else "to be looked at" if out["never"] else "the same"
    print(f"\n**The sitting: {sitting}. The standing up: {stood}.**")


def made(late=False, silent=False, lost=False):
    """Six sittings of 20 s with 10 s in between, each ended by a standing up; `late`: the world says a sitting 5 s after it began; `silent`: it never tells of a standing up; `lost`: a word of the eyes in each sitting comes 0.9 s late, and began just before a whole second."""
    at = lambda now, topic, words: json.dumps({"recv_us": now, "header": {"topic": topic, "at_us": now, "at_unix_ms": 1_800_000_000_000 + now // 1000, "boot": "a"}, "payload_b64": base64.b64encode(json.dumps(words).encode()).decode()})
    yield json.dumps({"declaration": {"topic": WORLD}})
    stood = None
    for second in range(1, 181):
        now, into = second * 1_000_000, second % 30
        sits = into < 20
        slow = 900_000 if lost and into == 10 else 0
        if slow:
            yield at(now + 4_000, WORLD, {"signals": {"desk": {"state": "at_desk", "sitting_since_us": now - 10_900_000}}})
        yield at(now + slow, ACTIVITY, {"state": "at_desk" if sits else "away", "for_s": 0, "sitting_s": into if sits else 0, "baseline": True})
        if into == 20:
            stood = now + 1_000
            yield at(stood, STOOD, {"sitting_s": 20})
        signals = {"desk": {"state": "at_desk", **({"sitting_since_us": now - into * 1_000_000 - (900_000 if lost else 0)} if sits and not (late and into < 5) else {})}}
        if stood and now - stood < 5_000_000 and not silent:
            signals["stood_up"] = {"at_us": stood, "sitting_s": 20}
        yield at(now + slow + 4_000, WORLD, {"signals": signals})


def test():
    with tempfile.TemporaryDirectory() as folder:
        for name, how, want in (("same", {}, "The sitting: the same. The standing up: the same."), ("late", {"late": True}, "The sitting: to be looked at. The standing up: the same."), ("silent", {"silent": True}, "The sitting: the same. The standing up: to be looked at.")):
            path = pathlib.Path(folder) / f"{name}.jsonl.gz"
            with gzip.open(path, "wt") as to:
                to.write("\n".join(made(**how)) + "\n")
            told = subprocess.run([sys.executable, "-B", "-I", __file__, str(path)], capture_output=True, text=True)
            assert want in told.stdout, (name, told.stdout, told.stderr)
        out = count(said([pathlib.Path(folder) / "late.jsonl.gz"], None))
        assert (out["begins"], out["the world says nobody sits"], out["stood"], len(out["told_ms"]), out["never"]) == (6, 6, 6, 6, 0), out
        lost = pathlib.Path(folder) / "lost.jsonl"
        lost.write_text("\n".join(made(lost=True)) + "\n")
        out = count(said([lost], None))
        assert out["begins"] == 6 and out["explained"] == out["apart"] and out["words_apart"] == 0, out
        late = count(said([pathlib.Path(folder) / "late.jsonl.gz"], None))
        assert late["explained"] < late["apart"] and late["words_apart"], late
    print("test: ok")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("records", nargs="*", type=pathlib.Path)
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until")
    ask.add_argument("--test", action="store_true")
    args = ask.parse_args()
    if args.test:
        return test()
    if not args.records or bool(args.day) != bool(args.since and args.until):
        ask.error("a record, and --day with --from and --to or none of them")
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{args.day} {clock}").replace(tzinfo=ICT).timestamp() * 1000)
    show(count(said(args.records, args.day and (ms(args.since), ms(args.until)))))


if __name__ == "__main__":
    main()
