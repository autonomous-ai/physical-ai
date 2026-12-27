#!/usr/bin/env python3
"""The no-orphans check's own tests, on a small made-up tree of crates.

    python3 -B -I os/tools/no-orphans/orphans-test.py
"""

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import orphans  # noqa: E402

MSGS = """
pub struct Mood;
impl Mood {
    pub const TYPE: &str = "pai_msgs/Mood";
    pub const TOPIC: &str = "mood/state";
}
pub struct Speech;
impl Speech {
    pub const TOPICS: [&str; 2] = ["voice/heard", "voice/said"];
}
pub struct Photo;
impl Photo {
    pub const NAME: &'static str = "eyes/photo";
}
"""

# The voice: publishes mood/state through a table and a loop, voice/heard by
# a constant's index, a private one nobody reads, and one only in a test.
VOICE = """
use pai_msgs::{Mood as Feeling, Speech};
const OUT: [&str; 2] = [Feeling::TOPIC, "line/one"];
fn run(bus: &Bus) {
    for topic in OUT {
        bus.publisher_declared(topic, &d, "voice");
    }
    bus.publisher(Speech::TOPICS[0], "voice");
    bus.publisher(
        "voice/lonely",
        "voice",
    );
    let photo = Client::new(&bus, Photo::NAME, "pai_msgs/Photo", "voice");
    // bus.subscribe("voice/in_a_comment", "x");
    let s = "bus.subscribe(\\"voice/in_a_string\\")";
}
#[cfg(test)]
mod tests {
    fn t(bus: &Bus) { bus.publisher("voice/only_in_tests", "t"); }
}
"""

# The body: reads mood/state through a helper's parameter, voice/heard by a
# closure, line/one by a format!, and a topic nobody publishes; and keeps a
# list of topics it never reads: named, not read.
BODY = """
use pai_msgs::Mood;
pub const NEVER_READ: [&str; 1] = ["voice/said"];
fn on(bus: &Bus, topic: &str) {
    bus.subscribe_typed(topic, "body", "t");
}
fn start(bus: &Bus) {
    on(bus, Mood::TOPIC);
    let read = |topic| bus.latest(topic);
    read(pai_msgs::Speech::TOPICS[0]);
    let gap = "line";
    bus.subscribe(&format!("line/{gap}"), "body");
    bus.subscribe("body/never_sent", "body");
}
"""

# The eyes: serve eyes/photo; the sim, a development crate, reads the lonely
# topic, which must not count.
EYES = """
fn serve(bus: &Bus) {
    let server = Server::bind(&bus, "eyes/photo", "pai_msgs/Photo", "eyes", WRITERS);
    let unused = Server::bind(&bus, "eyes/nobody", "pai_msgs/Nobody", "eyes", WRITERS);
}
"""
SIM = """
fn main() { bus.subscribe("voice/lonely", "sim"); }
"""
SKILLS = """
fn run(bus: &Bus) { bus.publisher("voice/said", "skills"); }
"""


def tree(root: Path) -> None:
    for name, package, source, main in [
        ("msgs", "pai-msgs", MSGS, False),
        ("voice", "pai-voice", VOICE, True),
        ("body", "pai-body", BODY, True),
        ("eyes", "pai-eyes", EYES, True),
        ("sim", "pai-sim", SIM, True),
        ("skills", "pai-skills", SKILLS, True),
    ]:
        crate = root / "crates" / name
        (crate / "src").mkdir(parents=True)
        (crate / "Cargo.toml").write_text(f'[package]\nname = "{package}"\n')
        (crate / "src" / ("main.rs" if main else "lib.rs")).write_text(source)
    (root / "crates" / "voice" / "src" / "tests.rs").write_text('fn t() { bus.subscribe("voice/lonely", "t"); }\n')
    (root / "deploy").mkdir()
    (root / "deploy" / "package-binaries.json").write_text(json.dumps(
        {"core": ["pai-voice", "pai-body", "pai-eyes", "pai-skills"], "development": ["pai-sim"]}))


class Check(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()
        cls.root = Path(cls.dir.name)
        tree(cls.root)
        cls.out = cls.root / "out.json"
        cls.none = ["--awaited", "", "--sdk-read", "", "--by-hand", ""]
        orphans.main(["--root", str(cls.root), "--json", str(cls.out), "--markdown", str(cls.root / "out.md")] + cls.none)
        cls.report = json.loads(cls.out.read_text())
        cls.found = {(f["name"], f["orphan"]) for f in cls.report["orphans"]}

    @classmethod
    def tearDownClass(cls):
        cls.dir.cleanup()

    def uses(self, name, kind):
        return set(self.report["names"].get(name, {}).get(kind, {}))

    def test_a_table_and_a_loop_publish_through_an_alias(self):
        self.assertEqual(self.uses("mood/state", "publish"), {"pai-voice"})
        self.assertEqual(self.uses("line/one", "publish"), {"pai-voice"})

    def test_a_helper_parameter_and_a_closure_read(self):
        self.assertEqual(self.uses("mood/state", "read"), {"pai-body"})
        self.assertEqual(self.uses("voice/heard", "read"), {"pai-body"})

    def test_a_format_gap_matches_its_name(self):
        self.assertIn("line/*", self.report["names"])
        self.assertNotIn(("line/one", "unread"), self.found)

    def test_an_unread_topic_is_an_orphan(self):
        self.assertIn(("voice/lonely", "unread"), self.found)

    def test_a_development_crate_does_not_read_for_the_lamp(self):
        self.assertEqual(self.uses("voice/lonely", "read"), {"pai-sim"})
        self.assertIn(("voice/lonely", "unread"), self.found)

    def test_a_read_nobody_publishes_is_an_orphan(self):
        self.assertIn(("body/never_sent", "unpublished"), self.found)

    def test_services_served_and_called(self):
        self.assertEqual(self.uses("eyes/photo", "serve"), {"pai-eyes"})
        self.assertEqual(self.uses("eyes/photo", "call"), {"pai-voice"})
        self.assertNotIn(("eyes/photo", "uncalled"), self.found)
        self.assertIn(("eyes/nobody", "uncalled"), self.found)

    def test_a_name_in_a_list_is_named_not_read(self):
        self.assertIn(("voice/said", "named-only"), self.found)

    def test_tests_comments_and_strings_are_not_calls(self):
        for name in ("voice/only_in_tests", "voice/in_a_comment", "voice/in_a_string"):
            self.assertNotIn(name, self.report["names"])

    def test_check_passes_on_its_own_base_and_fails_on_a_new_orphan(self):
        self.assertEqual(orphans.main(["--root", str(self.root), "--check", str(self.out)] + self.none), 0)
        self.assertEqual(orphans.main(["--root", str(self.root), "--check", str(self.without("voice/lonely"))] + self.none), 1)

    def without(self, name):
        """A base whose run had every orphan of this one but `name`'s."""
        base = self.root / f"base-{name.replace('/', '-')}.json"
        report = dict(self.report)
        report["orphans"] = [f for f in self.report["orphans"] if f["name"] != name]
        base.write_text(json.dumps(report))
        return base

    def awaited(self, text):
        path = self.root / "awaited.tsv"
        path.write_text("# a comment\n" + text)
        return ["--awaited", str(path), "--sdk-read", "", "--by-hand", ""]

    def test_an_awaited_end_lets_its_new_orphan_pass(self):
        base = str(self.without("voice/lonely"))
        promised = self.awaited("voice/lonely\treader\tthe reader's piece\n")
        self.assertEqual(orphans.main(["--root", str(self.root), "--check", base] + promised), 0)
        # The wrong end promised does not excuse it.
        wrong = self.awaited("voice/lonely\tpublisher\tthe reader's piece\n")
        self.assertEqual(orphans.main(["--root", str(self.root), "--check", base] + wrong), 1)

    def test_a_row_whose_end_has_come_fails_until_it_is_taken_out(self):
        base = str(self.out)
        # eyes/photo has its caller: the row is stale.
        stale = self.awaited("eyes/photo\tcaller\tthe voice\n")
        self.assertEqual(orphans.main(["--root", str(self.root), "--check", base] + stale), 1)
        # A name with no end yet stays, as both its rows.
        fresh = self.awaited("mind/hear\tserver\tthe mind\nmind/hear\tcaller\tthe voice\n")
        self.assertEqual(orphans.main(["--root", str(self.root), "--check", base] + fresh), 0)
        # A development crate's read is no lamp program's: still awaited.
        own = self.awaited("voice/lonely\treader\tthe reader's piece\n")
        self.assertEqual(orphans.main(["--root", str(self.root), "--check", base] + own), 0)

    def test_a_bad_row_is_refused(self):
        for text in ("x/y\tlistener\tp\n", "x/y\treader\n", "x/y\treader\tp\nx/y\treader\tq\n"):
            with self.assertRaises(ValueError):
                orphans.main(["--root", str(self.root)] + self.awaited(text))

    def apps(self, text, offered=("voice/lonely", "voice/said", "mood/state", "body/never_sent")):
        """An sdk-read.tsv, and the kit's two catalogs beside the os folder offering `offered`."""
        os_dir = self.root / "with-sdk" / "os"
        if not os_dir.exists():
            os_dir.parent.mkdir()
            os_dir.symlink_to(self.root, target_is_directory=True)
        for catalog in orphans.SDK_CATALOGS:
            path = os_dir.parent / catalog
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps({"services": {}, "topics": {name: {} for name in offered}}))
        path = self.root / "sdk-read.tsv"
        path.write_text("# a comment\n" + text)
        return str(os_dir), ["--awaited", "", "--by-hand", "", "--sdk-read", str(path)]

    def test_a_topic_the_sdks_apps_read_is_no_orphan(self):
        root, read = self.apps("voice/lonely\tpai.api.voice_lonely\nvoice/said\tpai.api.voice_said\n")
        out = self.root / "sdk.json"
        self.assertEqual(orphans.main(["--root", root, "--json", str(out), "--check", str(self.out)] + read), 0)
        found = {(f["name"], f["orphan"]) for f in json.loads(out.read_text())["orphans"]}
        self.assertNotIn(("voice/lonely", "unread"), found)
        self.assertNotIn(("voice/said", "named-only"), found)
        # A new orphan the apps read passes: the base never had it.
        self.assertEqual(orphans.main(["--root", root, "--check", str(self.without("voice/lonely"))] + read), 0)

    def test_an_sdk_row_no_orphan_needs_fails_until_it_is_taken_out(self):
        # mood/state has a program reading it; body/never_sent has no publisher.
        for name in ("mood/state", "body/never_sent"):
            root, read = self.apps(f"{name}\tpai.api\n")
            self.assertEqual(orphans.main(["--root", root, "--check", str(self.out)] + read), 1, name)

    def test_an_sdk_row_the_kit_does_not_offer_or_a_bad_row_is_refused(self):
        root, read = self.apps("voice/lonely\tpai.api\n", offered=("voice/said",))
        with self.assertRaises(ValueError):
            orphans.main(["--root", root] + read)
        for text in ("voice/lonely\n", "voice/lonely\ta\tb\n", "voice/lonely\ta\nvoice/lonely\tb\n", "Not a name\ta\n"):
            root, read = self.apps(text)
            with self.assertRaises(ValueError):
                orphans.main(["--root", root] + read)
        # Rows with no catalog beside the os folder are refused too.
        with self.assertRaises(ValueError):
            orphans.main(["--root", str(self.root), "--awaited", "", "--by-hand", "",
                          "--sdk-read", str(self.root / "sdk-read.tsv")])

    def test_the_lists_own_rows_are_offered_by_the_kit(self):
        here = Path(__file__).resolve().parent
        rows = orphans.read_apart(here / "sdk-read.tsv", "the kit's entries for it")
        orphans.sdk_offered(here.parents[1], rows, "sdk-read.tsv")


class TwoRoots(unittest.TestCase):
    """CI reads the base with the change's script (`--root base/os`). Each
    tree's own sdk-read.tsv is read, against its own catalogs."""

    @staticmethod
    def tree(top: Path, topics: list[str], offered: list[str], rows: list[str]) -> Path:
        root = top / "os"
        crate = root / "crates" / "voice"
        (crate / "src").mkdir(parents=True)
        (crate / "Cargo.toml").write_text('[package]\nname = "pai-voice"\n')
        (crate / "src" / "main.rs").write_text(
            "fn run(bus: &Bus) {\n" + "".join(f'    bus.publisher("{t}", "voice");\n' for t in topics) + "}\n")
        for catalog in orphans.SDK_CATALOGS:
            path = top / catalog
            path.parent.mkdir(parents=True)
            path.write_text(json.dumps({"services": {}, "topics": {name: {} for name in offered}}))
        listing = root / "tools" / "no-orphans" / "sdk-read.tsv"
        listing.parent.mkdir(parents=True)
        listing.write_text("# NAME<TAB>the kit's entries\n" + "".join(f"{name}\tpai.api\n" for name in rows))
        return root

    def test_a_base_is_read_with_its_own_sdk_list_and_a_new_kit_topic_passes(self):
        with tempfile.TemporaryDirectory() as name:
            top = Path(name)
            # The base: one kit topic listed; the new one is in neither catalog and has no row.
            base = self.tree(top / "base", ["voice/old_kit"], ["voice/old_kit"], ["voice/old_kit"])
            # The change: the new topic, its two catalog entries and its row together.
            head = self.tree(top / "head", ["voice/old_kit", "voice/new_kit"],
                             ["voice/old_kit", "voice/new_kit"], ["voice/old_kit", "voice/new_kit"])
            out = top / "base.json"
            self.assertEqual(orphans.main(["--root", str(base), "--json", str(out), "--awaited", ""]), 0)
            self.assertEqual(json.loads(out.read_text())["orphans"], [])
            self.assertEqual(orphans.main(["--root", str(head), "--check", str(out), "--awaited", ""]), 0)
            # The change's list against the base's catalogs is what used to fail.
            with self.assertRaises(ValueError):
                orphans.main(["--root", str(base), "--awaited", "",
                              "--sdk-read", str(top / "head" / "os" / "tools" / "no-orphans" / "sdk-read.tsv")])
            # Without its row the new topic is a new orphan.
            (head / "tools" / "no-orphans" / "sdk-read.tsv").write_text("voice/old_kit\tpai.api\n")
            self.assertEqual(orphans.main(["--root", str(head), "--check", str(out), "--awaited", ""]), 1)
            # A tree with no list reads none.
            (base / "tools" / "no-orphans" / "sdk-read.tsv").unlink()
            orphans.main(["--root", str(base), "--json", str(out), "--awaited", ""])
            self.assertEqual([f["name"] for f in json.loads(out.read_text())["orphans"]], ["voice/old_kit"])


class Pieces(unittest.TestCase):
    def test_brackets_skip_strings_chars_and_comments(self):
        text = 'fn a<\'x>(v: &\'x str) { let c = \'{\'; let s = "}{"; let r = r#"(}"#; // }\n f(g(1), [2]) }'
        self.assertEqual(orphans.matching(text, text.index("{")), len(text) - 1)
        args = orphans.top_level_args(text, text.index("f(") + 1)
        self.assertEqual([a for a, _ in args], ["g(1)", "[2]"])

    def test_a_function_that_gives_an_array_has_a_body(self):
        text = "fn words(bus: &Bus) -> [Option<Subscriber>; 3] { read(bus) }\ntrait T { fn none(&self) -> [u8; 3]; }"
        self.assertEqual(orphans.enclosing_fn(text, text.index("read"))[0], "words")
        self.assertEqual([f[0] for f in orphans.functions(text)], ["words"])

    def test_imports_follow_groups_and_aliases(self):
        found = orphans.imports("use pai_body::unplug::{Phase, STATE_TOPIC};\nuse pai_msgs::{A as B};\nuse crate::x::Y;")
        self.assertEqual(found["Phase"], ("pai-body", "Phase"))
        self.assertEqual(found["STATE_TOPIC"], ("pai-body", "STATE_TOPIC"))
        self.assertEqual(found["B"], ("pai-msgs", "A"))
        self.assertEqual(found["Y"], ("", "Y"))



# The choice (#11808): a helper `Ear::new` reads its `topic` parameter, and
# elsewhere in the crate `Client::new` calls a service by a constant. The
# client's constant is no argument of Ear's `new`.
POLICY = """
const MOMENT_SERVICE: &str = "mind/moment";
struct Ear { subscriber: Subscriber }
impl Ear {
    fn new(bus: &Bus, topic: &'static str, type_name: &str) -> io::Result<Self> {
        Ok(Self { subscriber: bus.subscribe_typed(topic, NAME, type_name)? })
    }
}
fn ears(bus: &Bus) {
    let heard = Ear::new(bus, "policy/in", "t");
}
fn mind_client(bus: &Bus) -> io::Result<Client> {
    Client::new(bus, MOMENT_SERVICE, MOMENT_TYPE, SOURCE)
}
mod listen {
    pub fn newest(bus: &Bus, topic: &str) {
        bus.latest(topic);
    }
}
fn look(bus: &Bus) {
    listen::newest(bus, "policy/also");
}
"""
MIND = """
fn serve(bus: &Bus) {
    let server = Server::bind(&bus, "mind/moment", "pai_msgs/MindMoment", "mind", WRITERS);
    bus.publisher("policy/in", "mind");
    bus.publisher("policy/also", "mind");
}
"""


class Callers(unittest.TestCase):
    def test_a_client_by_a_constant_calls_its_service_and_is_no_helpers_argument(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            for crate, package, source in [("policy", "pai-policy", POLICY), ("mind", "pai-mind", MIND)]:
                (root / "crates" / crate / "src").mkdir(parents=True)
                (root / "crates" / crate / "Cargo.toml").write_text(f'[package]\nname = "{package}"\n')
                (root / "crates" / crate / "src" / "main.rs").write_text(source)
            (root / "deploy").mkdir()
            (root / "deploy" / "package-binaries.json").write_text(
                json.dumps({"core": ["pai-policy", "pai-mind"], "development": []}))
            out = root / "out.json"
            orphans.main(["--root", str(root), "--json", str(out), "--awaited", "", "--sdk-read", "", "--by-hand", ""])
            report = json.loads(out.read_text())
            moment = report["names"]["mind/moment"]
            self.assertEqual(set(moment.get("call", {})), {"pai-policy"})
            self.assertNotIn("read", moment, "Client::new's name is no topic Ear reads")
            self.assertEqual(set(report["names"]["policy/in"].get("read", {})), {"pai-policy"})
            # A free function called through its module still reads (Builder 4's HOLD).
            self.assertEqual(set(report["names"]["policy/also"].get("read", {})), {"pai-policy"})
            self.assertEqual(report["orphans"], [])

    def test_a_call_is_told_by_the_type_it_goes_through(self):
        text = "impl Ear {\n fn new(x: u8) {}\n}\nfn f() { Ear::new(1); Client::new(2); Self::new(3); new(4); }\n"
        self.assertEqual(orphans.impl_type(text, text.index("fn new") + 5), "Ear")
        self.assertIsNone(orphans.impl_type(text, text.index("fn f")))
        self.assertEqual(orphans.qualifier(text, text.index("new(1)")), "Ear")
        self.assertEqual(orphans.qualifier(text, text.index("new(2)")), "Client")
        self.assertEqual(orphans.qualifier(text, text.index("new(3)")), "Self")
        self.assertIsNone(orphans.qualifier(text, text.index("new(4)")))


# A name heard is an event, the room's state is kept; the voice looks both
# up, one by its type and one by a declared pair, and the ears subscribe.
KEPT_MSGS = """
pub struct NameHeard;
impl NameHeard {
    pub const TOPIC: &str = "name/heard";
    pub const NEAR_TOPIC: &str = "name/near";
    pub fn declaration() -> Declaration { Declaration::new("t", 1, Kind::Event) }
}
pub struct Room;
impl Room {
    pub const TOPIC: &str = "room/state";
    pub fn declaration() -> Declaration { Declaration::new("t", 1, Kind::Latest) }
}
pub fn topics() -> Vec<(&'static str, Declaration)> {
    vec![(NameHeard::NEAR_TOPIC, NameHeard::declaration())]
}
"""
KEPT_VOICE = """
use pai_msgs::{NameHeard, Room};
fn look(bus: &Bus) {
    bus.latest(NameHeard::TOPIC);
    bus.latest(NameHeard::NEAR_TOPIC);
    bus.latest(Room::TOPIC);
}
#[cfg(test)]
mod tests { fn t(bus: &Bus) { bus.latest("name/heard"); } }
"""
KEPT_EARS = """
use pai_msgs::{NameHeard, Room};
fn run(bus: &Bus) {
    bus.publisher(NameHeard::TOPIC, "ears");
    bus.publisher(NameHeard::NEAR_TOPIC, "ears");
    bus.publisher(Room::TOPIC, "ears");
}
"""


class NeverKept(unittest.TestCase):
    def run_on(self, root: Path, voice: str, *more: str) -> tuple[int, dict]:
        for crate, package, source in [("msgs", "pai-msgs", KEPT_MSGS), ("voice", "pai-voice", voice),
                                       ("ears", "pai-ears", KEPT_EARS)]:
            (root / "crates" / crate / "src").mkdir(parents=True, exist_ok=True)
            (root / "crates" / crate / "Cargo.toml").write_text(f'[package]\nname = "{package}"\n')
            (root / "crates" / crate / "src" / ("lib.rs" if crate == "msgs" else "main.rs")).write_text(source)
        out = root / "out.json"
        status = orphans.main(["--root", str(root), "--json", str(out), "--awaited", "", "--sdk-read", "",
                               "--by-hand", "", *more])
        return status, json.loads(out.read_text())

    def test_an_events_last_value_is_never_kept(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            _, report = self.run_on(root, KEPT_VOICE)
            self.assertEqual([(f["orphan"], f["name"], f["by"]) for f in report["orphans"]],
                             [("never-kept", "name/heard", ["pai-voice"]), ("never-kept", "name/near", ["pai-voice"])])
            # Subscribed to instead, nothing is found; looked up again, the check fails.
            fixed = KEPT_VOICE.replace("bus.latest(NameHeard::", "bus.subscribe(NameHeard::")
            _, report = self.run_on(root, fixed)
            self.assertEqual(report["orphans"], [])
            base = root / "base.json"
            base.write_text(json.dumps(report))
            self.assertEqual(self.run_on(root, fixed, "--check", str(base))[0], 0)
            self.assertEqual(self.run_on(root, KEPT_VOICE, "--check", str(base))[0], 1)

    def test_a_read_that_sees_its_senders_is_a_read_and_self_is_its_impls_type(self):
        voice = """
            struct Asks;
            impl Other { const TOPIC: &'static str = "name/near"; }
            impl Asks {
                const TOPIC: &'static str = "body/request";
                fn new(bus: &Bus) { let reader = bus.subscribe_passing_callers(Self::TOPIC, "voice"); }
            }
        """
        with tempfile.TemporaryDirectory() as name:
            _, report = self.run_on(Path(name), voice)
            self.assertEqual([(f["orphan"], f["name"]) for f in report["orphans"] if f["name"] == "body/request"],
                             [("unpublished", "body/request")])
            self.assertEqual(report["unresolved"], [])

    def test_a_typed_read_that_sees_its_senders_is_a_read(self):
        body = """
            impl Asks {
                const TOPIC: &'static str = "body/request";
                fn new(bus: &Bus) { let reader = bus.subscribe_typed_passing_callers(Self::TOPIC, "body", "t/T"); }
            }
        """
        with tempfile.TemporaryDirectory() as name:
            _, report = self.run_on(Path(name), body)
            self.assertEqual([(f["orphan"], f["name"]) for f in report["orphans"] if f["name"] == "body/request"],
                             [("unpublished", "body/request")])
            self.assertEqual(report["unresolved"], [])

    def test_a_built_in_skill_and_a_person_are_readers(self):
        with tempfile.TemporaryDirectory() as name:
            above = Path(name)
            root = above / "os"
            _, report = self.run_on(root, KEPT_VOICE)
            unread = {f["name"] for f in report["orphans"] if f["orphan"] == "unread"}
            self.assertEqual(unread, set())
            alone = "fn quiet() {}"
            _, report = self.run_on(root, alone)
            self.assertEqual({f["name"] for f in report["orphans"]}, {"name/heard", "name/near", "room/state"})
            # A manifest in the repository alone gives room/state no reader.
            install = root / "crates/update/src/install.rs"
            install.parent.mkdir(parents=True)
            install.write_text('pub const PRODUCT_SKILLS: &[&str] = &[ /* "glance", */ ];')
            (above / "skills" / "glance").mkdir(parents=True)
            (above / "skills" / "glance" / "skill.toml").write_text('[permissions]\ntopics = ["room/state"]\n')
            self.assertEqual(orphans.skill_reads(root), [])
            install.write_text('pub const PRODUCT_SKILLS: &[&str] = &["glance",];')
            manifest = above / "skills/glance/skill.toml"
            text = '[permissions]\ntopics = ["room/state", "clock/local"]\n'
            manifest.write_text("enabled = false\n" + text)
            self.assertEqual(orphans.skill_reads(root), [])
            manifest.write_text(text)
            self.assertEqual([u.name for u in orphans.skill_reads(root)], ["room/state"])
            # A person's: a row excuses the orphan, and one no orphan needs fails the check.
            rows = root / "by-hand.tsv"
            rows.write_text("name/near\ta name nearly heard\n")
            base = root / "base.json"
            base.write_text(json.dumps(report))
            status, report = self.run_on(root, alone, "--by-hand", str(rows), "--check", str(base))
            self.assertEqual((status, [f["name"] for f in report["orphans"]]), (0, ["name/heard"]))
            rows.write_text("room/state\tthe room\n")
            self.assertEqual(self.run_on(root, alone, "--by-hand", str(rows), "--check", str(base))[0], 1)

    def test_a_table_of_rows_is_read_by_its_field(self):
        voice = """
            use pai_msgs::{NameHeard, Room};
            struct Spec { topic: &'static str, age_ms: u64 }
            pub const INPUTS: [Spec; 2] = [
                Spec { topic: Room::TOPIC, age_ms: 3_000 },
                Spec { topic: "name/heard", age_ms: 1_500 },
            ];
            fn run(bus: &Bus) {
                let inputs = INPUTS.iter().map(|spec| bus.subscribe(spec.topic, "voice"));
            }
        """
        with tempfile.TemporaryDirectory() as name:
            _, report = self.run_on(Path(name), voice)
            self.assertEqual([f["name"] for f in report["orphans"]], ["name/near"])
            self.assertEqual(report["unresolved"], [])

    def test_a_struct_it_is_handed_is_read_by_its_field(self):
        hear = """
            use pai_msgs::{NameHeard, Room};
            pub struct Topics { pub line: &'static str, pub of: &'static str }
            pub const FOR_THE_LAMP: Topics = Topics { line: Room::TOPIC, of: "name/heard" };
            pub fn serve(bus: &Bus, topics: Topics) {
                let says = bus.publisher_declared(topics.line, &Room::declaration(), "hear");
                let names = bus.subscribe(NameHeard::TOPIC, "hear");
                let near = bus.subscribe("name/near", "hear");
            }
        """
        with tempfile.TemporaryDirectory() as name:
            _, report = self.run_on(Path(name), hear)
            # Not every name its function names: only what the field can be.
            self.assertIn("pai-voice", report["names"]["room/state"]["publish"])
            self.assertNotIn("pai-voice", report["names"]["name/near"].get("publish", {}))
            self.assertEqual(report["unresolved"], [])


if __name__ == "__main__":
    unittest.main()
