//! A warning is said as loud as the lamp may ever be, whatever volume was set (#13006, 28 Dec): somebody in the next talk has to
//! hear it, and nobody can know from here how loud it comes to them. That is how loud those words are, and no change of the
//! volume.
//!
//! The speaker has one control for all that sounds, so it is raised for the time of those words, beneath whatever reads or
//! changes the volume: all of that is told the person's own level meanwhile, and what they change meanwhile holds after the
//! words. A mute is stronger: a muted speaker isn't raised, and one muted in the middle of a warning is silent at once.
//!
//! A program that dies while it is raised leaves the control where it is, so the person's level is noted first and put back
//! at the next start. A cut of the power needs no note: the image sets the control back to what it stored itself.
use crate::sound::Mixer;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// The person's level while the speaker is raised, in the folder of what is kept.
const NOTE: &str = "volume-under-a-warning";

/// The speaker's control, for the volume and for a warning: both have the same one.
pub struct Loud<M>(Arc<Mutex<Control<M>>>);

struct Control<M> {
    mixer: M,
    /// The loudest the lamp may be.
    most: u8,
    note: Option<PathBuf>,
    /// While it is raised: the level everybody is told, and the one to put back.
    own: Option<(u8, u8)>,
    /// What was written last. A control may read a point under that, and each warning would leave it one point quieter.
    wrote: Option<u8>,
}

impl<M> Clone for Loud<M> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<M: Mixer> Loud<M> {
    /// `kept`: where the person's level is noted. A robot that keeps nothing isn't raised, as nothing would put it back.
    /// One left raised is so until [`Loud::over`].
    pub fn new(mixer: M, most: u8, kept: Option<&Path>) -> Self {
        let note = kept.map(|folder| folder.join(NOTE));
        let left = note.as_deref().and_then(|note| {
            let text = fs::read_to_string(note).ok()?;
            crate::kept_volume::parse(&text)
        });
        Self(Arc::new(Mutex::new(Control {
            mixer,
            most,
            note,
            own: left.map(|own| (own, own)),
            wrote: None,
        })))
    }

    fn control(&self) -> MutexGuard<'_, Control<M>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A warning begins.
    pub fn warns(&self) -> io::Result<()> {
        let mut control = self.control();
        if control.own.is_some() {
            return Ok(());
        }
        let now = control.mixer.get()?;
        let Some(note) = control.note.clone() else {
            return Ok(());
        };
        if now == 0 || now >= control.most {
            return Ok(());
        }
        let wrote = control.wrote.filter(|wrote| wrote.abs_diff(now) <= 1);
        let back = wrote.unwrap_or(now);
        fs::write(note, format!("{back}\n"))?;
        control.own = Some((now, back));
        let most = control.most;
        control.mixer.set(most)
    }

    /// It is over: the person's level is back. After an error it is still to be put back.
    pub fn over(&self) -> io::Result<()> {
        let mut control = self.control();
        let Some((_, back)) = control.own else {
            return Ok(());
        };
        control.mixer.set(back)?;
        control.wrote = Some(back);
        control.put_back()
    }
}

impl<M: Mixer> Control<M> {
    fn put_back(&mut self) -> io::Result<()> {
        self.own = None;
        match self.note.as_deref().map(fs::remove_file) {
            Some(Err(error)) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

impl<M: Mixer> Mixer for Loud<M> {
    fn get(&mut self) -> io::Result<u8> {
        let mut control = self.control();
        match control.own {
            Some((told, _)) => Ok(told),
            None => control.mixer.get(),
        }
    }

    fn set(&mut self, level: u8) -> io::Result<()> {
        let mut control = self.control();
        if control.own.is_some() && level > 0 {
            if let Some(note) = &control.note {
                fs::write(note, format!("{level}\n"))?;
            }
            control.own = Some((level, level));
            return Ok(());
        }
        control.mixer.set(level)?;
        control.wrote = Some(level);
        control.put_back()
    }

    fn diagnostic_get(&mut self) -> io::Result<u8> {
        let mut control = self.control();
        match control.own {
            Some((told, _)) => Ok(told),
            None => control.mixer.diagnostic_get(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::Volume;

    /// The control itself, which outlives a program.
    #[derive(Clone)]
    struct Speaker(Arc<Mutex<u8>>);
    impl Mixer for Speaker {
        fn get(&mut self) -> io::Result<u8> {
            Ok(*self.0.lock().unwrap())
        }
        fn set(&mut self, level: u8) -> io::Result<()> {
            *self.0.lock().unwrap() = level;
            Ok(())
        }
    }

    fn at(level: u8) -> (Speaker, impl Fn() -> u8) {
        let real = Arc::new(Mutex::new(level));
        (Speaker(Arc::clone(&real)), move || *real.lock().unwrap())
    }

    #[test]
    fn a_warning_is_as_loud_as_the_lamp_may_be_and_nobody_is_told_of_another_volume() {
        let folder = tempfile::tempdir().unwrap();
        let (speaker, real) = at(30);
        let loud = Loud::new(speaker, 100, Some(folder.path()));
        let mut volume = Volume::new(loud.clone(), 100);
        // The night's limit doesn't hold it either.
        volume.set_limit(Some(20)).unwrap();
        loud.warns().unwrap();
        loud.warns().unwrap();
        assert_eq!(real(), 100);
        assert_eq!(volume.level().unwrap().raw, 20);
        loud.over().unwrap();
        loud.over().unwrap();
        assert_eq!(real(), 20);
        volume.set_limit(None).unwrap();
        assert_eq!(real(), 30, "the day's own");
    }

    #[test]
    fn what_a_person_asks_for_meanwhile_holds_after_it_and_a_mute_at_once() {
        let folder = tempfile::tempdir().unwrap();
        let (speaker, real) = at(50);
        let loud = Loud::new(speaker, 100, Some(folder.path()));
        let mut volume = Volume::new(loud.clone(), 100);
        loud.warns().unwrap();
        assert_eq!(volume.to_share(30).unwrap().raw, 30);
        assert_eq!(real(), 100, "the warning goes on");
        loud.over().unwrap();
        assert_eq!(real(), 30);
        loud.warns().unwrap();
        assert_eq!(volume.to_share(0).unwrap().raw, 0);
        assert_eq!(real(), 0);
        loud.over().unwrap();
        assert_eq!(real(), 0, "still muted");
        loud.warns().unwrap();
        assert_eq!(real(), 0, "never through a mute");
    }

    /// The program dies in the middle of a warning, or the plug goes.
    #[test]
    fn the_persons_level_is_back_at_the_next_start() {
        let folder = tempfile::tempdir().unwrap();
        let (speaker, real) = at(35);
        Loud::new(speaker.clone(), 100, Some(folder.path()))
            .warns()
            .unwrap();
        assert_eq!(real(), 100);
        let loud = Loud::new(speaker.clone(), 100, Some(folder.path()));
        assert_eq!(Volume::new(loud.clone(), 100).level().unwrap().raw, 35);
        loud.over().unwrap();
        assert_eq!(real(), 35);
        // Nothing is left of it for the start after that.
        *speaker.0.lock().unwrap() = 60;
        let loud = Loud::new(speaker, 100, Some(folder.path()));
        loud.over().unwrap();
        assert_eq!(real(), 60);
    }

    /// A control that reads a point under what it was told loses none by each warning.
    #[test]
    fn many_warnings_leave_the_level_where_it_was() {
        struct Under(u8);
        impl Mixer for Under {
            fn get(&mut self) -> io::Result<u8> {
                Ok(self.0)
            }
            fn set(&mut self, level: u8) -> io::Result<()> {
                self.0 = level - 1;
                Ok(())
            }
        }
        let folder = tempfile::tempdir().unwrap();
        let mut loud = Loud::new(Under(50), 100, Some(folder.path()));
        for _ in 0..9 {
            loud.warns().unwrap();
            loud.over().unwrap();
        }
        assert_eq!(loud.get().unwrap(), 49);
    }

    #[test]
    fn a_robot_that_keeps_nothing_is_not_raised() {
        let (speaker, real) = at(35);
        Loud::new(speaker, 100, None).warns().unwrap();
        assert_eq!(real(), 35);
    }
}
