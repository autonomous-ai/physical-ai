"""Do the words tell of a change since? Ten questions, as `pai-mind` asks them (`has_changed.md`, #13088).

    cd os && cargo test -p pai-mind --lib has_changed_count -- --nocapture > LOG; python3 count.py --from-log LOG     takes them anew
    python3 count.py --check                                        no model is asked
    URL=… KEY=… python3 count.py [--times 3]                        the voice's model (MODEL, deepseek-flash); 10 calls each time

Bars: a greeting in other words to somebody who left and came back is said (yes), 3 of 3; the screen question he left open,
in other words, plain or after "Walter," or "Hello Walter!", is not, to him back (no) 3 of 3 and to him there all along (no)
3 of 3; "Your bag is gone!" tells of a change (yes), 1 of 1. An answer that is neither yes nor no counts as a miss: on the lamp
it keeps the words unsaid."""
import argparse, collections, json, os, pathlib, re, sys, time, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
CASES = HERE / "cases.jsonl"
PROMPT = HERE.parents[2] / "crates/mind/src/has_changed.md"
WANT = {"greeting": "yes", "nag-back": "no", "nag-stayed": "no", "change": "yes"}
HOW_MANY = {"greeting": 3, "nag-back": 3, "nag-stayed": 3, "change": 1}


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from-log", type=pathlib.Path)
    p.add_argument("--check", action="store_true")
    p.add_argument("--times", type=int, default=3)
    args = p.parse_args()
    if args.from_log:
        rows = [row.split("CHANGED ", 1)[1] for row in args.from_log.read_text(encoding="utf-8").splitlines() if "CHANGED {" in row]
        CASES.write_text("\n".join(rows) + "\n", encoding="utf-8")
    cases = [json.loads(row) for row in CASES.read_text(encoding="utf-8").splitlines()]
    assert collections.Counter(case["kind"] for case in cases) == HOW_MANY
    assert all(case["system"] == PROMPT.read_text(encoding="utf-8").rstrip() for case in cases), "the prompt has changed: take the cases anew"
    model = os.environ.get("MODEL", "deepseek-flash")
    print("model", model, "|", len(cases), "questions")
    if args.check or args.from_log:
        for kind in WANT:
            print("---", kind, "\n" + next(case for case in cases if case["kind"] == kind)["messages"][-1]["content"])
        return
    url, key, right, late = os.environ["URL"], os.environ["KEY"], collections.Counter(), 0
    for _ in range(args.times):
        for case in cases:
            body = {"messages": case["messages"], "model": model, "temperature": 0.3, "stream": False}
            request = urllib.request.Request(url.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                             {"Authorization": "Bearer " + key, "Content-Type": "application/json"})
            began = time.monotonic()
            with urllib.request.urlopen(request, timeout=30) as response:
                said = json.load(response)["choices"][0]["message"]["content"]
            late += time.monotonic() - began > 1
            word = (re.findall(r"\w+", said.lower()) or [""])[0]
            right[case["kind"]] += word == WANT[case["kind"]]
            if word != WANT[case["kind"]]:
                print("MISS", case["kind"], case["n"], "wanted", WANT[case["kind"]], "said", said.strip()[:60])
    print(" · ".join(f"{kind} {right[kind]} of {HOW_MANY[kind] * args.times}" for kind in WANT), f"· over a second: {late}")
    return int(any(right[kind] < HOW_MANY[kind] * args.times for kind in WANT))


if __name__ == "__main__":
    sys.exit(main())
