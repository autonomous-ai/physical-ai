//! Level 21: the old voice taken off, in two steps. When a build with the
//! new voice is kept, the old one loses its links and keeps its files. They
//! go at a later boot, and only after the same private question has passed
//! again for the build the lamp then runs.
use super::{Manifest, question};
use crate::records::{OldVoice, State};
use std::{fs, io, path::Path, time::Duration};

/// Opens `/opt/pai` to the updater where neither its own unit nor the move's
/// drop-in does. Written at the first step, so it holds by the later boot.
const DROP_IN: &str = "lamp-update.service.d/91-old-voice.conf";
const GRANT: &str = "[Service]\nReadWritePaths=-/opt/pai -/var/lib/pai-gate -/var/lib/pai/voice/mute -/var/lib/pai-policy\n";
/// A delete the person asked for and the account hasn't had yet.
const FORGET: &str = "/var/lib/pai/voice/history-forget.json";

/// A unit of the former build that the new one no longer carries.
pub(super) type Former = (&'static str, &'static [&'static str]);

pub(super) fn carries(manifest: &Manifest, unit: &str) -> bool {
    manifest.units.iter().any(|u| u.unit == unit)
}

pub(super) fn gone(done: io::Result<()>) -> io::Result<()> {
    match done {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

impl super::Run<'_, '_> {
    /// Where a unit's links are: those its own file asks for.
    fn links_of(&self, unit: &str) -> Vec<String> {
        let path = format!("{}/{unit}", crate::added::UNITS);
        fs::read_to_string(self.config.on(&path))
            .ok()
            .and_then(|text| crate::added::wants(unit, &text).ok())
            .unwrap_or_default()
    }

    pub(super) fn old_voice_links(&self) -> Vec<String> {
        self.links_of(question::FORMER)
    }

    /// What is on the lamp, was the product's, and `manifest` no longer
    /// carries. A unit no build ever brought is not among them.
    fn former_units(&self, manifest: &Manifest) -> Vec<Former> {
        crate::install::RETIRED
            .iter()
            .filter(|(unit, _)| {
                let path = format!("{}/{unit}", crate::added::UNITS);
                !carries(manifest, unit) && self.config.on(&path).is_file()
            })
            .copied()
            .collect()
    }

    /// The links the former units have now, each with its unit.
    pub(super) fn former_links(&self, manifest: &Manifest) -> Vec<(String, String)> {
        let mut links = Vec::new();
        for (unit, _) in self.former_units(manifest) {
            for link in self.links_of(unit) {
                if self.config.on(&link).symlink_metadata().is_ok() {
                    links.push((unit.to_owned(), link));
                }
            }
        }
        links
    }

    pub(super) fn open_to_updater(&self) -> io::Result<()> {
        let drop_in = self
            .config
            .on(&format!("{}/{DROP_IN}", crate::added::UNITS));
        drop_in.parent().map_or(Ok(()), fs::create_dir_all)?;
        fs::write(drop_in, GRANT)
    }

    /// What the switch to the new voice owes, saved with the switch itself.
    /// Nothing on the lamp changes here: the switch can still be put back.
    pub(super) fn old_voice_owed(&mut self, state: &mut State, manifest: &Manifest) {
        let voice = format!("{}/{}", crate::added::UNITS, question::FORMER);
        let voice = self.config.on(&voice).exists();
        let none = self.former_units(manifest).is_empty();
        if !voice && none {
            return;
        }
        if !question::needed(manifest) {
            self.say("the old voice stays: this build carries no new voice; nothing is taken off");
            return;
        }
        if carries(manifest, question::FORMER) {
            self.say("the old voice stays: this build carries it; nothing is taken off");
            return;
        }
        // The new voice answered this very switch, or nothing is switched off.
        if none || (voice && self.former_voice.is_none()) {
            return;
        }
        let Some(boot) = crate::own::boot_id(&self.config.root) else {
            self.say("the old voice stays: this boot cannot be told from a later one");
            return;
        };
        state.old_voice = Some(OldVoice {
            sequence: manifest.sequence,
            boot,
        });
    }

    /// The first step, once the switch is kept: no more links, every file
    /// stays. Can be run again, as a later round does.
    pub(super) fn old_voice_off(&mut self, state: &State) {
        let (Some(_), Some(manifest)) = (&state.old_voice, self.seen.clone()) else {
            return;
        };
        let links = self.former_links(&manifest);
        if links.is_empty() {
            return;
        }
        // What the state says is not enough: a switch cut as it was kept is
        // put back with the state already naming its build.
        let there = question::PARTS.iter().all(|part| {
            let unit = format!("{}/pai-{part}.service", crate::added::UNITS);
            self.config.on(&unit).is_file()
        });
        if let Err(why) = self.check_voice(false, 0) {
            self.say(&format!("the old voice stays: {why}"));
            return;
        }
        if !there {
            self.say("the old voice stays: the new voice's units are not all here");
            return;
        }
        // Stopped first: nothing here yields to the new build by itself, and
        // a cut between leaves the links, so it is tried again. The voice
        // has yielded already.
        for (unit, _) in &links {
            if unit != question::FORMER
                && let Err(why) = self.world.systemd.stop(unit)
            {
                self.say(&format!("the old voice stays: {why}"));
                return;
            }
        }
        let off = self.open_to_updater().and_then(|()| {
            links
                .iter()
                .try_for_each(|(_, link)| gone(fs::remove_file(self.config.on(link))))
        });
        if let Err(error) = off {
            self.say(&format!("the old voice stays: {error}"));
            return;
        }
        if let Err(why) = self.world.systemd.reload() {
            self.say(&format!(
                "the old voice's links are gone, not yet read: {why}"
            ));
        }
        self.say("the old voice is switched off; its files stay until a later boot");
    }

    /// The second step, at a round with nothing to switch. Anything missing
    /// or doubtful leaves every file and is tried again.
    pub(super) fn retire_old_voice(&mut self, state: &mut State) {
        let (Some(off), Some(manifest)) = (state.old_voice.clone(), self.seen.clone()) else {
            return;
        };
        let kept = state.installed.as_ref().is_some_and(|installed| {
            installed.sequence == manifest.sequence && installed.commit == manifest.commit
        });
        if !kept || !question::needed(&manifest) || carries(&manifest, question::FORMER) {
            return;
        }
        // A switch cut short after it was kept still has the links.
        self.old_voice_off(state);
        if let Err(why) = self.may_retire(&off, &manifest) {
            self.say(&format!("the old voice's files stay: {why}"));
            return;
        }
        if let Err(error) = self.remove_old_voice(&manifest) {
            self.say(&format!("the old voice is not wholly removed: {error}"));
            return;
        }
        state.old_voice = None;
        match self.records.save_state(state) {
            Ok(()) => self.say("the old voice is removed"),
            Err(error) => self.say(&format!("the state cannot be written: {error}")),
        }
    }

    fn may_retire(&mut self, off: &OldVoice, manifest: &Manifest) -> Result<(), String> {
        if !matches!(self.records.way_back(), Ok(None)) {
            return Err("the new voice has not answered after a restart".into());
        }
        let boot = crate::own::boot_id(&self.config.root).ok_or("this boot is not known")?;
        if boot == off.boot {
            return Err("waiting for a later boot".into());
        }
        match fs::read(self.config.on(FORGET)) {
            Ok(bytes) if bytes.trim_ascii().is_empty() => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            _ => return Err("a delete the person asked for has not been sent".into()),
        }
        let programs = question::folders(self.config, manifest, &[])?;
        // Reports of this boot, each still inside its own lifetime.
        self.check_voice(false, 0)?;
        let mut quiet = {
            let ears = &mut *self.world.ears;
            let clock = self.world.clock;
            let gate = &mut self.quiet;
            move || {
                use crate::quiet::Heard;
                let mut free = true;
                for heard in ears.listen(Duration::ZERO) {
                    gate.hear(heard, clock.now_ms());
                    if matches!(heard, Heard::Speech)
                        || matches!(heard, Heard::State(state) if state != pai_msgs::Voice::Resting)
                    {
                        free = false;
                    }
                }
                free
            }
        };
        self.world
            .systemd
            .private_voice(&programs, manifest.sequence, &mut quiet)?;
        self.wait_quiet(self.quiet_needed(), self.config.quiet_wait, false, false)
            .map_err(|why| format!("the room is busy: {why}"))?;
        self.check_voice(false, 0)?;
        if question::folders(self.config, manifest, &[])? != programs {
            return Err("the build changed while it was asked".into());
        }
        Ok(())
    }

    /// Every step can be run again; a unit's file, which says work is owed,
    /// goes last.
    fn remove_old_voice(&mut self, manifest: &Manifest) -> Result<(), String> {
        let file = |path: &Path| gone(fs::remove_file(path)).map_err(|e| e.to_string());
        let tree = |path: &Path| gone(fs::remove_dir_all(path)).map_err(|e| e.to_string());
        for (unit, folders) in self.former_units(manifest) {
            self.world.systemd.stop(unit)?;
            let path = format!("{}/{unit}", crate::added::UNITS);
            for link in self.links_of(unit) {
                file(&self.config.on(&link))?;
            }
            tree(&self.config.on(&format!("{path}.d")))?;
            for folder in folders {
                tree(&self.config.on(folder))?;
            }
            file(&self.config.on(&path))?;
        }
        self.world.systemd.reload()
    }
}
