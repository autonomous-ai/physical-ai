"""python3 -B -I os/tools/wires/wires_test.py: made code with one whole wire, one nobody reads and one nobody writes."""
import importlib.util, os

spec = importlib.util.spec_from_file_location("wires", os.path.join(os.path.dirname(os.path.abspath(__file__)), "wires.py"))
wires = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wires)

fields, topics = wires.wires("""
pub struct Stir {
    pub stirred_us: Option<u64>,
    pub r#ref: String,
}
impl Stir {
    pub const TOPIC: &str = "room/stir";
}
pub const SERVICE: &str = "room/ask";
""")
assert fields == {("Stir", "stirred_us"), ("Stir", "ref")}, fields
assert topics == {"room/stir": "Stir::TOPIC", "room/ask": "SERVICE"}, topics

ways = {
    "writes": ["Stir { stirred_us: Some(5) }", "now.stirred_us = Some(5);", "    stirred_us,", "first(&mut met.stirred_us, at);",
               'told["stirred_us"] = json!(5);', 'json!({"stirred_us": 5})'],
    "reads": ["if now.stirred_us > at {", 'world["signals"]["stirred_us"].as_u64()', '"/signals/stirred_us",', "let since = it.stirred_us;"],
}
for how, lines in ways.items():
    for line in lines:
        assert wires.named("stirred_us", {"world": line})["world"] == {how}, (how, line)
assert wires.named("stirred_us", {"world": "    stirred_us: Option<u64>,", "sim": "x.stirred_us"}) == {"world": {"names"}}
# the same word was there for another thing, and only one place more reads it
had = {"memory": "pages.stirred_us.len(); pages.stirred_us = 1;", "mind": "it.stirred_us"}
now = {"memory": had["memory"], "mind": "it.stirred_us; world.stirred_us"}
assert wires.named("stirred_us", now, had) == {"mind": {"reads"}}
assert wires.named("stirred_us", {"world": wires.code("// it reads now.stirred_us\n#[cfg(test)]\nmod tests { x.stirred_us }")}) == {}
says = {"world": "bus.publisher_declared(Stir::TOPIC, &Stir::declaration(), NAME)", "mind": 'bus.latest("room/stir")'}
assert wires.topic_ends("room/stir", "Stir::TOPIC", says) == {"world": {"writes"}, "mind": {"names"}}
print("ok")
