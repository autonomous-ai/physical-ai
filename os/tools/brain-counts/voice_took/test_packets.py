"""python3 -B -I test_packets.py: three requests that are late in three places, as tcpdump writes them."""
import importlib.util, os, unittest

spec = importlib.util.spec_from_file_location("packets", os.path.join(os.path.dirname(os.path.abspath(__file__)), "packets.py"))
P = importlib.util.module_from_spec(spec)
spec.loader.exec_module(P)
LAMP, FAR = "10.0.0.5", "192.0.2.7"


def out(at, seq, size, ack):
    return f"{at:.6f} IP {LAMP}.51000 > {FAR}.443: Flags [P.], seq {seq}:{seq + size}, ack {ack}, win 501, options [nop,nop,TS val {int(at * 1000)} ecr 1], length {size}"


def back(at, sent, seq, size, ack):
    what = f"Flags [P.], seq {seq}:{seq + size}, ack {ack}" if size else f"Flags [.], ack {ack}"
    return f"{at:.6f} IP {FAR}.443 > {LAMP}.51000: {what}, win 501, options [nop,nop,TS val {int(sent * 1000) + 77} ecr 1], length {size}"


class Packets(unittest.TestCase):
    def test_where_the_second_was(self):
        flow = [out(10, 1, 500, 1), back(10.01, 10.005, 1, 0, 501), back(10.15, 10.145, 1, 900, 501), back(10.2, 10.195, 901, 900, 501),
                out(20, 501, 500, 1801), back(20.01, 20.005, 1801, 0, 1001), back(21.15, 20.145, 1801, 900, 1001),      # sent in time, here a second later
                out(30, 1001, 500, 2701), back(30.01, 30.005, 2701, 0, 1501), back(31.15, 31.145, 2701, 900, 1501),    # sent a second later
                out(40, 1501, 500, 3601), out(40.9, 1501, 500, 3601), back(40.91, 40.905, 3601, 0, 2001), back(41.05, 41.045, 3601, 900, 2001)]
        told = "\n".join(P.told(P.packets(flow, LAMP)))
        self.assertIn("4 requests on 1 connections: the answer after 1150 ms in the middle, late 3", told)
        self.assertIn("held up on the way there 1, on the way back 1, sent late (or once more) by the server 1, can't say 0", told)
        self.assertIn("after 9.8 s of quiet", told)
        self.assertNotIn(FAR, told)


unittest.main()
