#!/usr/bin/env python3
"""Where a late answer of the voice's nearer server spent its second, by the packets' own headers. No content, no address is printed.

    tcpdump -i wlan0 -s 96 -w /run/late.pcap 'tcp port 443 and host NEARER'            on the lamp, while lists run
    tcpdump -tt -n -S -r late.pcap | python3 -B -I packets.py LAMPS_ADDRESS             anywhere

96 bytes hold the headers alone, and what is behind them is encrypted. For each request the lamp sends:
  got       after how long the server said that it had it: an acknowledgement, or the answer itself. Late: lost on the way there, and sent again
  answer    after how long the first of the answer was here
  on its way  how much longer the answer took to come than that acknowledgement, by the server's own clock, which stands in each packet (TS val).
              Near 0: the server sent it as late as it came. Near the whole second: it had been sent and was held up on its way
The server's sending *again* looks like its sending late: here it is told apart by nothing. But then nothing was held up at the radio."""
import collections, re, sys

LATE_S = 0.9
LINE = re.compile(r"^(\d+\.\d+) IP6? (\S+) > (\S+): Flags \[([^\]]*)\](?:.*?, seq (\d+)(?::(\d+))?)?(?:.*?, ack (\d+))?.*, length (\d+)")
CLOCK = re.compile(r"TS val (\d+)")


def packets(lines, lamp):
    """By connection: (when, from the lamp, its first byte, its last, what it acknowledges, the sender's clock, bytes)."""
    found = collections.defaultdict(list)
    for line in lines:
        one = LINE.match(line)
        if not one or "S" in one[4]:
            continue
        ours = one[2].rsplit(".", 1)[0] == lamp
        clock = CLOCK.search(line)
        first = int(one[5]) if one[5] else None
        found[one[2] if ours else one[3]].append((float(one[1]), ours, first, int(one[6]) if one[6] else first, int(one[7]) if one[7] else None,
                                                   int(clock[1]) if clock else None, int(one[8])))
    return found


def ticks_a_second(flow):
    """The server's clock against ours: a thousand a second at most servers."""
    theirs = [(at, clock) for at, ours, _, _, _, clock, _ in flow if not ours and clock is not None]
    if len(theirs) < 2 or theirs[-1][0] - theirs[0][0] < 1:
        return None
    return (theirs[-1][1] - theirs[0][1]) / (theirs[-1][0] - theirs[0][0]) or None


def asked(flow):
    """Each request of one connection, and what became of it."""
    out, now, ticks = [], None, ticks_a_second(flow)
    for at, ours, first, last, acks, clock, size in flow:
        if ours and size:
            if now is None or "answer" in now:
                now = {"at": at, "last": last, "again": 0, "quiet": at - flow_before(flow, at)}
                out.append(now)
            elif last <= now["last"]:
                now["again"] += 1
            else:
                now["last"] = last
        elif not ours and now is not None and "answer" not in now:
            if "got" not in now and acks is not None and acks >= now["last"]:
                now["got"], now["their_got"] = at - now["at"], clock
            if size:
                now["answer"] = at - now["at"]
                if ticks and clock is not None and now.get("their_got") is not None:
                    now["held"] = now["answer"] - now["got"] - (clock - now["their_got"]) / ticks
    return [one for one in out if "answer" in one]


def flow_before(flow, at):
    before = [one[0] for one in flow if one[0] < at]
    return before[-1] if before else at


def middle(values):
    values = sorted(values)
    return values[len(values) // 2] if values else None


def told(found):
    every = [one for flow in found.values() for one in asked(flow)]
    late = [one for one in every if one["answer"] >= LATE_S]
    show = lambda seconds: "?" if seconds is None else f"{seconds * 1000:.0f} ms"
    out = [f"{len(every)} requests on {len(found)} connections: the answer after {show(middle([one['answer'] for one in every]))} in the middle, late {len(late)}"]
    fine = [one for one in every if one not in late]
    out.append(f"  the others: got after {show(middle([one['got'] for one in fine if 'got' in one]))}, sent again by the lamp {sum(one['again'] > 0 for one in fine)}, "
               f"on its way {show(middle([one['held'] for one in fine if 'held' in one]))}")
    there = [one for one in late if one["again"] or one.get("got", 0) >= 0.2]
    way = [one for one in late if one not in there and one.get("held", 0) >= 0.5]
    server = [one for one in late if one not in there and one not in way and "held" in one]
    out.append(f"  of the late ones: held up on the way there {len(there)}, on the way back {len(way)}, sent late (or once more) by the server {len(server)}, "
               f"can't say {len(late) - len(there) - len(way) - len(server)}")
    for one in late:
        out.append(f"  late: got {show(one.get('got'))}, sent again {one['again']}, answer {show(one['answer'])}, on its way {show(one.get('held'))}, after {one['quiet']:.1f} s of quiet")
    return out


if __name__ == "__main__":
    print("\n".join(told(packets(sys.stdin, sys.argv[1]))))
