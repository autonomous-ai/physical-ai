import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import lasts

T0 = 1_800_000_000


def look(hour, units, again=None, free=900_000, disk=5_000_000, up=None):
    """One look `hour` hours in: `units` is {name: (rss_kb, threads, age_s)}."""
    at = T0 + int(hour * 3600)
    rows = [f"== {at} {up if up is not None else 1000 + int(hour * 3600)}"]
    rows += [f"  {i + 10} {rss} {n} {age} {name}.service" for i, (name, (rss, n, age)) in enumerate(units.items())]
    rows += [f"n Id={name}.service NRestarts={n}" for name, n in (again or {}).items()]
    rows += ["MemTotal:  4000000 kB", f"MemAvailable:  {free} kB", f"d /dev/root 9000000 1 {disk} 40% /"]
    return "\n".join(rows)


def rows(*looks):
    return {row["unit"]: row for row in lasts.table(lasts.read("\n".join(looks)))}


class Lasts(unittest.TestCase):
    def test_one_that_grows_is_seen_and_one_that_breathes_is_not(self):
        breath = [40_000, 44_000, 40_000, 44_000, 40_000, 44_000, 40_000]
        got = rows(*(look(h, {"pai-a": (20_480 + h * 1024, 5, 100 + h * 3600),
                              "pai-b": (breath[h], 5, 100 + h * 3600)}) for h in range(7)))
        self.assertAlmostEqual(got["pai-a.service"]["grows"], 1.0, places=2)
        self.assertAlmostEqual(got["pai-b.service"]["grows"], 0.0, places=1)

    def test_a_fall_and_an_install_are_two_things(self):
        ran = {"pai-a": (10_000, 5, 7200), "pai-b": (10_000, 5, 7200)}
        anew = {"pai-a": (9_000, 5, 60), "pai-b": (9_000, 5, 60)}
        got = rows(look(0, ran, {"pai-a": 0, "pai-b": 3}), look(1, anew, {"pai-a": 1, "pai-b": 0}))
        self.assertEqual((got["pai-a.service"]["began"], got["pai-a.service"]["fell"]), (1, 1))
        self.assertEqual((got["pai-b.service"]["began"], got["pai-b.service"]["fell"]), (1, 0))

    def test_what_it_takes_is_measured_in_one_run_alone(self):
        got = rows(look(0, {"pai-a": (90_000, 5, 9000)}), look(1, {"pai-a": (10_240, 5, 600)}),
                   look(2, {"pai-a": (10_240, 5, 4200)}))
        self.assertEqual(got["pai-a.service"]["grows"], 0.0)
        self.assertEqual(got["pai-a.service"]["looks"], 2)

    def test_two_processes_of_a_unit_are_one(self):
        text = f"== {T0} 5000\n 10 1024 2 100 pai-eyes.service\n 11 2048 3 90 pai-eyes.service\n"
        one = lasts.read(text)[0]["units"]["pai-eyes.service"]
        self.assertEqual((one["mb"], one["threads"], one["began"]), (3.0, 5, T0 - 100))

    def test_what_is_started_for_each_job_has_no_row(self):
        text = f"== {T0} 5000\n 10 1024 2 100 pai-act.service\n 11 2048 1 8 pai-act-run@6872-3709578-996.service\n"
        self.assertEqual(list(lasts.read(text)[0]["units"]), ["pai-act.service"])

    def test_a_fall_is_told_once_with_how_and_the_programs_own_words_are_not(self):
        fall = (f"f {T0 + 60}.123 lamp systemd[1]: pai-hear.service: Main process exited, code=killed, status=6/ABRT\n"
                f"f {T0 + 61}.5 lamp systemd[1]: pai-hear.service: Scheduled restart job, restart counter is at 1.\n"
                f"j {T0 + 59}.9 lamp pai-hear[12]: words of somebody\n")
        looks = [look(h, {"pai-hear": (1024, 1, 10)}) + "\n" + fall for h in (1, 2)]
        said = []
        lasts.show(lasts.read("\n".join(looks)), said.append)
        told = [line for line in said if "pai-hear:" in line]
        self.assertEqual(len(told), 2)
        self.assertIn("status=6/ABRT", told[0])
        self.assertIn("started again", told[1])
        self.assertNotIn("somebody", "\n".join(said))

    def test_the_look_finds_the_lines_before_a_fall(self):
        with tempfile.TemporaryDirectory() as bin_:
            fake = pathlib.Path(bin_, "journalctl")
            fake.write_text("""#!/bin/sh
case "$*" in
*_PID=1*) echo '1800000060.1 lamp systemd[1]: pai-hear.service: Main process exited, code=dumped, status=6/ABRT'
          echo '1800000050.1 lamp systemd[1]: pai-act-run@7-1.service: Main process exited, code=exited, status=1/FAILURE'
          echo '1800000040.1 lamp systemd[1]: Stopped pai-mind.service.';;
*"-u pai-hear.service"*) echo '1800000059.1 lamp pai-hear[12]: the last line'
          echo '1800000060.1 lamp systemd[1]: pai-hear.service: Main process exited, code=dumped, status=6/ABRT'
          echo '1800000062.1 lamp pai-hear[13]: begun again';;
esac
""")
            fake.chmod(0o755)
            env = {**os.environ, "PATH": f"{bin_}:{os.environ['PATH']}"}
            got = subprocess.run(["bash", "-c", lasts.LOOK], env=env, capture_output=True, text=True).stdout.splitlines()
        self.assertEqual([line[2:14] for line in got if line.startswith("f ")], ["1800000060.1"])
        self.assertEqual([line.rsplit(": ", 1)[-1] for line in got if line.startswith("j ")][:1], ["the last line"])
        self.assertFalse(any("begun again" in line for line in got))

    def test_the_words_say_when_the_room_is_gone_and_one_look_says_nothing(self):
        said = []
        a = look(0, {"pai-a": (1024, 1, 10)}, disk=4096_000)
        lasts.show(lasts.read(a), said.append)
        self.assertIn("Two looks", said[0])
        said.clear()
        lasts.show(lasts.read(a + "\n" + look(1, {"pai-a": (1024, 1, 3610)}, disk=3993_600)), said.append)
        self.assertIn("free on /: 3900 MB, -100.0 an hour, gone in 2 days", "\n".join(said))
        self.assertIn("began anew 0 times", said[0])

    def test_a_lamp_that_began_anew_is_told(self):
        said = []
        lasts.show(lasts.read(look(0, {"pai-a": (1, 1, 9)}) + "\n" + look(1, {"pai-a": (1, 1, 9)}, up=60)), said.append)
        self.assertIn("the lamp itself began anew 1 times", said[0])


if __name__ == "__main__":
    unittest.main()
