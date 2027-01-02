use super::*;
use learner::{EVERY_US, due};

#[test]
fn only_a_fresh_closed_conversation_lets_learning_begin() {
    let between = BetweenTalks::default();
    let life = WorldState::LASTS.as_micros() as u64;
    assert!(!due(0, &between, None), "nothing from the world yet");
    between.update(1, Some(false));
    assert!(due(1, &between, None));
    between.update(2, Some(true));
    assert!(!due(2, &between, None), "a talk opened");
    between.update(3, Some(false));
    assert!(due(3, &between, None), "the talk ended");
    assert!(!due(3 + life, &between, None), "the world stopped");
    between.update(4 + life, Some(false));
    assert!(due(4 + life, &between, None), "the world came back");
    between.update(5 + life, None);
    assert!(!due(5 + life, &between, None), "unreadable picture");
}

#[test]
fn a_talk_takes_precedence_even_when_the_next_round_is_due() {
    let between = BetweenTalks::default();
    let tried = Some(1);
    between.update(EVERY_US, Some(false));
    assert!(!due(EVERY_US, &between, tried), "too soon");
    between.update(EVERY_US + 1, Some(true));
    assert!(!due(EVERY_US + 1, &between, tried));
    between.update(EVERY_US + 2, Some(false));
    assert!(due(EVERY_US + 2, &between, tried));
}
