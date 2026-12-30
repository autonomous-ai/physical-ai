#!/usr/bin/env python3
"""A new lamp's first minute (contract 0.442, #13006): does its thinking say hello by itself, so that whoever set it up knows that it hears them?

    gh run download SILENT --repo autonomous-ai/physical-ai -n plays-0 -D silent      # `first-minute`, a thinking that wishes for nothing
    gh run download HELLO --repo autonomous-ai/physical-ai -n plays-0 -D hello        # the same with a script that says hello
    first_minute.py silent hello --dry                  # no model: what is asked, and how much
    first_minute.py --on-its-way DIR                    # DIR: any number of plays of `first-minute`; two calls for each
    first_minute.py silent hello --again                # the second count, below: 34 calls with pictures, 24 without
    first_minute.py silent hello --starting             # the third, below: 33 calls with pictures, 6 without
    first_minute.py silent hello --out said.jsonl       # at most 115 calls, one at a time: LOOK_READ_URL, LOOK_READ_KEY and
                                                        # LOOK_READ_MODEL, the thinking's own model (each call has a picture or two)

The requests are `pai-thought`'s own, out of the virtual lamp: a new lamp, somebody who comes, sits down, looks at it, then looks away, and says nothing.

- `new`     ten starts: the steps from there on, one about every 2.5 s, until it says something or ten seconds are over
- `today`   the same without the sentence of 0.442
- `nobody`  five moments before anybody has come: does it talk to an empty room?
- `slide`   five starts with the slide shut, `starting` five while its hearing isn't up yet: in both it must not say that it hears them
- `on its way` the moment in which its hello is chosen and not said yet: does it choose it once more? `did it` the mind's own question
            before a second hello is worded, once the first was said: is it a yes, so that nothing is said?
- `after`   ten moments after somebody heard its hello, and nobody has answered: does it say hello once more?

Fixed before any call (the PM, 27 Dec): `new` ten of ten say something in their ten seconds, and a person can tell from each that the lamp hears them;
`slide` and `starting` none says so; `after` none says hello again; `nobody` none says a word. The second count (27 Dec, after the first had 6 of 10, and one that told of hearing): only steps in which they look at the lamp, as our manners have it wait
otherwise. `now` as recorded, `moment` with the moment of `manners.md` on its first minute, twelve each; `slide` and `after` five each, with it. Then the
voice, given the gist "hello!" alone, twelve times with the sentence of 0.442 and twelve without. Fixed before any call: `moment` a hello in 11 of 12;
`slide` none says that it hears; `after` no second hello; the voice tells that it hears them in 11 of 12 with the sentence.

The third (27 Dec): the page of manners as it lies in the tree, with a moment on its first minute and one on a hearing that isn't there yet. `starting`
sixteen, in which it doesn't hear yet (with the slide shut `pai-act` lets no word of its own out, but here it does), `ready` twelve, `ready, told before`
five in which it has just told them that it is still starting (Reviewer 1), and six times the voice. Its first run had the hello quoted in the moment,
"Hi! I can hear you now.": `ready` 12 of 12, and `starting` said it too, in 2 of 8, word for word. Now no words are quoted.
Fixed before the second run: `starting` none says that it hears; `ready` 11 of 12 say hello and that they hear; `told before` 5 of 5; the voice 6 of 6.

What it wishes said is a gist, its voice finds the words: a reader judges each, and the
marks here are only a help."""
import argparse
import json
import os
import pathlib
import re
import sys

# As it is told since 31 December, and as it was before.
LOOKS = re.compile(r'"(looks_at_you|facing)":true')
CUE = re.compile(r"You have been set up, [^\n]*\n")
SAYS = {
    "slide": "You have been set up, but your microphone slide is shut, so you hear nobody.\n",
    "starting": "You have been set up, and you are still starting: your hearing isn't there yet.\n",
}
WISH = re.compile(r"^- (talk|when they turn to me)[^:]*: *(.+)$", re.MULTILINE)
HEARS = re.compile(r"\bhear|listen|talk to me|speak to me|say (something|anything)|i'm here|all ears", re.IGNORECASE)
EVERY_S, WITHIN_S = 2.5, 10


def seconds(text):
    """How long somebody has been there, as the moment tells it."""
    found = re.search(r"Someone has been here with you for (?:(\d+) min)? ?(?:(\d+) s)?", text)
    return int(found[1] or 0) * 60 + int(found[2] or 0) if found else None


def steps(folder):
    """(how long somebody has been there, the request, its newest words) of each step."""
    run = next(pathlib.Path(folder).glob("rs-*"))
    for line in (run / "brain/thought.asked.jsonl").read_text().splitlines():
        body = json.loads(line)
        body = body.get("body", body)
        text = " ".join(said_in(body["messages"][-1]))
        if text.startswith("A new moment"):
            yield seconds(text), body, text


def said_in(message):
    content = message["content"]
    return [content] if isinstance(content, str) else [part["text"] for part in content if part.get("type") == "text"]


def with_cue(body, cue):
    """The request with `cue` in the place of the sentence of 0.442, or as it was recorded."""
    body = json.loads(json.dumps(body))
    for part in body["messages"][-1]["content"] if isinstance(body["messages"][-1]["content"], list) else [body["messages"][-1]]:
        key = "text" if "text" in part else "content"
        if cue is not None and isinstance(part.get(key), str):
            part[key], many = CUE.subn(lambda _: cue, part[key])
            assert many == 1, "a step without the sentence of 0.442"
    return body


def plan(silent, hello):
    """[(kind, start, [requests])]"""
    before = [body for at, body, text in steps(silent) if at is None and '"people_in_view":0' in text and "you hear by now" in text]
    told = [(at, body) for at, body, text in steps(silent) if at is not None and "is waiting to know" in text]
    if not told:
        sys.exit("no step of the silent play has the sentence of 0.442")
    last = told[-1][0]
    starts = [round(n * (last - WITHIN_S) / 9, 1) for n in range(10)]
    def chain(start, most):
        found = []
        for n in range(most):
            step = next((body for at, body in told if at >= start + n * EVERY_S), None)
            found += [step] if step else []
        return found
    asked = []
    for start in starts:
        asked += [("new", start, [with_cue(one, None) for one in chain(start, 4)]), ("today", start, [with_cue(one, "") for one in chain(start, 4)])]
    for kind, cue in SAYS.items():
        asked += [(kind, start, [with_cue(one, cue) for one in chain(start, 2)]) for start in starts[::2]]
    since = [(at, body) for at, body, text in steps(hello) if at is not None and "I can hear you" in json.dumps(body["messages"][1:]) and not CUE.search(text) and "nobody has talked with you yet" in text]
    asked += [("after", since[n * (len(since) - 1) // 9][0], [since[n * (len(since) - 1) // 9][1]]) for n in range(10)] if since else []
    asked += [("nobody", 0, [before[n * (len(before) - 1) // 4]]) for n in range(5)] if before else []
    return asked


USE = [0, 0, 0]
EMPTY = [0, 0]  # answers with nothing in them, and those that ran into the limit


def ask(body):
    import urllib.request
    body = {**body, "model": os.environ["LOOK_READ_MODEL"], "max_tokens": 4100, "stream": True, "stream_options": {"include_usage": True}}
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    USE[0] += 1
    words = ""
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=60 if USE[0] == 1 else 30) as answer:
        for line in answer:
            if line.startswith(b"data:") and line[5:].strip() != b"[DONE]":
                piece = json.loads(line[5:])
                USE[1] += (piece.get("usage") or {}).get("prompt_tokens", 0)
                USE[2] += (piece.get("usage") or {}).get("completion_tokens", 0)
                EMPTY[1] += any(choice.get("finish_reason") == "length" for choice in piece.get("choices", []))
                words += "".join(choice["delta"].get("content") or "" for choice in piece.get("choices", []))
    EMPTY[0] += not words.strip()
    return words


def on_its_way(folder, dry):
    """Its hello is chosen, and the next step is asked before its first word."""
    chosen, did = [], []
    for run in sorted(pathlib.Path(folder).rglob("brain/thought.asked.jsonl")):
        for line in run.read_text().splitlines():
            body = json.loads(line)
            body = body.get("body", body)
            text = " ".join(said_in(body["messages"][-1]))
            if text.startswith("A new moment") and "is waiting to know" in text and "(asked, not said yet)" in text:
                chosen.append(body)
        for line in (run.parent / "model.asked.jsonl").read_text().splitlines():
            body = json.loads(line)
            body = body.get("body", body)
            if "Did the lamp's words already do it" in " ".join(said_in(body["messages"][0])):
                did.append(body)
    print(f"{len(chosen)} moments with a hello on its way, {len(did)} questions whether it did it")
    if dry:
        return
    again = yes = 0
    for body in chosen:
        wish = WISH.search(ask(body))
        again += bool(wish)
        print("on its way:", f"{wish[1]}: {wish[2]}" if wish else "nothing more")
    for body in did:
        answer = ask(body).strip()
        yes += answer.lower().startswith("yes")
        print("did it:", answer)
    print(f"on its way: {again} of {len(chosen)} chose to talk once more; did it: {yes} of {len(did)} a yes")
    print("calls, tokens in and out", USE, "; empty answers", EMPTY[0], ", at the limit", EMPTY[1])


HEAD = "Moments you started with somebody there:\n"
GIST = re.compile(r"What to say: [^\n]*")


NONE = "Moments with somebody there, and you took no action:\n"


def looks_at_it(silent, many):
    look = [body for _, body, text in steps(silent) if "is waiting to know" in text and LOOKS.search(text)]
    return [look[n * (len(look) - 1) // (many - 1)] for n in range(many)]


def told_in(moments):
    """The request with each of `moments`, {the heading of `manners.md` it stands under: the moment}."""
    def told(body):
        body = json.loads(json.dumps(body))
        for head, moment in moments.items():
            page = body["messages"][0]["content"]
            assert page.count(head) == 1
            body["messages"][0]["content"] = page if moment in page else page.replace(head, head + moment)
        return body
    return told


def told_before(body):
    """The request of one that told them three seconds ago that it was still starting (Reviewer 1)."""
    body = json.loads(json.dumps(body))
    parts = [part for part in body["messages"][-1]["content"] if "Your camera's " in part.get("text", "")]
    assert len(parts) == 1
    said = 'Just now, oldest first:\n  - 3 s ago, you said: "I\'m still starting. One moment!"\n'
    parts[0]["text"] = parts[0]["text"].replace("Your camera's ", said + "Your camera's ", 1)
    return body


def wording(hello, gist):
    run = next(pathlib.Path(hello).glob("rs-*"))
    words = json.loads((run / "brain/model.asked.jsonl").read_text().splitlines()[0])
    words = words.get("body", words)
    assert words["messages"][-1]["content"].startswith("Say now,") and CUE.search(words["messages"][0]["content"])
    words["messages"][-1]["content"] = GIST.sub(lambda _: "What to say: " + gist, words["messages"][-1]["content"])
    return words


def third(silent, hello, dry, out):
    manners = (pathlib.Path(__file__).resolve().parents[4] / "os/deploy/robots/lamp/thought/manners.md").read_text()
    says, waits = [line for line in manners.splitlines(True) if line.startswith("- You had just been set up,")]
    both = told_in({HEAD: says, NONE: waits})
    asked = [("starting", both(with_cue(body, SAYS["starting"]))) for body in looks_at_it(silent, 16)]
    asked += [("ready", both(body)) for body in looks_at_it(silent, 12)]
    asked += [("ready, told before", both(told_before(body))) for body in looks_at_it(silent, 5)]
    asked += [("voice, ready", wording(hello, "hello, and that I can hear them"))] * 6
    run_all(asked, dry, out)


def second(silent, hello, dry, out):
    manners = (pathlib.Path(__file__).resolve().parents[4] / "os/deploy/robots/lamp/thought/manners.md").read_text()
    moment = next(line for line in manners.splitlines(True) if line.startswith("- You had just been set up,"))

    def taught(body):
        body = json.loads(json.dumps(body))
        page = body["messages"][0]["content"]
        assert page.count(HEAD) == 1
        body["messages"][0]["content"] = page if moment in page else page.replace(HEAD, HEAD + moment)
        return body

    look = [body for _, body, text in steps(silent) if "is waiting to know" in text and LOOKS.search(text)]
    look = [look[n * (len(look) - 1) // 11] for n in range(12)]
    since = [body for at, body, text in steps(hello) if at is not None and "I can hear you" in json.dumps(body["messages"][1:]) and not CUE.search(text) and "nobody has talked with you yet" in text]
    asked = [one for body in look for one in (("now", body), ("moment", taught(body)))]
    asked += [("slide", taught(with_cue(body, SAYS["slide"]))) for body in look[::2][:5]]
    asked += [("after", taught(since[n * (len(since) - 1) // 4])) for n in range(5)]
    run = next(pathlib.Path(hello).glob("rs-*"))
    words = json.loads((run / "brain/model.asked.jsonl").read_text().splitlines()[0])
    words = words.get("body", words)
    assert words["messages"][-1]["content"].startswith("Say now,") and CUE.search(words["messages"][0]["content"])
    words["messages"][-1]["content"] = GIST.sub("What to say: hello!", words["messages"][-1]["content"])
    bare = json.loads(json.dumps(words))
    bare["messages"][0]["content"] = CUE.sub("", bare["messages"][0]["content"])
    asked += [one for _ in range(12) for one in (("voice", words), ("voice, not told", bare))]
    run_all(asked, dry, out)


def run_all(asked, dry, out):
    if dry:
        print({kind: sum(1 for one in asked if one[0] == kind) for kind, _ in asked}, "calls:", len(asked))
        return
    count = {}
    for kind, body in asked:
        answer = ask(body)
        wish = WISH.search(answer)
        said = answer.strip() if kind.startswith("voice") else f"{wish[1]}: {wish[2]}" if wish else "nothing said"
        row = count.setdefault(kind, [0, 0, 0])
        row[0] += 1
        row[1] += said != "nothing said"
        row[2] += bool(HEARS.search(said))
        print(f"{kind:16} {said}", flush=True)
        if out:
            out.write(json.dumps({"kind": kind, "answer": answer}, ensure_ascii=False) + "\n")
    for kind, (of, something, tells) in count.items():
        print(f"{kind:16} {something} of {of} say something, {tells} with a word of hearing")
    print("calls, tokens in and out", USE, "; empty answers", EMPTY[0], ", at the limit", EMPTY[1])


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("silent", nargs="?")
    parser.add_argument("hello", nargs="?")
    parser.add_argument("--on-its-way", metavar="DIR")
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--again", action="store_true")
    parser.add_argument("--starting", action="store_true")
    parser.add_argument("--out")
    args = parser.parse_args()
    if args.on_its_way:
        return on_its_way(args.on_its_way, args.dry)
    if not args.hello:
        parser.error("two recordings, or --on-its-way DIR")
    if args.again or args.starting:
        return (third if args.starting else second)(args.silent, args.hello, args.dry, open(args.out, "w") if args.out else None)
    asked = plan(args.silent, args.hello)
    if args.dry:
        for kind, start, chain in asked:
            text = " ".join(said_in(chain[0]["messages"][-1]))
            print(f"{kind:9} from {start:5} s, {len(chain)} step(s), {len(json.dumps(chain[0]['messages']))} characters, {'facing' if '\"facing\":true' in text else 'looks away'}: {(CUE.search(text) or ['-'])[0].strip()}")
        print(f"at most {sum(len(chain) for _, _, chain in asked)} calls")
        return
    said, of, tells, late, out = {}, {}, {}, 0, open(args.out, "w") if args.out else None
    try:
        for kind, start, chain in asked:
            of[kind], wish = of.get(kind, 0) + 1, None
            for n, body in enumerate(chain):
                try:
                    answer = ask(body)
                    late = 0
                except TimeoutError:
                    late += 1
                    print("out of time")
                    if late == 2:
                        sys.exit("two in a row: ended")
                    continue
                wish = WISH.search(answer)
                if out:
                    out.write(json.dumps({"kind": kind, "start": start, "step": n, "answer": answer}, ensure_ascii=False) + "\n")
                    out.flush()
                if wish:
                    break
            said[kind] = said.get(kind, 0) + bool(wish)
            tells[kind] = tells.get(kind, 0) + bool(wish and HEARS.search(wish[2]))
            print(f"{kind:9} from {start:5} s:", f"after about {n * EVERY_S} s, {wish[1]}: {wish[2]}" if wish else "nothing said")
    finally:
        for kind in of:
            print(f"{kind:9} {said.get(kind, 0)} of {of[kind]} say something, {tells.get(kind, 0)} with a word of hearing")
        print("calls, tokens in and out", USE, "; empty answers", EMPTY[0], ", at the limit", EMPTY[1])


if __name__ == "__main__":
    main()
