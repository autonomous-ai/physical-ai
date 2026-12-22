//! What the stream learned, back into it (the Dec 22 build, piece 15): `pai-learn` keeps each
//! step's learning answer on `learn/lessons`, beside the act before the step and what the
//! person did after it. The stream is told each lesson once, in the next moment, as the
//! lamp's own news (it starts no step), and once more when the person's answer to its act
//! comes after the lesson did.
use pai_msgs::{LearnLessons, Lesson, NoteWhat, Went};
use std::collections::VecDeque;

/// `learn/lessons`' reader. On Linux, from `pai-learn.service` alone
/// (`LearnLessons::WRITERS`, the kernel's name for the sender; on the virtual lamp, pai-sim's
/// table): a lesson goes into the model's context, so nobody else may write one.
#[cfg(target_os = "linux")]
pub fn reader(bus: &pai_bus::Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_from(
        LearnLessons::TOPIC,
        name,
        LearnLessons::TYPE,
        LearnLessons::WRITERS,
    )
}

/// Off Linux the kernel names no sender, so a writer list would take nothing on a developer's
/// machine: the lessons are read typed, as `memory/forgot` is (`day::forgets`). A lamp is Linux.
#[cfg(not(target_os = "linux"))]
pub fn reader(bus: &pai_bus::Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(LearnLessons::TOPIC, name, LearnLessons::TYPE)
}

/// The most lessons remembered as told: twice what `learn/lessons` keeps.
const TOLD_MOST: usize = LearnLessons::MOST * 2;

/// The lessons already told, by step, with whether their note was.
#[derive(Debug, Default)]
pub struct Lessons {
    told: VecDeque<(String, bool)>,
}

fn went(went: Went) -> &'static str {
    match went {
        Went::Did => "done",
        Went::Dropped => "dropped",
        Went::Failed => "failed",
        Went::Cut => "cut",
    }
}

fn answered(note: NoteWhat) -> &'static str {
    match note {
        NoteWhat::CutIn => "the person cut in",
        NoteWhat::Left => "the person left",
        NoteWhat::Repeated => "the person asked again",
        NoteWhat::Corrected => "the person corrected it",
        NoteWhat::Thanked => "the person thanked it",
        NoteWhat::WentOn => "the person went on",
    }
}

/// A lesson as the moment tells it.
pub fn lesson_told(lesson: &Lesson) -> String {
    let mut about = Vec::new();
    if let Some(act) = &lesson.act {
        about.push(match lesson.went {
            Some(how) => format!("after {act}, {}", went(how)),
            None => format!("after {act}"),
        });
    }
    if let Some(note) = lesson.note {
        about.push(answered(note).to_string());
    }
    if about.is_empty() {
        format!("learned: {}", lesson.learned)
    } else {
        format!("learned ({}): {}", about.join("; "), lesson.learned)
    }
}

impl Lessons {
    pub fn new() -> Self {
        Self::default()
    }

    /// What is news in `kept`: each lesson not told yet, and the note of one told before its
    /// note came. Oldest first.
    pub fn news(&mut self, kept: &LearnLessons) -> Vec<String> {
        let mut news = Vec::new();
        for lesson in &kept.lessons {
            match self.told.iter_mut().find(|(step, _)| *step == lesson.step) {
                None => {
                    news.push(lesson_told(lesson));
                    if self.told.len() == TOLD_MOST {
                        self.told.pop_front();
                    }
                    self.told
                        .push_back((lesson.step.clone(), lesson.note.is_some()));
                }
                Some((_, noted)) if !*noted => {
                    if let (Some(act), Some(note)) = (&lesson.act, lesson.note) {
                        news.push(format!("after {act}: {}", answered(note)));
                        *noted = true;
                    }
                }
                Some(_) => {}
            }
        }
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lesson(step: &str, note: Option<NoteWhat>) -> Lesson {
        Lesson {
            step: step.into(),
            at_us: 1,
            after: Some("say-1".into()),
            act: Some("say".into()),
            went: Some(Went::Cut),
            note,
            learned: "keep answers short".into(),
        }
    }

    fn kept(lessons: Vec<Lesson>) -> LearnLessons {
        LearnLessons {
            seq: 1,
            at_us: 1,
            lessons,
        }
    }

    #[test]
    fn each_lesson_is_told_once_and_its_late_note_once_more() {
        let mut lessons = Lessons::new();
        assert_eq!(
            lessons.news(&kept(vec![lesson("s1", None)])),
            ["learned (after say, cut): keep answers short"]
        );
        // Said again each period: nothing new.
        assert!(lessons.news(&kept(vec![lesson("s1", None)])).is_empty());
        // Its note came after the step.
        assert_eq!(
            lessons.news(&kept(vec![lesson("s1", Some(NoteWhat::CutIn))])),
            ["after say: the person cut in"]
        );
        assert!(
            lessons
                .news(&kept(vec![lesson("s1", Some(NoteWhat::CutIn))]))
                .is_empty()
        );
        // A new one with its note already there is told whole.
        assert_eq!(
            lessons.news(&kept(vec![
                lesson("s1", Some(NoteWhat::CutIn)),
                lesson("s2", Some(NoteWhat::WentOn))
            ])),
            ["learned (after say, cut; the person went on): keep answers short"]
        );
    }

    #[test]
    fn a_lesson_with_no_act_before_it_is_told_alone() {
        let alone = Lesson {
            after: None,
            act: None,
            went: None,
            note: None,
            ..lesson("s1", None)
        };
        assert_eq!(lesson_told(&alone), "learned: keep answers short");
    }
}
