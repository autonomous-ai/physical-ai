#!/usr/bin/env python3
"""world_fields.py on small made-up types: python3 -B -I os/tools/program-pages/world-fields-test.py"""
import importlib.util
import pathlib
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("world_fields", HERE / "world_fields.py")
world = importlib.util.module_from_spec(spec)
spec.loader.exec_module(world)

TYPES = '''
pub struct WorldState {
    /// Faces.
    pub people_in_view: u8,
    pub room: Room,
}

pub struct WorldView {
    #[serde(flatten)]
    pub state: WorldState,
    #[serde(rename = "self", default)]
    pub lamp: Option<WorldSelf>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub signals: Option<crate::WorldSignals>,
    pub zone: Option<String>,
}

pub struct WorldSelf {
    pub r#type: u8,
}

pub struct WorldSignals {
    pub name: u8,
    pub now: crate::WorldNow,
}

pub struct WorldMe {
    pub language: Option<u8>,
}

pub struct WorldNow {
    pub paused: Option<bool>,
}

pub const FIELDS_STAY_ON_THE_LAMP: &[(&str, &str)] = &[
    (Another::TOPIC, Another::SIGNALS),
    (WorldView::TOPIC, WorldView::TYPE),
    (WorldView::TOPIC, WorldView::SIGNALS),
];

impl Another {
    pub const SIGNALS: &str = "not these";
    fn for_skills() {
        let private = [Self::NOTHING];
    }
}

impl WorldView {
    const SIGNALS: &str = "signals";
    const TYPE: &str = "self.type";
    fn for_skills() {
        let private = [
            Self::SIGNALS,
        ];
    }
}
'''
THERE = ["people_in_view", "room", "self.type", "signals.name", "signals.now.paused", "zone", "me/language"]
LINES = ["# a remark", "people_in_view\tnow\ta/faces\t684\tFaces in view", "room\tnow\ta/line\t12\tBusy or quiet",
         "self.type\tnow\t-pai-world\t30000\tWhich it is", "signals.name\tnow\ta/name\t.\tIts name",
         "signals.now.paused\tnow\ta/line\t.\tWhether it is paused", "zone\tme\ta/zone\t.\tThe time zone",
         "me/language\tme\ta/zone\t.\tThe language"]
READ = {"a/faces", "a/line", "a/name", "a/zone"}


def table(head, rows):
    return ["| " + " | ".join(row) + " |" for row in (head, *rows)] + [""]


class Fields(unittest.TestCase):
    def found(self, lines=LINES, there=THERE, read=READ):
        rows, why = world.listed("\n".join(lines))
        return why + world.problems(there, rows, read)

    def test_the_fields_come_from_the_types(self):
        self.assertEqual(world.fields(TYPES), THERE)
        self.assertEqual(world.kept_from_skills(TYPES), ["signals"])
        self.assertEqual(world.kept_on_the_lamp(TYPES), ["self.type", "signals"])

    def test_all_named_is_all_right(self):
        self.assertEqual(self.found(), [])

    def test_a_new_field_is_red(self):
        self.assertIn("not in world-fields.tsv", self.found(there=[*THERE, "signals.new"])[0])

    def test_a_field_that_is_gone_is_red(self):
        self.assertIn("its line can go", self.found(there=THERE[:-1])[0])

    def test_a_source_the_world_does_not_read_is_red(self):
        self.assertIn("pai-world doesn't read that", self.found(read=READ - {"a/zone"})[0])

    def test_a_line_that_is_no_line_is_red(self):
        for line in ("room\tnow\ta/line\t12\ttwice", "x\tnowhere\ta/line\t1\twords", "x\tnow\ta/line\toften\twords",
                     "x\tnow\ta/line\t1", "x\tnow\ta/line\t1\t "):
            self.assertEqual(len(self.found([*LINES, line])), 1, line)

    def test_what_stays_on_the_lamp(self):
        private = ["signals", "people.person"]
        self.assertEqual([world.goes_out(field, private) for field in ("signals.name", "people", "people_in_view", "me/language")], ["no", "in part", "yes", "no"])

    def test_the_bridge_has_a_list_of_its_own(self):
        bridge = '''const NOT_TOLD: &[(&str, &str)] = &[
    (Another::TOPIC, "words"),
    (WorldState::TOPIC, "heard.ago"),
    (WorldState::TOPIC, "self.light.by"),
];
const SPOKE_KIND: &str = "last_kind";
'''
        left_out, otherwise = world.altered_by_bridge(bridge)
        self.assertEqual((left_out, otherwise), (["heard.ago", "self.light.by"], ["last_kind"]))
        self.assertEqual([world.goes_out(field, left_out) for field in ("heard.ago", "self.light", "heard")], ["no", "in part", "in part"])

    def test_the_page(self):
        text = world.page(THERE, world.listed("\n".join(LINES))[0], ["people_in_view", "signals"], ["signals"], table)
        self.assertIn("| `signals.name` | Its name | `a/name` | – | no | no |", text)
        self.assertIn("| `people_in_view` | Faces in view | `a/faces` | 684 | no | yes |", text)
        self.assertIn("| `self.type` | Which it is | pai-world | each message | yes | yes |", text)
        self.assertLess(text.index("## `me`"), text.index("## `now`"))
        self.assertLess(text.index("`self.type`"), text.index("`people_in_view`"))


if __name__ == "__main__":
    unittest.main()
