//! How sensitive a microphone's sound card is set.
//!
//! A card that is set too high cuts the lamp's own voice off at the top, and
//! what is cut off no canceller can take away. The level is a fact of the
//! robot, in its `robot.toml`; whoever opens the microphone sets it before
//! each opening, so also after the card was unplugged.
use pai_robot_file::{CardLevel, RobotFile};
use std::io;

/// Sets `card` to `steps` of its own, and returns what it was. The card is
/// named by its own name, never by an alias: on another board an alias means
/// another card.
#[cfg(target_os = "linux")]
fn set_card(card: &str, steps: u16) -> io::Result<i64> {
    use alsa::mixer::{Mixer, Selem, SelemChannelId};
    let no = |why: String| io::Error::other(why);
    let steps = i64::from(steps);
    let mixer = Mixer::new(&format!("hw:{card}"), false)
        .map_err(|error| no(format!("no sound card {card}: {error}")))?;
    let mut levels = mixer
        .iter()
        .filter_map(Selem::new)
        .filter(Selem::has_capture_volume);
    let (Some(control), None) = (levels.next(), levels.next()) else {
        return Err(no(format!("{card} hasn't one level for its microphone")));
    };
    let (least, most) = control.get_capture_volume_range();
    if !(least..=most).contains(&steps) {
        return Err(no(format!(
            "{card} goes from {least} to {most}, not to {steps}"
        )));
    }
    let read = || control.get_capture_volume(SelemChannelId::FrontLeft);
    let failed = |error: alsa::Error| no(format!("{card}: {error}"));
    let was = read().map_err(failed)?;
    if was != steps {
        control.set_capture_volume_all(steps).map_err(failed)?;
        let now = read().map_err(failed)?;
        if now != steps {
            return Err(no(format!("{card} stays at {now}")));
        }
    }
    Ok(was)
}

/// Off Linux there is no card.
#[cfg(not(target_os = "linux"))]
fn set_card(card: &str, _steps: u16) -> io::Result<i64> {
    Err(io::Error::other(format!("{card} needs the lamp's Linux")))
}

/// One microphone's level. A level that can't be set stops nothing: the robot
/// hears as it did, and the journal says why, once.
pub struct Level {
    /// The card and its steps. None: the card is left as it is.
    of: Option<CardLevel>,
    set: fn(&str, u16) -> io::Result<i64>,
    said: Option<String>,
}

impl Level {
    pub fn new(of: Option<CardLevel>) -> Self {
        Self {
            of,
            set: set_card,
            said: None,
        }
    }

    /// The installed robot's, as `of` finds it in its file. A file that can't be read is an error for whoever needs it,
    /// not for this: the card is left as it is.
    pub fn installed(of: impl FnOnce(RobotFile) -> Option<CardLevel>) -> Self {
        Self::new(RobotFile::installed().ok().flatten().and_then(of))
    }

    /// Before the microphone is opened. What the journal should say, if it is new.
    pub fn set(&mut self) -> Option<String> {
        let CardLevel { card, steps } = self.of.as_ref()?;
        let says = match (self.set)(card, *steps) {
            Ok(was) if was == i64::from(*steps) => return None,
            Ok(was) => format!("the level of {card} is {steps} now, it was {was}"),
            Err(error) => format!("the microphone's level stays as it is: {error}"),
        };
        (self.said.as_ref() != Some(&says)).then(|| self.said.insert(says).clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering};

    fn level(set: fn(&str, u16) -> io::Result<i64>) -> Level {
        Level {
            set,
            ..Level::new(Some(CardLevel {
                card: "mic".into(),
                steps: 110,
            }))
        }
    }

    #[test]
    fn it_is_set_before_every_opening_and_said_when_it_changed() {
        static CARD: AtomicI64 = AtomicI64::new(140);
        let mut level = level(|_, to| Ok(CARD.swap(to.into(), Ordering::Relaxed)));
        let says = level.set().unwrap();
        assert_eq!(says, "the level of mic is 110 now, it was 140");
        assert_eq!(level.set(), None, "it stands");
        // Pulled out and put back in, a card may begin where it likes.
        CARD.store(147, Ordering::Relaxed);
        assert!(level.set().is_some());
        assert_eq!(CARD.load(Ordering::Relaxed), 110);
    }

    #[test]
    fn a_failure_is_said_once_and_no_level_touches_nothing() {
        let mut level = level(|_, _| Err(io::Error::other("gone")));
        assert!(level.set().unwrap().ends_with("gone"));
        assert_eq!(level.set(), None);
        assert_eq!(Level::new(None).set(), None);
    }

    #[test]
    fn a_card_that_isnt_there_is_an_error_and_nothing_else() {
        let mut level = Level::new(Some(CardLevel {
            card: "no_such_card_here".into(),
            steps: 110,
        }));
        assert!(level.set().is_some());
    }
}
