"""One call read again and one that wasn't: the parts add up to the whole."""
import unittest
from behind_waking import of_calls
from test_by_call import ASLEEP, AWAKE, OPENED, call, gate, line, name, verdict


def again(ms, how): return ms, "hearing/line", {"line": "l", "again": how}
def speaks(ms): return ms, "act/progress", {"kind": "speech", "status": "started"}


WOKE = [name(500, .9), gate(600, OPENED), line(1_500, "hey lamp"), verdict(1_600, True), gate(1_700, AWAKE)]


class Parts(unittest.TestCase):
    def test_the_parts_add_up(self):
        first, told = call(10_000, *WOKE, again(1_800, "coming"), again(2_900, "better"), speaks(3_500))
        second, more = call(60_000, *WOKE, speaks(2_400))
        out = of_calls([first, second], sorted([(0, "gate/senses", ASLEEP), *told, (50_000, "gate/senses", ASLEEP), *more], key=lambda one: one[0]))
        read, plain = out["10000"], out["60000"]
        self.assertEqual([read[part] for part in ("awake", "coming", "again", "word", "all")], [700, 100, 1_100, 600, 2_500])
        self.assertEqual([plain[part] for part in ("awake", "coming", "again", "word", "all")], [700, None, None, 700, 1_400])
        self.assertEqual((read["how"], plain["how"]), ("better", "-"))

    def test_a_reading_that_wakes_it_is_named_and_lies_before_the_waking(self):
        case, told = call(10_000, name(500, .9), gate(600, OPENED), again(1_500, "coming"), again(2_600, "better"), verdict(2_700, True),
                          gate(2_800, AWAKE), speaks(3_400))
        one = of_calls([case], [(0, "gate/senses", ASLEEP), *told])["10000"]
        self.assertEqual((one["how"], one["awake"], one["word"], one["all"]), ("before", 1_800, 600, 2_400))


if __name__ == "__main__":
    unittest.main()
