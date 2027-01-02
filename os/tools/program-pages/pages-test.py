#!/usr/bin/env python3
"""pages.py on a small made-up brain: python3 -I os/tools/program-pages/pages-test.py"""
import importlib.util
import json
import pathlib
import tempfile
import unittest
from unittest.mock import patch

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("pages", HERE / "pages.py")
pages = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pages)


def link(a, b, flag="design", froms=("contract",), keys=("w", "r")):
    return {keys[0]: a, keys[1]: b, "flag": flag, "from": list(froms), "notes": []}


def topic(*links, kind="kept; on change", shape="{}"):
    return {"contract": True, "kind": kind, "shape": shape, "links": list(links)}


class Pages(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.repo = pathlib.Path(folder.name)
        self.crate("msgs", "pai-msgs", "impl Mood {\n    pub const TOPIC: &str = \"mood/state\";\n}\n", "lib.rs")
        (self.repo / "os/crates/msgs/src/memory_note.rs").write_text('pub const SERVICE: &str = "memory/note";\n')
        self.data = {"programs": {}, "topics": {}, "services": {}}

    def crate(self, folder, name, code, file="main.rs", needs=""):
        src = self.repo / "os/crates" / folder / "src"
        src.mkdir(parents=True, exist_ok=True)
        (src.parent / "Cargo.toml").write_text(f'[package]\nname = "{name}"\n[dependencies]\n{needs}')
        (src / file).write_text(code)
        if name != "pai-msgs":
            self.data = getattr(self, "data", {"programs": {}, "topics": {}, "services": {}})
            self.data["programs"][name] = {"role": "a part", "hw_in": [], "hw_out": []}
        return src.parent

    def ends(self, names):
        return pages.Ends(self.repo, self.data, names, pages.crates(self.repo))

    def test_the_code_is_what_counts(self):
        self.crate("a", "pai-a", "")
        self.crate("b", "pai-b", "")
        self.data["topics"]["x/y"] = topic(link("pai-a", "pai-b"))
        found = self.ends({"x/y": {"publish": {"pai-a": ["a:1"]}}})
        self.assertEqual(found.at("x/y", "publish"), ({"pai-a"}, set(), set()))
        self.assertEqual(found.at("x/y", "read"), (set(), {"pai-b"}, set()), "the design's reader isn't in the code")

    def test_an_end_the_design_does_not_know_is_shown(self):
        self.crate("a", "pai-a", "")
        self.assertEqual(self.ends({"new/one": {"read": {"pai-a": ["a:1"]}}}).of("pai-a", "read"), ["new/one"])

    def test_a_name_taken_from_the_shared_messages_counts(self):
        self.crate("a", "pai-a", "use pai_msgs::{Mood, World};\n")
        self.crate("b", "pai-b", "use pai_msgs::memory_note;\nfn f() { ask(memory_note::SERVICE) }\n")
        self.data["topics"]["mood/state"] = topic(link("pai-b", "pai-a"))
        self.data["services"]["memory/note"] = {"contract": True, "shape": "{}", "links": [link("pai-b", "pai-a", keys=("c", "p"))]}
        found = self.ends({})
        self.assertEqual(found.at("mood/state", "read")[0], {"pai-a"})
        self.assertEqual(found.at("mood/state", "publish"), (set(), {"pai-b"}, set()))
        self.assertEqual(found.at("memory/note", "call")[0], {"pai-b"})

    def test_a_name_only_in_a_test_or_a_comment_does_not_count(self):
        self.crate("a", "pai-a", '// "mood/state"\n#[cfg(test)]\nmod tests { const T: &str = "mood/state"; }\n')
        self.data["topics"]["mood/state"] = topic(link("pai-b", "pai-a"))
        self.assertEqual(self.ends({}).at("mood/state", "read"), (set(), {"pai-a"}, set()))

    def test_a_library_sends_for_the_program_that_links_it(self):
        self.crate("ipc", "pai-ipc", "", "lib.rs")
        del self.data["programs"]["pai-ipc"]
        self.crate("a", "pai-a", "", needs='pai-ipc = { path = "../ipc" }\n')
        self.data["topics"]["robot/outcome"] = topic(link("pai-a", "pai-b"))
        self.assertEqual(self.ends({"robot/outcome": {"publish": {"pai-ipc": ["i:1"]}}}).at("robot/outcome", "publish")[0], {"pai-a"})

    def test_a_library_one_program_links_is_that_programs_code(self):
        need = 'pai-ring = { path = "../ring" }\n'
        self.crate("ring", "pai-ring", "", "lib.rs")
        del self.data["programs"]["pai-ring"]
        self.crate("a", "pai-a", "", needs=need)
        names = {"light/state": {"publish": {"pai-ring": ["r:1"]}}}
        self.assertEqual(self.ends(names).at("light/state", "publish")[0], {"pai-a"})
        self.assertEqual(self.ends(names).of("pai-a", "publish"), ["light/state"])
        self.crate("b", "pai-b", "", needs=need)
        self.assertEqual(self.ends(names).at("light/state", "publish")[0], set(), "two link it, so neither is known to send it")

    def test_a_pattern_in_the_code_covers_the_topic(self):
        self.crate("a", "pai-a", "")
        self.data["topics"]["mic2/audio"] = topic(link("pai-v", "pai-a"))
        self.assertEqual(self.ends({"*/audio": {"read": {"pai-a": ["a:1"]}}}).at("mic2/audio", "read")[0], {"pai-a"})

    def test_not_yet_stays_not_yet(self):
        self.crate("a", "pai-a", '"x/y"')
        self.data["topics"]["x/y"] = topic(link("pai-b", "pai-a", "awaited"))
        self.assertEqual(self.ends({}).at("x/y", "read"), (set(), set(), {"pai-a"}))

    def test_the_contracts_row_wins_over_the_table_of_programs(self):
        self.crate("a", "pai-a", "")
        self.data["topics"]["x/y"] = topic(link("pai-a", "pai-b"), link("pai-c", "pai-b", froms=("table",)))
        self.assertEqual(self.ends({"x/y": {"publish": {"pai-a": ["a:1"]}}}).at("x/y", "publish"), ({"pai-a"}, set(), set()))

    def test_packaged_binaries_have_their_own_page_and_use_the_package_for_tests(self):
        crate = self.crate("body", "pai-body", "")
        deploy = self.repo / "os/deploy"
        deploy.mkdir()
        (deploy / "package-binaries.json").write_text(json.dumps({
            "core": ["pai-body"], "optional": ["pai-body-worker"], "development": ["pai-voice"]}))
        metadata = {"packages": [{"name": "pai-body", "manifest_path": str(crate / "Cargo.toml"),
                                 "targets": [{"kind": ["bin"], "name": name, "src_path": f"{crate}/src/bin/{name}.rs"}
                                             for name in ("pai-body", "pai-body-worker")]}]}
        with patch.object(pages.subprocess, "check_output", return_value=json.dumps(metadata)):
            packages = pages.inventory(self.repo)
        self.assertEqual(set(packages), {"pai-body", "pai-body-worker"})
        self.assertEqual(packages["pai-body-worker"].command(), "cargo test --locked -p pai-body")
        self.assertEqual(packages["pai-body-worker"].entry.name, "pai-body-worker.rs")

    def test_follow_sound_to_words_and_back_without_the_old_voice_or_a_reversed_topic(self):
        programs = {p: pages.Program(p, self.crate(p, p, ""), self.repo / "unused")
                    for p in ("pai-hear", "pai-sound", "pai-speak", "pai-mind", "pai-body", "pai-body-worker")}
        (programs["pai-mind"].crate / "src/main.rs").write_text("ask(pai_msgs::SAY_ACTION);")
        self.data["topics"]["hearing/turn"] = topic(link("pai-voice", "pai-mind"))
        scan = {
            "speaker/played": {"publish": {"pai-sound": [], "pai-hear": []}, "read": {"pai-hear": []}},
            "hearing/line": {"publish": {"pai-hear": [], "pai-voice": []}, "read": {"pai-hear": []}},
            "gate/senses": {"publish": {"pai-hear": []}, "read": {"pai-hear": []}},
            "mic2/audio": {"publish": {"pai-sound": []}},
            "speak/say": {"serve": {"pai-speak": []}},
            "volume/call": {"serve": {"pai-volume": []}},
            "body/move": {"serve": {"pai-body": []}},
        }
        names = pages.product_scan(scan, programs)
        ends = pages.Ends(self.repo, self.data, names, pages.crates(self.repo), programs)
        self.assertEqual(ends.at("hearing/turn", "publish"), ({"pai-hear"}, set(), set()))
        self.assertEqual(ends.at("speaker/played", "publish")[0], {"pai-sound"})
        self.assertIn("mic2/audio", ends.of("pai-hear", "read"))
        self.assertNotIn("hearing/line", ends.of("pai-hear", "read"))
        self.assertNotIn("gate/senses", ends.of("pai-hear", "publish"))
        self.assertIn("speak/say", ends.of("pai-mind", "call"))
        self.assertEqual(ends.at("speak/say", "serve")[0], {"pai-speak"})
        self.assertEqual(ends.at("volume/call", "serve")[0], {"pai-sound"})
        self.assertEqual(ends.at("body/move", "serve")[0], {"pai-body"})
        self.assertFalse(ends.of("pai-body-worker", "serve"))

    def test_task_bindings_include_only_the_chained_operations(self):
        code = """
const SKIP: &[&str] = &["unused"];
const READS: &[&str] = &["status", "targets"];
const APP: &[&str] = &["special"];
const PERSON: &str = "answer_ask";
for &op in READS.iter().chain(if app { APP } else { &[] }).chain(&[PERSON]).chain(&["answer"])
{
    let server = service::Server::bind_private(...);
}
"""
        self.assertEqual(pages.task_services(code),
                         {"tasks/status", "tasks/targets", "tasks/special", "tasks/answer_ask", "tasks/answer"})

    def test_a_retired_service_in_the_design_is_not_an_actual_call(self):
        self.crate("a", "pai-a", "")
        self.data["services"]["voice/say"] = topic(link("pai-voice", "pai-a", keys=("p", "c")))
        self.assertEqual(pages.rows_of(self.ends({}), None, "pai-a", "call", "serve", "–"), [])

    def test_a_page_not_finished_or_out_of_date_is_told(self):
        crate = self.crate("a", "pai-a", "const KEPT_FOR: u64 = 3;\n")
        page = pages.skeleton("pai-a", "a part", f"{pages.BEGIN}\n{pages.END}")
        self.assertEqual(len(pages.by_hand_problems(self.repo, "pai-a", crate, page)), len(pages.BY_HAND))
        done = page.replace(pages.TODO, "Words.")
        self.assertEqual(pages.by_hand_problems(self.repo, "pai-a", crate, done), [])
        gone = done.replace("## Rules to go\n\nWords.", "## Rules to go\n\n`KEPT_FOR` and `LONG_GONE`")
        self.assertIn("LONG_GONE", " ".join(pages.by_hand_problems(self.repo, "pai-a", crate, gone)))
        self.assertNotIn("KEPT_FOR", " ".join(pages.by_hand_problems(self.repo, "pai-a", crate, gone)))
        lost = done.replace("## Start reading here\n\nWords.", "## Start reading here\n\n`os/crates/a/src/gone.rs`")
        self.assertIn("gone.rs", " ".join(pages.by_hand_problems(self.repo, "pai-a", crate, lost)))

    def test_a_name_built_whole_as_it_runs_says_nothing_of_any_one_topic(self):
        self.crate("a", "pai-a", "")
        self.crate("b", "pai-b", "")
        seen, _, _ = self.ends({"*/*": {"read": {"pai-a": []}}, "*/audio": {"read": {"pai-b": []}}}).at("mic1/audio", "read")
        self.assertEqual(seen, {"pai-b"})

    def test_the_buss_list_has_every_topic_in_its_types_own_words(self):
        self.crate("a", "pai-a", "")
        self.crate("b", "pai-b", "")
        (self.repo / "os/crates/msgs/src/joy.rs").write_text("""/// How the lamp feels (`joy/state`), from [`Joy::new`]. More of it.
#[derive(Clone)]
pub struct Joy {
}
impl Joy {
    pub const TOPIC: &str = "joy/state";
    const LASTS: Duration = Duration::from_millis(2_500);
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Duration::from_secs(1))
            .lasting(Self::LASTS)
    }
}
""")
        words = self.repo / pages.WORDS
        words.parent.mkdir(parents=True)
        words.write_text("# words\nplain/one\tA plain one\nlong/gone\tNobody has it\n")
        ends = self.ends({"joy/state": {"publish": {"pai-a": []}, "read": {"pai-b": []}}, "plain/one": {"publish": {"pai-b": []}},
                          "no/words": {"read": {"pai-a": []}}, "a/call": {"serve": {"pai-a": []}, "call": {"pai-b": []}}})
        text, why = pages.bus_list(self.repo, ends)
        self.assertIn("| `joy/state` | How the lamp feels (`joy/state`), from `Joy::new` | latest | 1 s | 2.5 s | `pai-a` | `pai-b` |", text)
        self.assertIn("| `plain/one` | A plain one | – | – | – | `pai-b` | – |", text)
        self.assertIn("| `a/call` | `pai-a` | `pai-b` |", text)
        self.assertEqual([line.split(":")[0] for line in why], ["no/words", "long/gone"])


if __name__ == "__main__":
    unittest.main()
