#!/usr/bin/env python3
"""inputs.py on a small made-up brain: python3 -B -I os/tools/program-pages/inputs-test.py"""
import contextlib
import importlib.util
import io
import pathlib
import tempfile
import unittest
from unittest.mock import patch

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("inputs", HERE / "inputs.py")
inputs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(inputs)

READ = {"pai-world": {"a/line", "a/stop", "a/other"}, "pai-thought": {"world/state", "a/line", "b/pages"},
        "pai-mind": {"world/state", "a/stop"}, "pai-arm": {"a/stop", "c/own"}}
OWN = {program: set() for program in READ}
LINES = ["# a remark", "pai-thought\ta/line\topen\tgoes with the list", "pai-thought\tb/pages\tbeside\twhat it remembers",
         "pai-mind\ta/stop\tkept\ta stop has to hold", "pai-arm\ta/stop\tkept\ta stop has to hold"]


class Inputs(unittest.TestCase):
    def found(self, lines=LINES, own=(), **more):
        rows, why = inputs.listed("\n".join(lines))
        read = {p: READ[p] | more.get(p.removeprefix("pai-"), set()) for p in READ}
        return why + inputs.problems(read, OWN | {"pai-arm": set(own)}, rows)

    def test_all_named_is_all_right(self):
        self.assertEqual(self.found(), [])

    def test_a_new_topic_taken_twice_is_red_in_every_program(self):
        for program in ("thought", "mind", "arm"):
            found = self.found(**{program: {"a/other"}})
            self.assertEqual(len(found), 1, program)
            self.assertIn("take it from world/state", found[0])

    def test_what_a_program_says_itself_is_no_second_way(self):
        self.assertEqual(self.found(own={"a/other"}, arm={"a/other"}), [])

    def test_one_taken_twice_is_not_beside_the_world(self):
        self.assertIn("take it from world/state", self.found([*LINES, "pai-mind\ta/other\tbeside\tno"], mind={"a/other"})[0])

    def test_what_the_world_does_not_read_wants_its_place_for_the_two_that_think_and_talk(self):
        self.assertIn("say in inputs.tsv where it belongs", self.found(mind={"c/new"})[0])
        self.assertEqual(self.found(arm={"c/new"}), [])

    def test_what_comes_from_the_world_needs_no_line(self):
        self.assertEqual(self.found(mind={"world/doing"}), [])

    def test_once_the_world_reads_it_a_line_beside_is_red(self):
        self.assertIn("take it from world/state", self.found(world={"b/pages"})[0])

    def test_a_line_whose_topic_is_gone_is_red(self):
        self.assertIn("its line can go", self.found([*LINES, "pai-mind\ta/line\topen\tlater"])[0])
        self.assertIn("its line can go", self.found([*LINES, "pai-gone\ta/line\topen\tlater"])[0])

    def test_what_the_world_does_not_read_is_neither_open_nor_kept(self):
        self.assertIn("it is no `open`", self.found([*LINES, "pai-arm\tc/own\topen\tlater"])[0])

    def test_a_line_that_is_no_line_is_red(self):
        for line in ("pai-mind\ta/stop\topen\ttwice named", "pai-mind\tx/y\tperhaps\twords", "pai-arm\tx/y\tbeside\twords",
                     "pai-mind x/y", "pai-mind\tx/y\topen\t "):
            self.assertEqual(len(self.found([*LINES, line])), 1, line)

    def test_an_old_page_is_red_until_it_is_made_again(self):
        with tempfile.TemporaryDirectory() as folder:
            repo = pathlib.Path(folder)
            for name in (inputs.LIST, inputs.PAGE):
                (repo / name).parent.mkdir(parents=True, exist_ok=True)
            (repo / inputs.LIST).write_text("\n".join(LINES))

            def run(*more):
                with (patch.object(inputs, "ends", return_value=(READ, OWN, ["other-unit"], {})),
                      contextlib.redirect_stdout(io.StringIO()) as out):
                    return inputs.main(["--repo", folder, *more]), out.getvalue()

            self.assertEqual(run("--check")[0], 1)
            self.assertEqual(run()[0], 0)
            self.assertEqual(run("--check")[0], 0)
            text = (repo / inputs.PAGE).read_text()
            self.assertIn("| a stop has to hold | `pai-arm` | `a/stop` |", text)
            self.assertIn("| `pai-thought` | 3 | yes | 1 | 0 |", text)
            self.assertIn("| **all** |  |  | **1** | **0** | **2** |", text)
            self.assertIn("`other-unit`", text)
            (repo / inputs.PAGE).write_text(text + "by hand\n")
            self.assertIn("is an old one", run("--check")[1])


class FromTheCode(unittest.TestCase):
    def test_a_list_that_is_walked_is_read_and_one_that_is_asked_is_not(self):
        code = '''
pub const TOPICS: [&str; 3] = ["a/line", "a/stop", Seen::TOPIC];
const NEVER: &[&str] = &["b/pages", "c/own"];
const MORE: &[&str] = &["d/one", Unknown::TOPIC];
fn main() { for topic in TOPICS { listen(topic); } if NEVER.contains(&topic) {} MORE.iter().for_each(listen); }
'''
        self.assertEqual(inputs.by_lists(code, {"Seen": "e/seen"}), {"a/line", "a/stop", "e/seen", "d/one"})

    def test_a_type_has_its_topic(self):
        code = "impl Seen {\n    /// Its name.\n    pub const TOPIC: &str = \"e/seen\";\n}\nimpl Other {\n    fn x() {}\n}\n"
        self.assertEqual(inputs.of_types(code), {"Seen": "e/seen"})

    def test_a_topic_heard_by_a_helper_of_another_crate_is_read(self):
        code = '''use x;
impl Energy {
    fn on(bus: Bus) -> Self { bus.subscribe(TOPIC) }
}
impl Pause {
    pub fn on(bus: &Bus) -> Self { said(bus) }
}
fn said(bus: &Bus) -> bool {
    bus.subscribe(TOPIC)
}
impl Other { fn x(self) { self.said() } }
'''
        self.assertEqual([inputs.helpers_at(code, line) for line in (3, 9, 1)], [{"Energy"}, {"Pause", "said"}, set()])
        helpers = {("body", "energy_in", "Energy"): {"a/energy"}, ("body", "energy_in", "Other"): {"a/other"}}
        self.assertEqual(inputs.by_helpers("let e = pai_body::energy_in::Energy::on(bus); pai_body::energy_in::MOST", helpers), {"a/energy"})

    def test_a_part_named_to_a_function_that_reads_what_it_says_is_read(self):
        msgs = 'impl Holds {\n    pub fn topic(part: &str) -> String {\n        format!("a/holds/{part}")\n    }\n}\n'
        shared = ("pub fn held(bus: &Bus, part: &str) -> Option<Holds> {\n    let kept = bus.latest(&Holds::topic(part))?;\n    kept.parse()\n}\n"
                  "pub fn says(bus: &Bus, part: &str) {\n    bus.publisher(&Holds::topic(part))\n}\n")
        helpers = inputs.by_a_name(msgs, {("ipc", "ends"): shared})
        self.assertEqual(helpers, {("ipc", "ends", "held"): "a/holds/{}"})
        self.assertEqual(inputs.named_to('let list = pai_ipc::ends::held(bus, "tasks").ok();', helpers), {"a/holds/tasks"})
        for code in ('pai_ipc::ends::held(bus, part); say("tasks")', 'pai_ipc::ends::says(bus, "tasks")'):
            self.assertEqual(inputs.named_to(code, helpers), set(), code)

    def test_a_messages_own_type_reads_only_where_its_reading_function_is_called(self):
        code = "impl Rules {\n    pub fn declaration() {}\n\n    pub fn holds_on(bus: &Bus) -> bool {\n        bus.latest(Self::TOPIC)\n    }\n}\n"
        self.assertEqual([inputs.asked_at(code, line) for line in (1, 2, 5)], ["", "declaration", "holds_on"])
        helpers = {("msgs", "lib", "Rules::holds_on"): {"a/rules"}}
        self.assertEqual(inputs.by_helpers("if pai_msgs::Rules::holds_on(&bus) {}", helpers), {"a/rules"})
        self.assertEqual(inputs.by_helpers("use pai_msgs::{Rules, Air}; (Rules::TOPIC, Rules::declaration())", helpers), set())

    def test_a_helper_named_without_its_module_counts_too(self):
        helpers = {("msgs", "consent_state", "Follow"): {"a/yes"}, ("msgs", "consent_state", "follow"): {"a/no"}}
        for code in ("pai_msgs::Follow::start(bus)", "use pai_msgs::{\n    Air, Follow,\n};", "pai_msgs::consent_state::Follow::start(bus)"):
            self.assertEqual(inputs.by_helpers(code, helpers), {"a/yes"})
        self.assertEqual(inputs.by_helpers("pai_msgs::Follows; pai_ipc::Follow; pai_msgs::follow()", helpers), set())

    def test_a_topic_given_to_a_function_of_its_own_that_reads_it_is_read(self):
        of = {"Voice": "a/voice", "Air": "a/air", "Light": "a/light", "Room": "a/room"}
        code = '''impl Own {
    fn kept<T>(&self, topic: &str) -> Option<T> {
        self.bus.latest(topic).ok()?
    }
    fn told(&self, topic: &str) {
        log(topic);
    }
    fn all(&self) {
        self.kept::<Voice>(Voice::TOPIC);
        self.told(Air::TOPIC);
        topics.push(Room::TOPIC.to_owned());
        said.push(Light::TOPIC.to_owned());
    }
}
'''
        self.assertEqual(inputs.by_own_functions([code], of), {"a/voice", "a/room"})

    def test_a_reader_behind_another_one_and_one_in_a_closure(self):
        code = """
impl Bus {
    fn kept<T>(&self, topic: &str) -> Option<T> {
        self.bus.latest(topic).ok()
    }
    fn fact<T>(&self, name: &str, topic: &str) -> Option<T> {
        self.world(name).or_else(|| self.kept(topic))
    }
    fn set<T>(&self, of: fn(Me) -> Option<T>, topic: &str) -> Option<T> {
        self.me().and_then(of).or_else(|| self.kept(topic))
    }
    fn says(&self, name: &str, topic: &str) {
        self.bus.publisher(topic, name)
    }
    fn all(&self) {
        self.fact::<Loud>("volume", Loud::TOPIC);
        self.says("volume", Said::TOPIC);
        self.set(|me| me.voice, Voice::TOPIC);
        let of = |topic, kind: &str| bus.subscribe_typed(topic, "a", kind);
        of(Net::TOPIC, Net::TYPE);
    }
}
"""
        of = {"Loud": "a/loud", "Said": "a/said", "Net": "a/net", "Voice": "a/voice", "Body": "a/body"}
        self.assertEqual(inputs.readers_of(code), {"kept", "fact", "set", "of"})
        self.assertEqual(inputs.by_own_functions([code], of), {"a/loud", "a/net", "a/voice"})
        there = "pub(super) fn of_the_body(bus: &Bus, topic: &str) -> Subscriber {\n    bus.subscribe(topic)\n}\n"
        self.assertEqual(inputs.by_own_functions([there, "fn on() {\n    of_the_body(bus, Body::TOPIC);\n}\n"], of), {"a/body"})

    def test_a_helper_is_found_in_a_list_of_names_too(self):
        helpers = {("name", "own", "Voice"): {"a/line"}, ("name", "own", "Other"): {"a/other"}, ("name", "hear", "listen"): {"a/ear"}}
        for code in ("use pai_name::{\n    hear::listen,\n    own::{self, Voice},\n};\n", "use pai_name::own::{self, Voice};\nuse pai_name::hear::listen;\n"):
            self.assertEqual(inputs.by_helpers(code, helpers), {"a/line", "a/ear"})
        by_module = "use pai_name::{\n    own::{self, take},\n    said::GAP,\n};\nfn on() { own::Voice::on(bus) }\n"
        self.assertEqual(inputs.by_helpers(by_module, helpers), {"a/line"})
        self.assertEqual(inputs.by_helpers("fn told(line: &pai_msgs::SaidLine) {}", helpers), set())

    def test_a_topic_with_a_name_of_its_own_and_the_folder_of_everybody(self):
        code = """
fn from(bus: &Bus, topic: &str, kind: &str) -> io::Result<Subscriber> {
    bus.subscribe_typed(topic, "a", kind)
}
fn new() {
    let (pages, changed) = (Pages::TOPIC, Changed::TOPIC);
    from(bus, pages, Pages::TYPE);
    from(bus, changed, Changed::TYPE);
}
"""
        of = {"Pages": "a/pages", "Changed": "a/changed", "Other": "a/other"}
        self.assertEqual(inputs.by_own_functions([code], of), {"a/pages", "a/changed"})
        folder = "fn all() {\n    std::fs::read_dir(self.root().join(pai_msgs::PEOPLE_TOPICS));\n}\n"
        self.assertEqual(inputs.by_own_functions([folder], of), {inputs.PEOPLE})

    def test_code_behind_a_module_of_tests_is_looked_at(self):
        code = "#[cfg(test)]\nmod x;\nfn a() {}\n#[cfg(test)]\nmod tests {\n    fn b() {\n    }\n}\nfn c() {}\n"
        self.assertEqual(inputs.TESTS.sub("", code), "fn a() {}\nfn c() {}\n")

    def test_a_topic_two_programs_say_is_nobodys_own(self):
        self.assertEqual(inputs.alone_says({"one": {"a/line", "a/mine"}, "two": {"a/line"}}), {"one": {"a/mine"}, "two": set()})


class WayBackTest(unittest.TestCase):
    """One reader goes by the world and the other never did: `hearing/turn` in the talk, 31 December."""

    def test_a_way_back_names_each_file_that_reads_it(self):
        files = {"judge.rs": "let turns = bus.subscribe(Turn::TOPIC);", "talk.rs": "bus.latest(Turn::TOPIC)",
                 "says.rs": "bus.publisher_declared(Turn::TOPIC, &Turn::declaration(), NAME)"}
        at = {"pai-mind": inputs.places(files, {"Turn": "a/turn"})}
        self.assertEqual(at["pai-mind"], {"a/turn": {"judge.rs", "talk.rs"}})
        read = {inputs.WORLD: {"a/turn"}, "pai-mind": {"a/turn"}}
        why = lambda words, kind="back": inputs.problems(read, {"pai-mind": set()}, {("pai-mind", "a/turn"): (kind, words)}, at)
        self.assertIn("doesn't name talk.rs", why("the judge, `judge.rs`, goes by the world")[0])
        self.assertEqual(why("both go by the world: `judge.rs`, `talk.rs`"), [])
        self.assertEqual(why("a stop", "kept"), [])
        # One file alone needs no name.
        at["pai-mind"]["a/turn"] = {"judge.rs"}
        self.assertEqual(why("the judge goes by the world"), [])
        # And where none is found, by a name this doesn't know, that is no yes.
        at["pai-mind"] = {}
        self.assertIn("nobody found who reads a/turn", why("the judge goes by the world")[0])
        self.assertEqual(why("the judge, `call/judge.rs`, goes by the world"), [])


if __name__ == "__main__":
    unittest.main()
