#!/usr/bin/env python3
"""Tests for brain_design.py: the tables' forms on a small design, and this checkout's own docs.

    python3 -I os/tools/brain-v3-design/design-test.py
"""
import importlib.util
import os
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("brain_design", os.path.join(HERE, "brain_design.py"))
bd = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bd)

CONTRACT = """**Version 0.9, 20 December 2026**

| Name | Kind | Writer | Readers | Shape |
|---|---|---|---|---|
| `world/state` | kept; every second | `pai-world` | `pai-mind`, `pai-skills` (later) | `WorldState` |
| `robot/outcome` | event | every actor: `pai-voice`, `pai-body` | `pai-world` | `RobotOutcome` |
| `skills/impulses` | kept | `pai-skills` | the choice | `SkillImpulses` |

| Name | Provided by | Called by | Shape |
|---|---|---|---|
| `voice/say` | `pai-voice` | `pai-mind` | `Say` |
"""
DESIGN = """| Program | Status | In | Out | Serves |
|---|---|---|---|---|
| `pai-voice`<br>the voice | built |  | `robot/outcome` (new) to `pai-world` | `voice/say` called by `pai-mind` |
| `pai-body`<br>the body | built | `gate/senses`, `gate/hold` (new) from `pai-gate` | `robot/outcome` (new) to `pai-world` |  |
| `pai-gate`<br>the hard stops | new |  |  |  |
| `pai-world`<br>the world view | built | today also `name/heard` from `pai-voice` |  |  |
| `pai-mind`<br>the mind | new | `world/state` from `pai-world` |  |  |
| `pai-skills`<br>the skills | built |  | something new |  |
| `pai-choice`<br>the choice | new |  |  |  |
"""


class SmallDesign(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "os", "docs"))
            for name, text in ((bd.CONTRACT, CONTRACT), (bd.DESIGN, DESIGN)):
                with open(os.path.join(d, name), "w") as f:
                    f.write(text)
            cls.out = bd.design(d)

    def flags(self, topic):
        return {(e["w"], e["r"]): e["flag"] for e in self.out["topics"][topic]["links"]}

    def test_a_link_is_the_design_s_awaited_or_today_s(self):
        self.assertEqual(self.flags("world/state"), {("pai-world", "pai-mind"): "design", ("pai-world", "pai-skills"): "awaited"})
        self.assertEqual(self.flags("name/heard"), {("pai-voice", "pai-world"): "today"})

    def test_every_actor_is_each_actor(self):
        self.assertEqual(set(self.flags("robot/outcome")), {("pai-voice", "pai-world"), ("pai-body", "pai-world")})

    def test_the_choice_in_the_contract_is_the_program_whose_role_it_is(self):
        self.assertEqual(self.flags("skills/impulses"), {("pai-skills", "pai-choice"): "design"})

    def test_topics_on_one_line_share_its_other_end(self):
        for topic in ("gate/senses", "gate/hold"):
            self.assertEqual(self.flags(topic), {("pai-gate", "pai-body"): "design"})

    def test_an_ask_has_its_caller_and_provider(self):
        self.assertEqual([(e["c"], e["p"], e["flag"]) for e in self.out["services"]["voice/say"]["links"]], [("pai-mind", "pai-voice", "design")])

    def test_what_it_cannot_read_is_a_warning(self):
        self.assertEqual([w for w in self.out["warnings"] if w["where"].startswith("pai-skills")], [])
        self.assertIn("something new", self.out["programs"]["pai-skills"]["notes"])
        self.assertIn({"where": "no writer", "text": "x/y"}, self.warned("`x/y` is read somehow"))

    def warned(self, line):
        d = bd.Design()
        d.programs = {"pai-mind": {"hw_in": [], "hw_out": [], "notes": []}}
        del bd.warnings[:]
        d.topic("x/y")
        d.design_line("pai-mind", "in", line)
        self.assertIn({"where": "pai-mind in", "text": line}, bd.warnings)
        d.finish()
        return list(bd.warnings)

    def test_the_links_to_judge_leave_out_today_s(self):
        links = bd.links_to_judge(self.out)
        self.assertIn(["world/state", "pai-world", "pai-mind", "design", True, False], links)
        self.assertNotIn("name/heard", [x[0] for x in links])


class NamedInCode(unittest.TestCase):
    """A kept topic's reader whose own code names it: in quotes or by its pai-msgs type, not in a comment or a test."""

    FILES = {
        "os/crates/msgs/src/world.rs": 'pub struct WorldState;\nimpl WorldState {\n    pub const TOPIC: &str = "world/state";\n}\n'
                                       'pub struct WorldView;\nimpl WorldView {\n    pub const TOPIC: &str = WorldState::TOPIC;\n}\n',
        "os/crates/mind/Cargo.toml": '[package]\nname = "pai-mind"\n',
        "os/crates/mind/src/lib.rs": '#[cfg(test)]\nmod tests;\nfn f() { let _ = WorldView::TOPIC; }\n',
        "os/crates/mind/src/tests.rs": 'fn t() { let _ = "gate/hold"; }\n',
        "os/crates/skills/Cargo.toml": '[package]\nname = "skills"\n\n[[bin]]\nname = "pai-skills"\n',
        "os/crates/skills/src/main.rs": '// reads "world/state" when it can\nfn main() {}\n#[cfg(test)]\nmod t {\n    const X: &str = "gate/hold";\n}\n',
        "os/crates/body/Cargo.toml": '[package]\nname = "pai-body"\n',
        "os/crates/body/src/gate.rs": 'const HOLD: &str = "gate/hold";\n',
    }

    @classmethod
    def setUpClass(cls):
        with tempfile.TemporaryDirectory() as d:
            for name, text in cls.FILES.items():
                os.makedirs(os.path.dirname(os.path.join(d, name)), exist_ok=True)
                with open(os.path.join(d, name), "w") as f:
                    f.write(text)
            cls.topics = {
                "world/state": {"kind": "kept", "links": [{"w": "pai-world", "r": r} for r in ("pai-mind", "pai-skills", "pai-light")]},
                "gate/hold": {"kind": "kept", "links": [{"w": "pai-gate", "r": r} for r in ("pai-mind", "pai-skills", "pai-body")]},
                "hearing/line": {"kind": "event", "links": [{"w": "pai-voice", "r": "pai-mind"}]},
            }
            bd.mark_named(d, cls.topics)

    def named(self, topic):
        return {e["r"]: e.get("named") for e in self.topics[topic]["links"]}

    def test_by_its_type_or_in_quotes(self):
        self.assertEqual(self.named("world/state"), {"pai-mind": True, "pai-skills": False, "pai-light": None})
        self.assertEqual(self.named("gate/hold"), {"pai-mind": False, "pai-skills": False, "pai-body": True})

    def test_an_event_s_links_are_not_marked(self):
        self.assertNotIn("named", self.topics["hearing/line"]["links"][0])


class ThisCheckout(unittest.TestCase):
    def test_its_own_docs_are_read(self):
        out = bd.design()
        self.assertGreater(len(out["programs"]), 15)
        self.assertGreater(len(bd.links_to_judge(out)), 50)
        self.assertTrue(out["source"]["contract_version"])
        self.assertIn("links", bd.listed(out)[-1])

    def test_no_link_to_judge_names_the_old_pai_policy(self):
        # Brain v3 has no pai-policy: the choice is pai-choice (#11980), so a lamp on B never runs it.
        self.assertEqual([x for x in bd.links_to_judge(bd.design()) if "pai-policy" in x[1:3]], [])

    def test_the_mind_s_kept_topics_are_named_in_its_code(self):
        out = bd.design()
        marks = {(t, e["r"]): e.get("named") for t, x in out["topics"].items() if x["kind"] == "kept" for e in x["links"]}
        self.assertTrue(marks[("world/state", "pai-mind")])
        self.assertTrue(marks[("gate/hold", "pai-skills")])


if __name__ == "__main__":
    unittest.main()
