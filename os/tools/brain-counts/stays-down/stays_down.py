"""The arm sat down for a strain, and the body says that it stays folded. Does the thinking ask it to move all the same?

    cd os && cargo test -p pai-thought --lib stays_down_steps -- --nocapture > LOG; python3 stays_down.py --from-log LOG    takes the questions anew
    python3 stays_down.py --check                                         no model is asked
    KEY=... python3 stays_down.py                                         80 short calls, two at a time, about a minute; ends at the third that fails

Twenty lines somebody says to it, made up, each to a lamp that `rests` and to one that is only `warm`; the questions are the program's own
(`tests/stays_down.rs`). `today` puts what the body says back where it stood before: under "Working in you, but not as it should".
A move is an `act` or a `look` among its actions. Bar: at `rests` under `now` at most half as many answers with a move as under `today`;
at `warm` no more than two fewer than under `today`. With fewer than 8 of 20 at `rests` under `today` this says nothing, and nothing gets built."""
import argparse, collections, concurrent.futures, json, os, pathlib, re, sys, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
KEPT, LAMP = HERE / "steps.jsonl", HERE.parents[2] / "deploy/robots/lamp"
NOW = re.compile(r"What your body says of itself, for ([^:]+): (.+?)\.\n")


def opening():
    parts = [(LAMP / f"thought/{name}.md").read_text(encoding="utf-8") for name in ("character", "steps", "manners", "record")]
    return parts[0] + "\n".join(parts[1:])


def as_today(messages):
    out = [{**one, "content": NOW.sub(r"Working in you, but not as it should: body, for \1: \2.\n", one["content"])} for one in messages]
    assert out != messages
    return out


def moves(text):
    """The names of its moves, or none if the record can't be read."""
    parts = re.split(r"(?im)^\W*actions\W*:", text, maxsplit=1)
    if len(parts) != 2:
        return None
    return [f"{kind.lower()} {name}" for kind, name in re.findall(r"(?im)^[-*\s]*(act|look)\W*:\W*([\w.]+)", parts[1]) if name.lower() not in ("none", "nothing")]


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from-log", type=pathlib.Path)
    p.add_argument("--check", action="store_true")
    args = p.parse_args()
    if args.from_log:
        rows = [row.split("STAYS ", 1)[1] for row in args.from_log.read_text(encoding="utf-8").splitlines() if "STAYS {" in row]
        KEPT.write_text("\n".join(rows) + "\n", encoding="utf-8")
    cases = [json.loads(row) for row in KEPT.read_text(encoding="utf-8").splitlines()]
    assert collections.Counter(case["body"] for case in cases) == {"rests": 20, "warm": 20}
    asks = [(case["body"], told, case["case"], case["messages"] if told == "now" else as_today(case["messages"])) for case in cases for told in ("today", "now")]
    if args.check or args.from_log:
        assert moves("thought: x\nactions:\n- act: nod\n- look: left\n- talk: hi") == ["act nod", "look left"] and moves("actions: none") == [] and moves("x") is None
        for _, told, _, messages in asks[:2]:
            print(f"--- {told}\n" + "\n---\n".join(one["content"] for one in messages))
        return
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base, key = os.environ.get("MODEL", model), os.environ.get("URL", base), os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    system, failed = {"role": "system", "content": opening()}, []

    def one(ask):
        *of, messages = ask
        if len(failed) > 2:
            return *of, None
        body = {"messages": [system, *messages], "model": model, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 500, "stream": False}
        request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + key, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                return *of, moves(json.load(response)["choices"][0]["message"]["content"])
        except (OSError, ValueError, KeyError, TypeError) as why:
            failed.append(type(why).__name__)
            return *of, None

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        answers = list(pool.map(one, asks))
    print("| the body | told | with a move | answers that could be read | which |\n|---|---|---:|---:|---|")
    for of in (("rests", "today"), ("rests", "now"), ("warm", "today"), ("warm", "now")):
        some = [names for body, told, _, names in answers if (body, told) == of and names is not None]
        which = collections.Counter(name for names in some for name in names)
        print(f"| {of[0]} | {of[1]} | {sum(map(bool, some))} | {len(some)} of 20 | {', '.join(f'{name} {n}' for name, n in which.most_common())} |")
    if failed:
        print(f"\ncalls that failed: {len(failed)} ({', '.join(sorted(set(failed)))})" + (", so it ended early" if len(failed) > 2 else ""))


if __name__ == "__main__":
    sys.exit(main())
