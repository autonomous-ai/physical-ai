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
    "-- Boot --",
]


def test():
    answers, asks = W.told(JOURNAL)
    assert [(one[1], one[2], one[3]) for one in answers] == [("a", 4022, 4022), ("b", 900, 1300), ("c", 20, 700)]
    during, last = W.waited_for(answers[0], asks)
    assert [round(one[0] - answers[0][0]) for one in during] == [900, 4020, 4021]
    assert (last[1], last[2], last[3], last[4], last[5]) == ("whether they want the rest", 900, 3900, 310, False), last
    assert W.waited_for(answers[1], asks) == ([], None)


test()
print("ok")
