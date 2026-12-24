//! `humans/doing_more` and `humans/posture` (#6543): what the person at the
//! desk was seen doing and how they sat, from pictures sent to be labelled.
use pai_bus::Kind;
use pai_msgs::{HumanDoingMore, HumanPosture, declaration_of, doing_topics, first_topics};
use std::time::Duration;

#[test]
fn doing_and_posture_are_kept_apart_from_the_first_topics() {
    for kept in [HumanPosture::declaration(), HumanDoingMore::declaration()] {
        assert_eq!(kept.kind, Kind::Latest);
        assert_eq!(kept.period_ms, Some(30_000));
        assert_eq!(kept.lifespan_ms, Some(90_000));
        assert_eq!(kept.version, 1);
    }
    assert_eq!(HumanPosture::LASTS, Duration::from_secs(90));
    assert_eq!(
        HumanPosture::declaration().type_name,
        "pai_msgs/HumanPosture"
    );
    assert_eq!(
        HumanDoingMore::declaration().type_name,
        "pai_msgs/HumanDoingMore"
    );
    let names: Vec<&str> = doing_topics().iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["humans/posture", "humans/doing_more"]);
    for (name, declared) in doing_topics() {
        assert_eq!(declaration_of(name), Some(declared), "{name}");
        assert!(
            !first_topics().iter().any(|(first, _)| *first == name),
            "{name}"
        );
    }
}
