#!/usr/bin/env python3
"""An answer that is a gesture and no word, "Hey Lamp, just nod": does `pai-act` give it, or pass it over? From the bus's record; no model, nothing written. It prints clocks and our own codes, no word anybody said.

    python3 -B no_words.py FILE...      a recorded bus, plain, gzip or xz, in either form (`{"t","at","b"}` or `{"header","payload_b64"}`), with `act/request` and `act/turns`
    python3 -B no_words.py --test

A gesture marked in an answer goes out with the phrase it stands before (`when`). Has the answer no words there is none, and nothing says that it answers anybody (`asked_by`), so `pai-act` takes it for the lamp's own idea: busy with the look at whoever
called it lets it go, where it would have waited for the end of that look with the gesture of a sentence (Welcome, 8242334001 on #13331, and the recording of `door-nod`).
**Counted:** each act or light of the talk's (`from` talk, kind act) with neither, by its id once, and what became of it. Beside it those with a phrase, which wait. **Bar, set before any run: 9 of 10 given.** Under ten there is no verdict."""
import base64
import collections
import datetime
import gzip
import json
import lzma
import os
import sys
import tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
ASK, TURN = "act/request", "act/turns"
PACKED = {b"\x1f\x8b": gzip.open, b"\xfd7zXZ\0": lzma.open}


def opened(name):
    """By what is in it and not by its name. One packed in a way not known here is said, and is no empty record."""
    with open(name, "rb") as plain:
        head = plain.read(4096)
    how = next((how for mark, how in PACKED.items() if head.startswith(mark)), None)
    if not how and b"\0" in head:
        sys.exit("packed in a way this can't read. NOT COUNTED")
    return (how or open)(name, "rt", errors="replace")


def messages(names):
    for name in names:
        with opened(name) as lines:
            try:
                for text in lines:
                    if ASK not in text[:700] and TURN not in text[:700]:
                        continue
                    try:
                        one = json.loads(text)
                        if "payload_b64" in one:
                            yield one["header"]["at_unix_ms"], one["header"]["topic"], json.loads(base64.b64decode(one["payload_b64"]))
                        elif "b" in one:
                            yield one["at"], one["t"], one["b"]
                    except (ValueError, KeyError, TypeError):
                        continue
            except EOFError:        # one still being written
                pass


def read(rows):
    """[(when, with its phrase, what became of it)], each ask once."""
    asked, came, seen = {}, {}, 0
    for at, topic, body in rows:
        seen += topic == TURN
        if topic == ASK and body.get("from") == "talk" and (body.get("action") or {}).get("kind") == "act" and not body.get("asked_by"):
            asked.setdefault(body["id"], (at, bool(body.get("when"))))
        elif topic == TURN and body.get("id"):
            came.setdefault(body["id"], []).append(body.get("why") if body.get("turn") == "passed" else body.get("turn"))
    if not seen:
        sys.exit(f"this record has no {TURN}. NOT COUNTED")
    # One that waited is judged by its last word.
    return [(at, phrase, came[one][-1] if one in came else "nothing said") for one, (at, phrase) in sorted(asked.items(), key=lambda it: it[1][0])]


def show(found):
    of = {phrase: collections.Counter(how for _, with_it, how in found if with_it == phrase) for phrase in (False, True)}
    print("| a gesture in an answer | asked | given | what else |\n|---|---:|---:|---|")
    for phrase, name in ((False, "**no words, the gesture is the answer**"), (True, "beside its words")):
        n, given = sum(of[phrase].values()), of[phrase]["given"]
        print(f"| {name} | {n} | {given} | {', '.join(f'{how} {k}' for how, k in of[phrase].most_common() if how != 'given')} |")
    n, given = sum(of[False].values()), of[False]["given"]
    lost = [at for at, phrase, how in found if not phrase and how != "given"]
    if lost:
        print("\nnot given, at " + ", ".join(f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%d %b %H:%M:%S}" for at in lost))
    word = "too few, no verdict" if n < 10 else "held" if given * 10 >= n * 9 else "missed"
    print(f"\n**{given} of {n} given: {word}**")
    return n, given, word


def test():
    def ask(at, name, **more):
        return at, ASK, {"id": name, "from": "talk", "action": {"kind": "act", "what": "nod"}, **more}

    def turn(at, name, how, why=None):
        return at, TURN, {"id": name, "turn": how, **({"why": why} if why else {})}

    rows = [row for n in range(10) for row in (ask(n * 100, f"a{n}"), turn(n * 100, f"a{n}", *(("passed", "busy") if n < 2 else ("given",))))]
    more = [ask(5000, "p", when={"phrase": {}}), turn(5000, "p", "follows"), turn(5900, "p", "given"), ask(6000, "q", asked_by="line-1"), turn(6000, "q", "passed", "busy"), (6100, ASK, {"id": "t", "from": "thought", "action": {"kind": "act"}}),
            ask(6200, "a0")]
    assert show(read(rows + more)) == (10, 8, "missed") and show(read(rows[2:] + more[:3])) == (9, 8, "too few, no verdict")
    assert [how for _, phrase, how in read(rows + more) if phrase] == ["given"], "one that waited is judged by its last word"
    assert read([ask(1, "x"), turn(1, "y", "given")])[0][2] == "nothing said"
    try:
        read([ask(1, "x")])
        raise AssertionError("a record without the turns passed")
    except SystemExit:
        pass
    with tempfile.TemporaryDirectory() as folder:
        plain = "\n".join(json.dumps({"t": topic, "at": at, "b": body}) for at, topic, body in rows).encode()
        record = "\n".join(json.dumps({"header": {"topic": topic, "at_unix_ms": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}) for at, topic, body in rows).encode()
        for n, data in enumerate((plain, gzip.compress(plain), lzma.compress(record), record)):
            name = os.path.join(folder, str(n))
            with open(name, "wb") as out:
                out.write(data)
            assert read(messages([name])) == read(rows), n
        with open(name, "wb") as out:
            out.write(b"\x28\xb5\x2f\xfd\0\0")
        try:
            list(messages([name]))
            raise AssertionError("an unknown packing passed for an empty record")
        except SystemExit:
            pass
    print("\ntest: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        show(read(messages(sys.argv[1:])))
    else:
        sys.exit(__doc__)
