#!/usr/bin/env python3
"""count.py on a small record of its own, written as strace writes it: one message taken, one never taken, one its queue had no room for, one
late, one out of order, a question answered and one not."""

import contextlib
import importlib.util
import io
import json
import os
import subprocess
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("count", os.path.join(HERE, "count.py"))
count = importlib.util.module_from_spec(spec)
spec.loader.exec_module(count)


def words(topic, seq, more="", kind="event", expires=None):
    life = f',\\"expires_ms\\":{expires}' if expires else ""
    return (f'"{{\\"topic\\":\\"{topic}\\",\\"kind\\":\\"{kind}\\",\\"enc\\":\\"json\\",\\"source\\":\\"w\\",\\"boot\\":\\"b1\\",'
            f'\\"seq\\":{seq},\\"at_us\\":1{life}}}\\n{more}"...')


class Count(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.folder = self.temporary.name
        os.mkdir(os.path.join(self.folder, "trace"))
        self.threads = {}

    def tearDown(self):
        self.temporary.cleanup()

    def line(self, thread, at, text, took="0.000010"):
        self.threads.setdefault(thread, []).append(f"{at:.6f} {text} <{took}>\n")

    def program(self, thread, at, name):
        self.line(thread, at, f'execve("/bin/{name}", ["{name}"], 0x7ffd /* 9 vars */) = 0')

    def send(self, thread, at, to, given, error=""):
        """As the bus sends, to each reader on a connection of its own. Which is whose the kernel's words don't say, so `to` is for whoever
        reads this test."""
        self.line(thread, at, f"write(9, {given}, 300) = "
                  + (f"-1 {error} (Resource temporarily unavailable)" if error else "300"))

    def take(self, thread, at, given, descriptor=5):
        self.line(thread, at, f"recvmsg({descriptor}, {{msg_name=NULL, msg_namelen=0, msg_iov=[{{iov_base={given}, iov_len=60000}}], msg_iovlen=1, "
                  "msg_controllen=0, msg_flags=MSG_CMSG_CLOEXEC}, MSG_CMSG_CLOEXEC) = 300")

    def play(self, sockets, begins=100.0, last=200.0, named={}):
        self.threads[1] = [f"{last:.6f} +++ exited with 0 +++\n"]
        for _, name in sockets:
            _, its, _, _ = name.split(".")
            if int(its) in self.threads:
                self.threads[int(its)].insert(1, f'92.000000 bind(5, {{sa_family=AF_UNIX, sun_path="/proc/self/fd/4/{name[:-5]}.new"}}, 40) = 0 <0.00001>\n')
                self.threads[int(its)].insert(2, f'{named.get(int(its), 92.0001):.6f} linkat(4, "{name[:-5]}.new", 4, "{name[:-5]}.sock", 0) = 0 <0.00001>\n')
        for thread, lines in self.threads.items():
            with open(os.path.join(self.folder, "trace", f"t.{thread}"), "w") as out:
                out.writelines(lines)
        with open(os.path.join(self.folder, "sockets.tsv"), "w") as out:
            out.write("".join(f"{named.get(int(name.split('.')[1]), 90.02) - 0.02:.3f}\tthere\t{topic}\t{name}\n" for topic, name in sockets))
        with open(os.path.join(self.folder, "marks.jsonl"), "w") as out:
            out.write(json.dumps({"at": begins, "scene": 0, "began": begins}) + "\n")
        open(os.path.join(self.folder, "rec.jsonl"), "w").close()
        return count.Play(self.folder).count()

    def test_each_message_at_each_reader(self):
        self.program(10, 91, "pai-act")
        self.program(20, 91, "pai-body")
        self.program(30, 91, "pai-light")
        for seq, at in enumerate((110, 111, 112, 113), 1):
            self.send(10, at, "body.20.0.sock", words("act/request", seq))
            self.send(10, at + 0.0001, "light.30.0.sock", words("act/request", seq), "EAGAIN" if seq == 3 else "")
            self.take(20, at + (0.5 if seq == 4 else 0.001), words("act/request", seq))
            if seq not in (2, 3):
                self.take(30, at + 0.002, words("act/request", seq))
        row = self.play([("act/request", "body.20.0.sock"), ("act/request", "light.30.0.sock")])["act/request"]
        self.assertEqual(row["by"], {"quiet": [1, 4]})
        self.assertEqual(row["readers"]["pai-body as body"], {"all": 4, "right": 3, "late": 1})
        self.assertEqual(row["readers"]["pai-light as light"], {"all": 4, "right": 2, "sent, and never taken": 1, "lost: its queue was full": 1})

    def test_a_reader_the_writer_had_not_found_and_the_wrong_order(self):
        self.program(10, 91, "pai-schedule")
        self.program(20, 91, "pai-mind")
        for seq in (1, 2, 3):
            if seq != 1:
                self.send(10, 110 + seq, "mind.20.0.sock", words("schedule/due", seq))
        self.program(99, 91, "pai-bus")
        self.send(10, 111, "record.99.0.sock", words("schedule/due", 1))
        self.take(99, 111.001, words("schedule/due", 1))
        self.take(20, 113.1, words("schedule/due", 3))
        self.take(20, 113.11, words("schedule/due", 2))
        row = self.play([("schedule/due", "mind.20.0.sock"), ("schedule/due", "record.99.0.sock")])["schedule/due"]
        self.assertEqual(row["readers"], {"pai-mind as mind": {"all": 3, "right": 1, "late": 1, "not sent: the writer hadn't found it yet": 1}})
        self.assertTrue(any(fault.startswith("out of order") for fault in row["faults"]))

    def test_a_question_and_its_answer(self):
        self.program(10, 91, "pai-mind")
        self.program(20, 91, "pai-memory")
        for seq in (1, 2):
            self.send(10, 110 + seq, "service.sock", words("memory/recall/request", seq, expires=800))
            self.take(20, 110.001 + seq, words("memory/recall/request", seq, expires=800))
        self.take(10, 111.02, words("memory/recall/reply", 7, '{\\"to\\":{\\"source\\":\\"w\\",\\"boot\\":\\"b1\\",\\"seq\\":1},\\"ok\\":true,\\"body\\":{'))
        row = self.play([])["memory/recall"]
        self.assertEqual(row["by"], {"quiet": [1, 2]})
        self.assertEqual(row["readers"]["pai-mind"]["no answer"], 1)
        self.assertEqual(row["writers"], ["pai-memory"])

    def test_what_a_program_that_ends_leaves_is_no_loss(self):
        self.program(10, 91, "pai-world")
        self.program(20, 91, "pai-act")
        self.send(10, 110, "act.20.0.sock", words("world/state", 1, kind="latest"))
        self.send(10, 110.0001, "the file", words("world/state", 1, kind="latest"))
        self.threads[20].append("110.050000 +++ killed by SIGTERM +++\n")
        row = self.play([("world/state", "act.20.0.sock")])["world/state"]
        self.assertEqual(row["by"], {"no reader": [1, 1]})
        self.assertEqual(row["readers"]["pai-act as act"], {"ended before it could": 1})

    def test_a_reader_is_there_once_its_socket_has_its_name(self):
        self.program(10, 91, "pai-schedule")
        self.program(20, 91, "pai-act")
        self.program(30, 91, "pai-body")
        self.send(10, 110.49, "body.30.0.sock", words("schedule/due", 1))
        self.take(30, 110.491, words("schedule/due", 1))
        for thread, reader in ((20, "act"), (30, "body")):
            self.send(10, 111, f"{reader}.{thread}.0.sock", words("schedule/due", 2))
            self.take(thread, 111.001, words("schedule/due", 2))
        row = self.play([("schedule/due", "act.20.0.sock"), ("schedule/due", "body.30.0.sock")], named={20: 110.5})["schedule/due"]
        self.assertEqual(row["readers"], {"pai-act as act": {"all": 1, "right": 1}, "pai-body as body": {"all": 2, "right": 2}})

    def test_a_kept_value_nobody_sent_the_reader_is_not_right(self):
        self.program(10, 91, "pai-act")
        self.program(20, 91, "pai-mind")
        self.program(30, 91, "pai-body")
        for seq, at in enumerate((110, 111, 112), 1):
            self.send(10, at, "body.30.0.sock", words("tasks/progress", seq, kind="latest"))
            self.send(10, at + 0.0001, "the file", words("tasks/progress", seq, kind="latest"))
            self.take(30, at + 0.001, words("tasks/progress", seq, kind="latest"))
        row = self.play([("tasks/progress", "mind.20.0.sock"), ("tasks/progress", "body.30.0.sock")])["tasks/progress"]
        self.assertEqual(row["readers"]["pai-mind as mind"], {"all": 3, "not sent: the writer hadn't found it yet": 3})
        self.assertEqual(row["by"], {"quiet": [0, 3]})


class OnALamp(unittest.TestCase):
    """lamp.sh for a few seconds with a `pai-bus` of this test's, and what is made of it."""

    def said(self, pai_bus):
        with tempfile.TemporaryDirectory() as folder:
            program, found = os.path.join(folder, "pai-bus"), os.path.join(folder, "found.tsv")
            with open(program, "w") as out:
                out.write("#!/bin/bash\n" + pai_bus)
            os.chmod(program, 0o755)
            with open(found, "w") as out:
                subprocess.run(["bash", os.path.join(HERE, "lamp.sh"), str(int(time.time()) + 8), program], stdout=out, check=True, timeout=60)
            rows, printed = {}, io.StringIO()
            with contextlib.redirect_stdout(printed):
                count.lamp(found, rows)
            with open(found) as lines:
                return rows, printed.getvalue(), lines.read()

    def test_a_count_that_never_ran_is_no_clean_one(self):
        rows, printed, raw = self.said('echo "pai-bus: $2: refused" >&2; exit 1\n')
        self.assertEqual(rows, {})
        self.assertIn("and answered 0; nothing is known of its publishers' losses", printed)
        self.assertIn("world/state: pai-bus: world/state: refused", printed)
        self.assertNotIn("HZ", raw)

    def test_what_came_and_what_was_lost_and_no_ones_name(self):
        rows, printed, raw = self.said(
            'case $1 in\nhz) sleep 1; echo "$2 messages=50 seconds=1.00 rate_hz=50.00 gap_mean_ms=20.0 gap_max_ms=31.0 age_mean_ms=0.4 missed=1 '
            'expired=0";;\ntopics) echo "memory/people/p_12 subscribers=0 latest=yes";;\n'
            'drops) echo "memory/people/p_12 x.1.0 dropped=2"; echo "world/state act.1.0 dropped=0";;\nesac\n')
        right, all_ = rows["world/state"]["by"][count.LAMP]
        self.assertEqual(all_ - right, right / 50)
        self.assertIn("its publishers lost for their readers: memory/people/ x.1.0 2", printed)
        self.assertIn("memory/people/", rows)
        self.assertNotIn("p_12", raw)


if __name__ == "__main__":
    unittest.main()
