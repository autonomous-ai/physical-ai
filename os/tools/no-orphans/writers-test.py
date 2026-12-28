#!/usr/bin/env python3
"""writers.py on a small lamp: python3 -B -I os/tools/no-orphans/writers-test.py"""
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import writers  # noqa: E402

MSGS = """
pub struct Line { pub text: String, pub cut: bool, pub scope: Option<u8> }
impl Line { pub const TOPIC: &str = "voice/line"; }
pub struct Other { pub why: String }
"""
SPEAK = """
fn run(bus: &Bus) {
    let mut out = bus.publisher(pai_msgs::Line::TOPIC, "speak");
    let mut line = Line { text: said, cut: false, scope: None };
    line.cut = true;
    out.publish_json(0, &line);
}
#[cfg(test)]
mod tests { fn t() { Line { text: x, cut: true, scope: Some(1) }; } }
"""
READ = """
fn read(line: &Line) { if let Line { scope: Some(owner), .. } = line { go(owner) } }
"""
CUT = {"Line.cut": ("os/crates/speak/src/main.rs", "line.cut = true")}
SCOPE = {"Line.scope": ("-", "Nobody says it.")}


class Writers(unittest.TestCase):
    def faults(self, rows, speak=SPEAK, topics=("voice/line",)):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for crate, name, text in (("msgs", "lib", MSGS), ("speak", "main", speak), ("mind", "main", READ)):
                src = root / "os/crates" / crate / "src"
                src.mkdir(parents=True)
                (src.parent / "Cargo.toml").write_text(f'[package]\nname = "pai-{crate}"\n')
                (src / f"{name}.rs").write_text(text)
            (root / "sdk/bridge/src").mkdir(parents=True)
            listed = "".join(f'    "{topic}",\n' for topic in topics)
            (root / "sdk/bridge/src/offered.rs").write_text(f"pub const OFFERED: &[&str] = &[\n{listed}];\n")
            (root / "sdk/js/src").mkdir(parents=True)
            shape = "{ text: string; cut?: boolean; scope?: number }"
            (root / "sdk/js/src/api.d.ts").write_text(
                f"export type Line = {shape};\nexport const topics: {{\n" +
                "".join(f'  readonly t{i}: Topic<"{topic}", Line>;\n' for i, topic in enumerate(topics)) + "};\n")
            (root / "sdk/reference").mkdir()
            (root / "sdk/reference/released.json").write_text(json.dumps({"types": {"Line": shape}}))
            return writers.faults(root / "os", rows)

    def test_a_field_set_to_nothing_where_it_is_built_has_no_writer(self):
        said = self.faults({})
        self.assertEqual([one.split()[0] for one in said], ["Line.cut", "Line.scope"])

    def test_a_place_and_a_sentence_answer_for_what_it_cannot_see(self):
        self.assertEqual(self.faults(CUT | SCOPE), [])

    def test_the_place_must_still_write_it(self):
        said = self.faults(CUT | SCOPE, SPEAK.replace("line.cut = true;", "// line.cut = true"))
        self.assertEqual(len(said), 1)
        self.assertIn("no longer has", said[0])

    def test_a_topic_is_looked_up_by_its_name(self):
        said = self.faults(CUT | SCOPE, topics=("voice/line", "voice/lost"))
        self.assertEqual([one.split(":")[0] for one in said], ["voice/lost"])

    def test_nobody_is_untrue_once_somebody_writes_it(self):
        said = self.faults(CUT | SCOPE, SPEAK.replace("scope: None", "scope: whose"))
        self.assertEqual(len(said), 1)
        self.assertIn("take the row out", said[0])

    def test_a_row_for_nothing_fails(self):
        self.assertEqual(len(self.faults(CUT | SCOPE | {"Line.gone": ("-", "Nobody.")})), 1)


if __name__ == "__main__":
    unittest.main()
