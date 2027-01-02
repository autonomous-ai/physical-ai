//! One small thing of its own, by a question of its own beside the steps, where what its eyes found waits for the next thought (#13470, 2 January).
//!
//! At a desk where somebody works and nobody talks a glance at the lamp began most thoughts, 128 an hour, and eight of thirteen acts in ten minutes were those of a listener to somebody who said nothing. With fewer
//! thoughts it grew dull, 9.9 different things an hour for 29.7. Our Qwen doesn't plan ahead: asked for several small acts to come it gave two in 3 of 30 thoughts (print 4787). Asked for one, now, it always does
//! something: of a hundred times it chose 3 times to stay as it is (print 4794). So it rests by when it is asked: **one thing of its own between two thoughts**, its thought's or one of these. By that it did as many
//! different things as before, 29.7 an hour, with 41 acts and looks for 74 (print 4801; by our Qwen over one film, and by no lamp yet).
use pai_mind::model::Ask;
use pai_msgs::{ActLibrary, ActionKind};
use serde_json::json;

/// What it is asked, ACTS being those of the small acts that the lamp has.
const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/small.md");

/// The acts that somebody at work beside it isn't disturbed by: Peter-actor's list on #13392 and #13470. One that isn't in the lamp's library isn't offered.
const ACTS: [&str; 10] = [
    "small_stretch",
    "look_lazily",
    "look_over_desk",
    "follow_something",
    "settle_weight",
    "listen_aside",
    "rest_head_low",
    "look_up_idly",
    "watch_it_fall",
    "loosen_neck",
];

/// The choice that is no act.
const STAYS: &str = "stay_as_you_are";

/// Its small acts, each with the line its library has of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Small(Vec<(String, String)>);

impl Small {
    /// Those the lamp has, in the order of [`ACTS`].
    pub fn of(library: &ActLibrary) -> Self {
        let line = |name: &str| library.acts.iter().find(|act| act.name == name);
        let had = ACTS.iter().filter_map(|name| line(name));
        Self(
            had.map(|act| (act.name.clone(), act.line.trim().to_owned()))
                .collect(),
        )
    }

    /// With none of them there is nothing to ask for but a look.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(name, _)| name.as_str())
    }

    /// The question, with how things are in `moment`.
    pub(crate) fn ask(&self, moment: &str) -> Ask {
        let acts = self.0.iter().map(|(name, line)| format!("{name}: {line}"));
        let acts = acts.collect::<Vec<_>>().join("\n");
        let page = PROMPT.trim().replacen("ACTS", &acts, 1);
        Ask {
            messages: vec![
                json!({"role": "system", "content": page}),
                json!({"role": "user", "content": moment}),
            ],
            ..Ask::default()
        }
        .of("one small thing of its own", 20)
    }

    /// What it chose by `answer`: nothing where it stays as it is, and where the answer names none of them.
    pub(crate) fn chosen(&self, answer: &str) -> Option<(ActionKind, String)> {
        let line = answer.trim().lines().next().unwrap_or_default();
        // "small stretch", "small_stretch: Rises slowly ..." and "- small_stretch" are that act.
        let words = |text: &str| -> Vec<String> {
            text.split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|word| !word.is_empty())
                .map(str::to_ascii_lowercase)
                .collect()
        };
        let said = words(line);
        let begins = |name: &str| said.starts_with(&words(name));
        if begins(STAYS) {
            return None;
        }
        // Of two that fit the longer: "look up idly" is an act, and "look up" a look.
        let act = self.names().filter(|name| begins(name));
        act.max_by_key(|name| name.len())
            .map(|name| (ActionKind::Act, name.to_owned()))
            .or_else(|| {
                let up = begins("look up").then(|| pai_mind::acts::looks("up"));
                up.flatten().map(|look| (ActionKind::Body, look.to_owned()))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(names: &[&str]) -> ActLibrary {
        let acts = names.iter();
        let acts = acts
            .map(|name| json!({"name": name, "digest": "0", "line": format!(" Does {name}. ")}));
        serde_json::from_value(json!({"acts": acts.collect::<Vec<_>>()})).unwrap()
    }

    #[test]
    fn only_acts_the_lamp_has_are_offered() {
        let small = Small::of(&library(&["nod", "look_lazily", "small_stretch"]));
        let ask = small.ask("You feel: calm");
        let page = ask.messages[0]["content"].as_str().unwrap();
        assert!(page.contains(
            "\nsmall_stretch: Does small_stretch.\nlook_lazily: Does look_lazily.\nlook up: "
        ));
        assert!(!page.contains("nod") && !page.contains("ACTS") && !page.contains("loosen_neck"));
        assert_eq!(ask.messages[1]["content"], "You feel: calm");
        assert!(Small::of(&library(&["nod"])).is_empty());
    }

    #[test]
    fn a_name_is_read_however_it_is_written_and_anything_else_is_nothing() {
        let small = Small::of(&library(&["small_stretch", "look_up_idly"]));
        let act = |name: &str| Some((ActionKind::Act, name.to_owned()));
        for (answer, want) in [
            ("small_stretch", act("small_stretch")),
            ("- small stretch.\n", act("small_stretch")),
            (
                "small_stretch: Rises slowly, rolls its head",
                act("small_stretch"),
            ),
            ("look up idly", act("look_up_idly")),
            ("look up", Some((ActionKind::Body, "aim_up".to_owned()))),
            ("stay_as_you_are: Sits as it sits", None),
            ("loosen_neck", None),
            ("look at them", None),
            ("none", None),
            ("", None),
        ] {
            assert_eq!(small.chosen(answer), want, "{answer}");
        }
    }
}
