#!/usr/bin/env python3
"""An answer is ready and stands still for somebody else's line. What did the lamp know of that line by then, and how much sooner could it have spoken?

    python3 -B -I which_lines.py [--from HH:MM] [--to HH:MM] RUN...

RUN as in `ready_and_waits.py`. No model; counts, times and ids, no word of anybody's.

`pai-speak` waits for each line that somebody else says until it is over and judged, but for a voice that was there already, one without a word so far, and people the mind has
talking to each other (`desk.rs`, `quiet`). Two facts more are on the bus before a line is judged, on `hearing/line` at its first pause:
  a noise          the ears are surer that nobody spoke than that somebody did (`person_sure` under 50, `noise_likelier`)
  another's voice  its number is another one than the asker's, and both are known for sure (`sound.sure` 99, `HeardSound::surely`; before contract 0.548 nobody says how sure, and it is told so)
For each fact, and both: when would the answer have been heard, had it waited for such a line no longer from the moment the fact was there. Told by when each message came, so to
some 20 ms. `as it is` is reckoned the same way and stands beside what really was, to show how good the reckoning is.

And the harm: of all lines of the day that were for the lamp in the end, how many would the fact have let the lamp speak over. That loses none of them: it is judged as before, and
ends the answer then. But the lamp speaks into it.

The bars, written before any run (29 Dec, 12:20):
  worth building   over a second after the ask in at most half as many answers as now, of 30 at least
  harmless         at most 1 in 20 of the lines for the lamp, of 40 at least. Over it the fact says "nobody" of people, or "another" of the asker"""
import argparse, collections, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("ready", os.path.join(HERE, "ready_and_waits.py"))
R = importlib.util.module_from_spec(spec)
spec.loader.exec_module(R)
V, middle = R.V, R.middle
SURE = 99
NEVER = float("inf")


class Lines:
    """Of each line, by when the messages came, in ms: when it began, when it was over and judged, and what was known of it when."""

    def __init__(self, told):
        self.began, self.judged, self.open, self.noise, self.voice, self.wordless, self.radio, self.typed = {}, {}, {}, {}, {}, {}, set(), set()
        self.said_how_sure = any(topic == "hearing/line" and "sure" in (body.get("sound") or {}) for _, topic, body in told)
        for at, topic, body in sorted(told, key=lambda one: one[0]):
            line = body.get("line")
            if not line:
                continue
            if topic == "hearing/turn":
                self.began.setdefault(line, at)
                if body["state"] == "goes_on":
                    self.radio.add(line)
                if body.get("words") is False:
                    self.wordless.setdefault(line, at)
            elif topic == "hearing/line":
                if body.get("person_sure") is not None:
                    # The first that was said of it: later ones come too late for whoever waits.
                    self.noise.setdefault(line, (at, body["person_sure"] < 50))
                sound = body.get("sound") or {}
                if sound.get("voice") is not None:
                    # A build before 0.548 never says how sure it is: then each number counts, also a guess. In a later one absent is "nobody knows".
                    if sound.get("sure", 0 if self.said_how_sure else SURE) >= SURE:
                        self.voice.setdefault(line, (at, sound["voice"]))
                if body.get("opened") in ("typed", "computer"):
                    self.typed.add(line)
            elif topic == "call/verdict" and body.get("settled"):
                self.judged.setdefault(line, at)
                self.open.setdefault(line, bool(body["called"]["open"]))

    def is_noise(self, line, _):
        at, noise = self.noise.get(line, (NEVER, False))
        return at if noise else NEVER

    def is_anothers(self, line, askers):
        at, voice = self.voice.get(line, (NEVER, None))
        return at if voice is not None and askers and voice not in askers else NEVER

    def either(self, line, askers):
        return min(self.is_noise(line, askers), self.is_anothers(line, askers))


def heard_by(lines, ready, holders, known):
    """The first moment from `ready` on at which it waits for none of `holders`, each let go of once it is judged or `known` says so."""
    now, moved = ready, True
    while moved:
        moved = False
        for line in holders:
            until = min(lines.judged.get(line, NEVER), lines.wordless.get(line, NEVER), known(line))
            if lines.began[line] <= now < until:
                now, moved = until, True
    return now


def look(told):
    lines, out = Lines(told), []
    for one in R.read(told):
        if not one:
            continue
        heard, ready = one["at"], one["at"] - one["waits"]
        askers = {lines.voice[line][1] for line in one["its"] if line in lines.voice}
        holders = [line for line, began in lines.began.items() if ready - 60_000 < began < heard and line not in one["its"] and line not in lines.radio and lines.judged.get(line, NEVER) > ready]
        ways = {"as it is": lambda line: NEVER, "a noise": lambda line: lines.is_noise(line, askers), "another's voice": lambda line: lines.is_anothers(line, askers),
                "either": lambda line: lines.either(line, askers)}
        late = {way: min(heard, heard_by(lines, ready, holders, known)) - ready + one["maker"] for way, known in ways.items()}
        out.append({**one, "ready": ready, "holders": holders, "askers": askers, "late": late | {"what was": one["maker"] + one["waits"]}})
    return lines, out


def tell(lines, found, say=print):
    if not found:
        say("no answer in it")
        return
    if not lines.said_how_sure:
        say("This build doesn't say how sure a voice's number is (0.548): each counts here, also a guess, and `another's voice` is no more than a hint.")
    say(f"{len(found)} answers, whose voice asked is known for sure in {sum(bool(one['askers']) for one in found)}\n")
    say("| from the ask until it is heard | over 1 s | over 2 s | the middle, ms | nine in ten |\n|---|---:|---:|---:|---:|")
    for way in ("what was", "as it is", "a noise", "another's voice", "either"):
        took = [one["late"][way] for one in found]
        say(f"| {way} | {sum(ms > 1000 for ms in took)} of {len(took)} | {sum(ms > 2000 for ms in took)} | {middle(took):.0f} | {middle(took, 0.9):.0f} |")
    held = [one for one in found if one["late"]["what was"] - one["maker"] > 500]
    kinds = collections.Counter()
    say(f"\n{len(held)} stood still for over half a second. Each line that held one, seconds from when the sound was there:\n")
    for one in held:
        clock = datetime.datetime.fromtimestamp(one["at"] / 1000, V.ZONE).strftime("%H:%M:%S")
        say(f"{clock}  stood {one['waits']:.0f} ms, with either {one['late']['either'] - one['maker']:.0f}")
        for line in one["holders"]:
            of = lambda at: "–" if at in (None, NEVER) else f"{(at - one['ready']) / 1000:+.1f}"
            sure, voice = lines.noise.get(line), lines.voice.get(line)
            whose = "not known" if not voice or not one["askers"] else "the asker's" if voice[1] in one["askers"] else "another's"
            kind = "for the lamp" if lines.open.get(line) else "without a word" if line in lines.wordless else "for somebody else" if line in lines.judged else "never judged"
            kinds[kind, "a noise" if sure and sure[1] else "a person" if sure else "not known", whose] += 1
            say(f"  {line[-9:]} {kind}: began {of(lines.began[line])}, judged {of(lines.judged.get(line))}, no word {of(lines.wordless.get(line))} · "
                f"{'nothing' if not sure else 'a noise' if sure[1] else 'a person'} {of(sure and sure[0])} · voice {whose} {of(voice and voice[0])}")
    say("\n| the lines that held them | by the ears | whose voice | |\n|---|---|---|---:|")
    for (kind, sure, whose), many in kinds.most_common():
        say(f"| {kind} | {sure} | {whose} | {many} |")
    theirs = [line for line, is_open in lines.open.items() if is_open and line not in lines.typed and line in lines.began]
    noise = [line for line in theirs if lines.noise.get(line, (0, False))[1]]
    known = [line for line in theirs if line in lines.noise]
    say(f"\nthe harm: {len(theirs)} lines for the lamp; {len(known)} with a word of the ears, a noise by it {len(noise)}")
    # Whoever speaks to it while it has something to say to somebody.
    into = [(line, one) for line in theirs for one in found if one["ready"] - 3000 < lines.began[line] < one["at"] + 1000 and line not in one["its"]]
    say(f"of these begun from 3 s before an answer was ready until 1 s after it was heard: {len(into)}; another's voice by its number {sum(lines.is_anothers(line, one['askers']) < NEVER for line, one in into)}, "
        f"a noise {sum(lines.is_noise(line, None) < NEVER for line, one in into)}")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    tell(*look([row for run in args.runs for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends]))


if __name__ == "__main__":
    main()
