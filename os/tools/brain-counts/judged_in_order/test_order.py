"""python3 -B -I test_order.py"""
import importlib.util, os, unittest

spec = importlib.util.spec_from_file_location("order", os.path.join(os.path.dirname(os.path.abspath(__file__)), "order.py"))
O = importlib.util.module_from_spec(spec)
spec.loader.exec_module(O)


def line(name, at, state="speaking"):
    return [(at, "hearing/turn", {"line": name, "state": state}), (at + 1, "hearing/turn", {"line": name, "state": "ended", "words": True})]


def settled(name, at):
    return [(at, "call/verdict", {"line": name, "settled": True})]


class Order(unittest.TestCase):
    def test_what_counts(self):
        told = line("a", 0) + line("b", 2) + settled("b", 4) + [(4.5, "speaker/played", {"of": "x", "from": 0, "to": 480})] + settled("a", 6)
        told += line("c", 10) + settled("c", 12) + line("d", 13) + settled("d", 15)            # in order
        told += line("e", 20, "goes_on") + line("f", 22) + settled("f", 24) + settled("e", 26)  # another voice's: nobody waits for it
        told += line("g", 30) + line("h", 32) + settled("h", 34)                               # never
        found = O.judge(*O.read(told))
        self.assertEqual((found["lines"], found["of another voice"], found["never settled"]), (8, 1, 1))
        self.assertEqual([(name, took) for _, name, took in found["late"]], [("a", 2)])
        self.assertEqual(len(found["begins"]), 1)


unittest.main()
