"""python3 -B test_waited_for.py"""
import waited_for as W

REST = "pai-mind: an ask: whether they want the rest, told {size} bytes, functions 0, lines 0; 200 tokens, 0 known from before, {n} in the answer; headers at 90 ms, begun at {ms} ms"
LINE = "pai-mind: line {id}: whole; first words {first} ms, the end {end} ms after it came; 0 acts; model 1: asked at {asked} ms, begun at {begun} ms, done at {end} ms"
JOURNAL = [
    f"100.900 lamp pai[1]: {REST.format(size=800, n=9, ms=700)}",
    f"104.020 lamp pai[1]: {REST.format(size=900, n=310, ms=3900)}",
    "104.021 lamp pai[1]: pai-mind: an ask was given up at 3901 ms, without a word yet: whether they want the rest, told 950 bytes, functions 0, lines 0",
    f"104.500 lamp pai[1]: {LINE.format(id='a', first=4100, end=4500, asked=4022, begun=4022)}",
    # Another waits with nothing told, and a third isn't late.
    f"111.500 lamp pai[1]: {LINE.format(id='b', first=1400, end=1500, asked=900, begun=1300)}",
    f"121.000 lamp pai[1]: {LINE.format(id='c', first=800, end=1000, asked=20, begun=700)}",
    # Its waits are told. The last of them is the talk's own time and none.
    f"131.500 lamp pai[1]: {LINE.format(id='d', first=1400, end=1500, asked=900, begun=900)}",
    "131.501 lamp pai[1]: pai-mind: waits for d: the talk begun 0 ms, the same request 3 ms, their answer 0 ms, the rest 20 ms, not to be heard 877 ms",
    # That question ends as the talk begins: it isn't what was waited for.
    f"140.890 lamp pai[1]: {REST.replace('the rest', 'not to be heard').format(size=700, n=40, ms=800)}",
    f"141.500 lamp pai[1]: {LINE.format(id='e', first=1400, end=1500, asked=880, begun=880)}",
    # The rest of a story, said as it was written: no model is asked in it. One that said nothing is no answer.
    "153.900 lamp pai[1]: pai-mind: line f: whole; first words 3300 ms, the end 3900 ms after it came; 0 acts",
    "153.901 lamp pai[1]: pai-mind: waits for f: the talk begun 0 ms, the rest 3250 ms",
    "160.000 lamp pai[1]: pai-mind: line g: superseded; first words none, the end 300 ms after it came; 0 acts",
    "-- Boot --",
]


def test():
    answers, asks, waits = W.told(JOURNAL)
    assert [(one[1], one[2], one[3]) for one in answers] == [("a", 4022, 4022), ("b", 900, 1300), ("c", 20, 700), ("d", 900, 900), ("e", 880, 880), ("f", None, None)]
    assert waits == {"d": {"the talk begun": 0, "the same request": 3, "their answer": 0, "the rest": 20, "not to be heard": 877}, "f": {"the talk begun": 0, "the rest": 3250}}
    during, last = W.waited_for(answers[4], asks)
    assert (len(during), last) == (1, None)
    during, last = W.waited_for(answers[0], asks)
    assert [round(one[0] - answers[0][0]) for one in during] == [900, 4020, 4021]
    assert (last[1], last[2], last[3], last[4], last[5]) == ("whether they want the rest", 900, 3900, 310, False), last
    assert W.waited_for(answers[1], asks) == ([], None)


def test_shown():
    import contextlib, io
    some = ["10.000 x: pai-mind: line k-line-6: superseded by \"what they said\"", "10.500 x: pai-mind: an ask: the talk, told 9 bytes", "11.000 x: pai-mind: line k-line-6: gone", "11.100 x: pai-mind: line k-line-61: no", "20 x: pai-mind: an ask: late"]
    with contextlib.redirect_stdout(io.StringIO()) as out:
        W.shown(some, "-line-6")
        W.shown(some, "-line-7")
    told = out.getvalue()
    assert "what they said" not in told and "line-61" not in told and "late" not in told, told
    assert told.count(" ms  ") == 3 and "-line-7: nothing" in told, told


def test_table():
    import contextlib, io, sys, tempfile
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as file, contextlib.redirect_stdout(io.StringIO()) as out:
        file.write("\n".join(JOURNAL))
        file.flush()
        sys.argv = ["waited_for.py", "--journal", file.name]
        W.main()
    assert "2 answers whose waits the journal says, 1 of them" in out.getvalue() and "| the rest | 1 | 50.0 | 3250 |" in out.getvalue(), out.getvalue()


test()
test_shown()
test_table()
print("ok")
