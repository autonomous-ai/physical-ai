"""python3 -B doors_test.py: a made-up bus with one of each fault, by real folders and real sockets."""
import contextlib, io, os, socket, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import doors

ME, MINE = os.getuid(), os.stat(tempfile.gettempdir()).st_gid
# `other` runs in the folders' group, `far` in none of theirs.
RUNS = {"pai-server": {"user": "me", "groups": ["ours"], "through": False}, "pai-other": {"user": "other", "groups": ["ours"], "through": False},
        "pai-far": {"user": "far", "groups": ["theirs"], "through": False}, "pai-root": {"user": "far", "groups": ["theirs"], "through": True}}


class Doors(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory(dir="/tmp")
        self.root = self.folder.name
        os.chmod(self.root, 0o770)
        self.sockets = []

    def tearDown(self):
        for one in self.sockets:
            one.close()
        self.folder.cleanup()

    def service(self, name, mode=0o770, last=0o750, holds=True, back=True):
        at = os.path.join(self.root, name, "request/subs")
        os.makedirs(at)
        if back:
            os.makedirs(os.path.join(self.root, name, "reply/subs"))
        os.chmod(os.path.join(self.root, name.split("/")[0]), 0o770)
        for top, folders, _ in os.walk(os.path.join(self.root, name)):
            os.chmod(top, 0o770)
        os.chmod(at, last)
        before = os.getcwd()
        os.chdir(at)
        one = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        one.bind("service.sock")
        os.chmod("service.sock", 0o620)
        os.chdir(before)
        self.sockets.append(one) if holds else one.close()
        os.chmod(os.path.join(self.root, name), mode)

    def seen(self, *asked_by):
        gid = os.stat(self.root).st_gid
        ids = ({"me": ME, "other": ME + 1, "far": ME + 2}, {"ours": gid, "theirs": gid + 1}, {})
        names = ("a/open", "a/shut", "a/left", "a/none")
        told = {"services": {name: {"by": ["pai-server"], "asked_by": list(asked_by)} for name in names}, "runs": RUNS}
        return {name: (state, wrong) for name, _, state, wrong in doors.looked_at(told, self.root, ids)}

    def test_each_state_and_who_is_shut_out(self):
        self.service("a/open")
        self.service("a/shut", mode=0o700)
        self.service("a/left", holds=False)
        seen = self.seen("pai-other")
        self.assertEqual(seen["a/open"], ("there", []))
        self.assertEqual(seen["a/shut"], ("there", [("pai-other", "can't get to it", "a/shut"), ("pai-other", "can't be answered", "a/shut")]))
        self.assertEqual(seen["a/left"][0], "left behind")
        self.assertEqual(seen["a/none"], ("nobody there", []))

    def test_one_that_could_never_begin_shows_its_shut_folder(self):
        os.makedirs(os.path.join(self.root, "a/none"))
        os.chmod(os.path.join(self.root, "a"), 0o770)
        os.chmod(os.path.join(self.root, "a/none"), 0o700)
        state, wrong = self.seen("pai-other")["a/none"]
        self.assertEqual((state, wrong[0][2]), ("nobody there", "a/none"))

    def test_by_who_it_is(self):
        self.service("a/shut", mode=0o700)
        self.assertEqual(self.seen("pai-server")["a/shut"][1], [], "its own user gets in")
        self.assertEqual(self.seen("pai-root")["a/shut"][1], [], "root that kept its capabilities goes through")
        self.assertEqual(self.seen("pai-far")["a/shut"][1][0][2], "the bus itself")

    def test_a_last_folder_or_a_way_back_that_is_shut(self):
        self.service("a/shut", last=0o700)
        self.assertEqual(self.seen("pai-other")["a/shut"][1], [("pai-other", "can't get to it", "a/shut/request/subs")])
        self.service("a/open")
        os.chmod(os.path.join(self.root, "a/open/reply/subs"), 0o750)
        self.assertEqual(self.seen("pai-other")["a/open"][1], [("pai-other", "can't be answered", "a/open/reply/subs")])
        # Nobody has asked yet, and whoever does first may not make the way back.
        self.service("a/left", mode=0o750, back=False)
        self.assertEqual(self.seen("pai-other")["a/left"][1], [("pai-other", "can't be answered", "a/left")])

    def test_the_code_names_the_services_and_how_each_program_runs(self):
        told = doors.expected(os.path.join(HERE, "../../../.."))
        read = told["services"]["services/read"]
        self.assertEqual((read["by"], read["asked_by"]), (["pai-services"], ["pai-control"]))
        self.assertGreater(len(told["services"]), 40)
        self.assertEqual(told["runs"]["pai-services"], {"user": "root", "groups": ["pai"], "through": False})
        self.assertEqual(told["runs"]["pai-control"]["user"], "pai")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            doors.tell([("a/b", {"by": ["pai-x"], "asked_by": []}, "there", [("pai-y", "can't get to it", "a")])])
        self.assertIn("| `a/b` | pai-x | pai-y | can't get to it | a |", out.getvalue())


if __name__ == "__main__":
    unittest.main()
