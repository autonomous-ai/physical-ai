//! Who else is there: whose each other near face is, beside the nearest one's
//! (`docs/eyes.md`, "Everybody who is known"; contract 0.159).
//!
//! The nearest person's check decides the one known, with its holds, and
//! nothing here changes it. The others are matched at the same check, on the
//! NPU alone (`npu::print::Prints::print_npu_alone`), and are known only while
//! they match: no hold, no lower bar, no second try.
use crate::{identity::Bars, npu::print::PRINT_BORDER, who::People};

/// One other near face: its passing id, and its print.
pub struct Seen {
    pub face: String,
    pub print: Vec<f32>,
}

/// Whose each of `seen` is, as (passing id, memory's id). A likeness must
/// reach the bar a match has in `bars`, and by the NPU's border more, so that the
/// CPU's print would say the same. One person is on one face: the more alike. `nearest`, the one
/// known at the lamp, is on nobody else.
pub fn known(
    people: &People,
    seen: &[Seen],
    nearest: Option<&str>,
    bars: Bars,
) -> Vec<(String, String)> {
    let mut matched: Vec<(&str, String, f32)> = seen
        .iter()
        .filter_map(|seen| {
            let (name, alike) = people.who_at(&seen.print, bars.same + PRINT_BORDER)?;
            let theirs = nearest.is_some_and(|nearest| crate::who::same_name(nearest, &name));
            (!theirs).then(|| Some((seen.face.as_str(), people.id_of(&name)?, alike)))?
        })
        .collect();
    matched.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut known: Vec<(String, String)> = Vec::new();
    for (face, id, _) in matched {
        if known.iter().all(|(_, taken)| *taken != id) {
            known.push((face.to_owned(), id));
        }
    }
    // By face, so that two nearly as alike don't change places from check to check: that would
    // count as news and wake every wait.
    known.sort();
    known
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{identity::STRICT_SAME, who::PRINT};

    /// A print `alike` to `axis`'s, the rest of it like nobody's.
    fn print(axis: usize, alike: f32) -> Vec<f32> {
        let mut print = vec![0.0; PRINT];
        print[axis] = alike;
        print[PRINT - 1] = (1.0 - alike * alike).sqrt();
        print
    }

    #[test]
    fn each_other_face_is_whose_it_matches_and_nobody_is_on_two() {
        let folder = std::env::temp_dir().join(format!("pai-eyes-others-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("people.json");
        let mut people = People::open(file).unwrap().with_stable_ids(true);
        let names = ["Generated One", "Generated Two", "Generated Three"];
        for (axis, name) in names.into_iter().enumerate() {
            people.remember(name, vec![print(axis, 1.0)], 1).unwrap();
        }
        let ids = names.map(|name| people.id_of(name).unwrap());
        let seen = |faces: &[(&str, usize, f32)]| -> Vec<Seen> {
            let one = |(face, axis, alike): &(&str, usize, f32)| Seen {
                face: (*face).into(),
                print: print(*axis, *alike),
            };
            faces.iter().map(one).collect()
        };
        let known = |faces: &[(&str, usize, f32)], nearest: Option<&str>| {
            known(&people, &seen(faces), nearest, Bars::STRICT)
        };
        let on = |face: &str, who: usize| (face.to_owned(), ids[who].clone());

        // Two known people beside the nearest, and a visitor just at the bar.
        let three = [("f2", 1, 0.8), ("f3", 2, 0.6), ("f4", 0, STRICT_SAME)];
        assert_eq!(known(&three, None), [on("f2", 1), on("f3", 2)]);
        // The one known at the lamp is on no other face.
        assert_eq!(known(&three, Some("generated two")), [on("f3", 2)]);
        // Two faces like one person: the more alike is theirs, the other nobody's.
        let twins = [("f2", 1, 0.5), ("f3", 1, 0.7)];
        assert_eq!(known(&twins, None), [on("f3", 1)]);
        // The same two, whichever is the more alike at this check: the same list.
        let turned = [("f2", 1, 0.6), ("f3", 2, 0.8)];
        assert_eq!(known(&turned, None), [on("f2", 1), on("f3", 2)]);
        assert_eq!(known(&[], None), []);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
