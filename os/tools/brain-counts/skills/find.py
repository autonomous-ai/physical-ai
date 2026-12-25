"""The first skill moved over as a page, "look for things", run by an agent (Hermes) with a short tool list: does it cost a model call less
when the page is sent along with the person's words than when the agent opens it itself?

  opened   the agent gets the words and its skill index, and opens the page
  sent     the page comes with the words, in the form Hermes's own chats give a page asked for by /name

The body is pretended, as in five.py; the tools are Builder #2's twelve. RUNS (5) of three searches each: there on the right, not there,
and "on the left, I think". A fresh session each, one after the other, the two ways side by side. DRY, OUT."""
import concurrent.futures as cf, json, os, re, signal, statistics, sys, time

import five, hermes_side

SKILL = "look-for-things"
SEARCHES = [name for name in five.SCENES if name.startswith("find: ")]


class Opened(five.Alone):
    pass


class Sent(five.Alone):
    def line(self, words, note):
        self.give(self.hermes.by_name(SKILL, words))


WAYS = {"opened": Opened, "sent": Sent}


def measure(way, runs):
    hermes = hermes_side.Hermes(lambda kind, what: hermes.room.hands(kind, what), others=False, tools=("skills", "robot"), eager=True, server=five.HERE + "/twelve.py")
    hermes.room, rows = five.Room({}), []
    try:
        hermes.by_name(SKILL, "x")  # its page read once, before the clock starts
        hermes.events(hermes.run("Say hello in one word.", hermes.session("warm-up")))
        for n in range(runs):
            for name in SEARCHES:
                scene, before, began = five.SCENES[name], len(hermes.door.asks), time.monotonic()
                log = five.play(way, scene, hermes)
                asks, line = [a for a in hermes.door.asks[before:] if a["tools"]], next(x["at"] for x in log if x["kind"] == "line")
                first = lambda kind: next((x["at"] - line for x in log if x["kind"] == kind), None)
                rows.append(dict(way=way, search=name, run=n, right=bool(scene["right"](log)), end=time.monotonic() - began, calls=len(asks), looks=len(five.looks(log)), bytes=sum(a["bytes"] for a in asks),
                                 tokens=sum(a["in"] for a in asks) if asks and all("in" in a for a in asks) else None, word=first("said"), act=first("act"),
                                 opened=bool(five.what(log, "open")), broke=five.what(log, "broke"), log=log))
    finally:
        hermes.close()
    return rows


def report(rows):
    mid = lambda q: f"{statistics.median(q):.1f}" if q else "-"
    print("| Page | Search | Done right | Page opened by the agent | Model calls | Looks | Tokens in | First word, s | First look, s | End, s |\n|---|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for name in SEARCHES:
        for way in WAYS:
            q = [r for r in rows if r["way"] == way and r["search"] == name]
            told = [r["tokens"] for r in q if r["tokens"] is not None]
            tokens = f"{statistics.median(told):.0f}" if told else f"({statistics.median(r['bytes'] for r in q) / 1000:.0f} KB)"
            print(f"| {way} | {name} | {sum(r['right'] for r in q)}/{len(q)} | {sum(r['opened'] for r in q)}/{len(q)} | {statistics.median(r['calls'] for r in q):g} | {statistics.median(r['looks'] for r in q):g} | {tokens} | "
                  f"{mid([r['word'] for r in q if r['word'] is not None])} | {mid([r['act'] for r in q if r['act'] is not None])} | {mid([r['end'] for r in q])} |")
    print("\nThe first run of each, and every one that is not right:")
    for r in rows:
        if r["run"] == 0 or not r["right"]:
            print(f"- {r['way']}, {r['search']}, {'right' if r['right'] else 'NOT right'}: " + "; ".join(f"{x['at']:.1f} {x['kind']} {x['what'][:160]}" for x in r["log"] if x["kind"] not in ("line", "mark")))


def made_up(messages, tools):
    """DRY: opens the page unless it came along, then looks one place at a time and goes by what is seen."""
    since = messages[max(i for i, m in enumerate(messages) if m["role"] == "user") :]
    words = str(since[0]["content"])
    call = lambda tool, **args: {"content": None, "tool_calls": [{"index": 0, "id": f"c{len(messages)}", "type": "function", "function": {"name": tool, "arguments": json.dumps(args)}}]}
    thing = next((t for t in ("keys", "glasses", "red pen") if t in words[-120:]), None)  # the person's words come last; the page names things too
    if not thing:
        return {"content": "Hello."}
    if "# Look for things" not in json.dumps(since):
        return call("skill_view", name=SKILL)
    seen = [str(m["content"]) for m in since if m["role"] == "tool" and "you_see" in str(m["content"])]
    if seen and thing in seen[-1]:
        return {"content": "There, on the right, by the tissue box." if thing == "keys" else "There, on the left, by the plant."}
    places = ["left", "desk", "right"] if "on the left" in words else ["desk", "left", "right"]
    if len(seen) == len(places):
        return {"content": "I can't see them from here, I'm sorry."}
    return call("mcp__robot__look", where=places[len(seen)])


def main():
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))
    five.KIND.update(WAYS)
    five.HERMES = (*five.HERMES, *WAYS)
    if five.DRY:
        hermes_side.pretend = made_up
    began = time.monotonic()
    with cf.ThreadPoolExecutor(2) as pool:
        rows = [r for each in pool.map(lambda way: measure(way, int(os.environ.get("RUNS", "5"))), WAYS) for r in each]
    json.dump({"told_from": five.T["from"], "model": five.MODEL, "dry": five.DRY, "rows": rows}, open(os.environ.get("OUT", "find.json"), "w"), ensure_ascii=False)
    print(f"{len(rows)} searches in {time.monotonic() - began:.0f} s" + (" · DRY: a made-up model" if five.DRY else f" · {five.MODEL}") + f" · an act takes {five.ACT_S} s\n")
    report(rows)


if __name__ == "__main__":
    main()
