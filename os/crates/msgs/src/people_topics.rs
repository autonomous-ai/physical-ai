//! A topic for each person memory knows (#12831): `memory/people/<person>`, by memory's own id for
//! them. Nobody can list such names ahead, so a list of topics can't hold them. Whether a topic
//! stays on the lamp is therefore asked of [`stays_on_the_lamp`], never of the list.
use crate::STAYS_ON_THE_LAMP;

/// Where the people's topics are: each is one below this.
pub const PEOPLE_TOPICS: &str = "memory/people";

/// The topic of the person memory knows by `id` ([`crate::known::is_person_id`]): `p-7f3a…` is
/// `memory/people/p_7f3a…`, as a topic's name takes no hyphen. `None` for anything else.
pub fn person_topic(id: &str) -> Option<String> {
    crate::known::is_person_id(id).then(|| format!("{PEOPLE_TOPICS}/{}", id.replace('-', "_")))
}

/// Memory's id for the person whose topic `topic` is: [`person_topic`] read back.
pub fn person_of_topic(topic: &str) -> Option<String> {
    let below = topic.strip_prefix(PEOPLE_TOPICS)?.strip_prefix('/')?;
    let id = below.replace('_', "-");
    (person_topic(&id).as_deref() == Some(topic)).then_some(id)
}

/// Whether `topic` is a person's, or anything else at or below [`PEOPLE_TOPICS`], well formed or
/// not: what is there is about a person.
pub fn of_a_person(topic: &str) -> bool {
    topic
        .strip_prefix(PEOPLE_TOPICS)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Whether `topic`'s messages never leave the lamp: one of [`STAYS_ON_THE_LAMP`], a person's, or a part of what the lamp knows (contract 0.600).
pub fn stays_on_the_lamp(topic: &str) -> bool {
    STAYS_ON_THE_LAMP.contains(&topic) || of_a_person(topic) || crate::WorldPart::is_topic(topic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_persons_topic_is_their_id_and_reads_back() {
        for (id, topic) in [
            ("p-0123456789abcdef", "memory/people/p_0123456789abcdef"),
            (
                "p-0123456789abcdef-12",
                "memory/people/p_0123456789abcdef_12",
            ),
        ] {
            assert_eq!(person_topic(id).as_deref(), Some(topic));
            assert_eq!(person_of_topic(topic).as_deref(), Some(id));
        }
        for id in ["", "owner", "everyone", "Sam", "p-12", "p_0123456789abcdef"] {
            assert_eq!(person_topic(id), None, "{id}");
        }
        for topic in [
            "memory/people",
            "memory/people/",
            "memory/people/p-0123456789abcdef",
        ] {
            assert_eq!(person_of_topic(topic), None, "{topic}");
        }
    }

    #[test]
    fn all_there_is_about_a_person_stays_on_the_lamp() {
        for topic in [
            "memory/people",
            "memory/people/p_0123456789abcdef",
            "memory/people/not_an_id",
            "memory/people/p_0123456789abcdef/more",
            crate::HearingLine::TOPIC,
        ] {
            assert!(stays_on_the_lamp(topic), "{topic}");
        }
        for topic in ["memory/pages", "memory/peoples", "memory", "voice/state"] {
            assert!(!stays_on_the_lamp(topic), "{topic}");
        }
    }

    /// The lists hold whole names, so one asked by itself lets a person's topic by.
    #[test]
    fn nobody_asks_the_lists_themselves() {
        fn sources(of: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(of).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    sources(&path, found);
                } else if path.extension().is_some_and(|kind| kind == "rs") {
                    found.push(path);
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let mut files = Vec::new();
        for at in ["os/crates", "sdk/bridge/src"] {
            sources(&root.join(at), &mut files);
        }
        assert!(files.len() > 100, "{}", files.len());
        let mut asks = Vec::new();
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            let text: String = text.split_whitespace().collect();
            let count = ["STAYS_ON_THE_LAMP", "NEVER_READ"]
                .iter()
                .map(|list| text.matches(&format!("{list}.contains(")).count())
                .sum::<usize>();
            if count > 0 {
                let name = file.strip_prefix(&root).unwrap().display().to_string();
                asks.push((name.split("os/crates/").last().unwrap().to_owned(), count));
            }
        }
        asks.sort();
        let own = [("msgs/src/people_topics.rs", 1), ("skills/src/lib.rs", 1)];
        let own = own.map(|(file, count)| (file.to_owned(), count));
        assert_eq!(asks, own, "only the two functions ask a list");
    }
}
