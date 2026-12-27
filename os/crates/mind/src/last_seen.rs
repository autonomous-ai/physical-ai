//! Whoever asked, and isn't in view any more: how they were last seen (contract 0.484).
//!
//! What a look-up found was said to an empty chair, 3 of 3 (dev.sh, #13006, 27 Dec). For twenty seconds somebody who has
//! walked out reads like somebody who looks aside, and a time can't tell the one from the other. How they went can: so the
//! turn that words the find is told that, and says it now or keeps it.
use crate::ago;
use pai_msgs::WorldGone;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

/// How whoever said `line` was last in view, in words, at `now_us`; `person` where they are known. Nothing while they are in
/// view, nor of a line whose face nobody saw.
pub fn whoever_asked(
    world: &Value,
    line: &str,
    person: Option<&str>,
    now_us: u64,
) -> Option<String> {
    let entries = world["happened"]["entries"].as_array();
    let said = (entries.into_iter().flatten().rev())
        .find(|entry| entry["kind"] == "heard" && entry["ref"] == line);
    let n = said.and_then(|said| said["face"]["n"].as_u64());
    let person = person.or_else(|| said.and_then(|said| said["heard"]["person"].as_str()));
    let gone = Vec::<WorldGone>::deserialize(&world["signals"]["gone"]).ok()?;
    let theirs = |one: &&WorldGone| match (person, one.person.as_deref()) {
        (Some(person), Some(theirs)) => person == theirs,
        _ => n.is_some_and(|n| one.n == n || one.was.contains(&n)),
    };
    let last = gone.iter().find(theirs)?;
    let since = Duration::from_micros(now_us.saturating_sub(last.last_us));
    let side = |left: bool| if left { "left" } else { "right" };
    // Their own width is the measure: it is the same step near and far.
    let how = if last.moved.abs() >= last.wide {
        format!("moving to your {}", side(last.moved < 0.0))
    } else if last.at.x < last.wide || last.at.x > 1.0 - last.wide {
        format!("at the {} edge of what you see", side(last.at.x < 0.5))
    } else {
        "in the middle of what you see, not moving away".to_owned()
    };
    let mut words = format!("Whoever asked was last in view {}, {how}.", ago(since));
    if world["signals"]["body"]["at_us"]
        .as_u64()
        .is_some_and(|at| at > last.last_us)
    {
        words.push_str(" You have seen somebody's body there since, without a face.");
    }
    Some(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;
    const ANA: &str = "p-0123456789abcdef";

    /// Ana asks at 10 s, and is in view until 14 s, at `x` of the picture at each quarter of a second. Told at 18 s.
    fn told(known: bool, x: impl Fn(u64) -> f64, after: impl Fn(u64) -> bool) -> Option<String> {
        let mut lamp = pai_world::World::new();
        for tick in 0..72 {
            let at = 100 * S + tick * S / 4;
            let here = tick < 56 || after(tick);
            let left = x(tick) - 0.05;
            let face = json!({"id": "f1", "xmin": left, "ymin": 0.3, "xmax": left + 0.1, "ymax": 0.5, "confidence": 0.9, "facing": true});
            let faces = if here { vec![face] } else { vec![] };
            lamp.look(serde_json::from_value(json!({"faces": faces})).unwrap(), at);
            let known = (known && here).then(|| pai_world::known::KnownFace {
                face: "f1".into(),
                person: ANA.into(),
            });
            lamp.known_faces(known.into_iter().collect());
        }
        let now_us = 118 * S;
        let mut world = serde_json::to_value(lamp.view(now_us, false)).unwrap();
        let n = lamp_number(&world);
        let line = json!({"kind": "heard", "ref": "l-1", "at_us": 110 * S, "face": {"n": n}, "heard": {"face": "f1"}});
        world["happened"] = json!({"entries": [line]});
        whoever_asked(&world, "l-1", known.then_some(ANA), now_us)
    }

    /// The number of the one face there was.
    fn lamp_number(world: &Value) -> Value {
        let gone = &world["signals"]["gone"][0]["n"];
        let here = &world["people"][0]["face"]["n"];
        if gone.is_null() {
            here.clone()
        } else {
            gone.clone()
        }
    }

    #[test]
    fn walking_out_and_looking_aside_are_two_things() {
        let nobody = |_: u64| false;
        for known in [true, false] {
            let still = told(known, |_| 0.5, nobody).unwrap();
            assert_eq!(
                still,
                "Whoever asked was last in view 4 s ago, in the middle of what you see, not moving away."
            );
            let out = |tick: u64| {
                if tick < 50 {
                    0.5
                } else {
                    0.5 - 0.07 * (tick - 50) as f64
                }
            };
            let left = told(known, out, nobody).unwrap();
            assert_eq!(
                left,
                "Whoever asked was last in view 4 s ago, moving to your left."
            );
            let edge = told(known, |_| 0.93, nobody).unwrap();
            assert_eq!(
                edge,
                "Whoever asked was last in view 4 s ago, at the right edge of what you see."
            );
            // Back again, or never away.
            assert_eq!(told(known, |_| 0.5, |tick| tick > 60), None);
        }
    }

    #[test]
    fn of_a_line_whose_face_nobody_saw_nothing_is_told() {
        let gone =
            json!([{"n": 7, "last_us": S, "at": {"x": 0.5, "y": 0.5}, "wide": 0.1, "moved": 0.0}]);
        let mut world = json!({"signals": {"gone": gone}, "happened": {"entries": [
            {"kind": "heard", "ref": "l-1", "heard": {}}]}});
        assert_eq!(whoever_asked(&world, "l-1", None, 5 * S), None);
        assert_eq!(whoever_asked(&world, "l-2", None, 5 * S), None);
        world["happened"]["entries"][0]["face"] = json!({"n": 7});
        world["signals"]["body"] = json!({"at_us": 2 * S});
        let told = whoever_asked(&world, "l-1", None, 5 * S).unwrap();
        assert!(
            told.ends_with("You have seen somebody's body there since, without a face."),
            "{told}"
        );
    }

    /// They asked, went, were back under another number and walked out: that is where they were last.
    #[test]
    fn asked_under_an_earlier_number_they_were_last_where_the_newest_one_was() {
        let gone = json!([{"n": 9, "was": [7], "last_us": 15 * S, "at": {"x": 0.05, "y": 0.3}, "wide": 0.1, "moved": -0.15}]);
        let world = json!({"signals": {"gone": gone}, "happened": {"entries": [
            {"kind": "heard", "ref": "l-1", "face": {"n": 7}, "heard": {}}]}});
        let told = whoever_asked(&world, "l-1", None, 18 * S).unwrap();
        assert_eq!(
            told,
            "Whoever asked was last in view 3 s ago, moving to your left."
        );
    }
}
