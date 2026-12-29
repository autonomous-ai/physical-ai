//! Level 21: the way back to the old voice, kept past the switch. The switch
//! is judged once more after a boot: a new voice that does not stay up then is
//! put back with the whole former build, by the put-back a failed switch uses.
//! Also here: what a person's mute needs as the voice changes hands, and the
//! drop-in by which the old voice yields to the new one.
use super::{Before, Manifest, Outcome, Watch, question};
use crate::records::{self, State, WayBack};
use std::{collections::BTreeMap, fs, io, path::PathBuf, time::Duration};

/// The old voice does not start while the new one is enabled.
const YIELD: &str = "pai-voice.service.d/90-yield.conf";
const YIELD_TEXT: &str =
    "[Unit]\nConditionPathExists=!/etc/systemd/system/pai.target.wants/pai-speak.service\n";
const GATE: &str = "/var/lib/pai-gate/mute.json";
const CARRIED: &str = "/var/lib/pai-gate/carried-over";
const VOICE_MUTE: &str = "/var/lib/pai/voice/mute/record.json";
const GUARD: &str = "/var/lib/pai/voice/mute/record.json.restart-guard";
const DEAD: &str = "the new voice did not come up after a restart";
/// The question's steps that go to the speech and language services too.
const LATER: [&str; 4] = ["hearing", "reply", "playback", "verification"];

/// The new voice after a boot.
enum Judged {
    /// It came up and answered.
    Answers,
    /// Not up, twice, freshly started in between.
    NotUp,
    /// Up, and the question fails at a later step: asked again each round.
    FailsLater(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Mute {
    Open,
    Asleep,
    Muted,
}

/// What a mute record says; one that cannot be read is a mute.
fn said(value: Option<&serde_json::Value>) -> Mute {
    let Some(value) = value else {
        return Mute::Muted;
    };
    match value["muted"].as_bool() {
        Some(false) => Mute::Open,
        Some(true)
            if (value["sleep"] == true && value["control"] != true)
                || value["reason"] == "sleep" =>
        {
            Mute::Asleep
        }
        _ => Mute::Muted,
    }
}

impl super::Run<'_, '_> {
    fn mute_record(&self, path: &str) -> Option<Option<serde_json::Value>> {
        match fs::read(self.config.on(path)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            read => Some(read.ok().and_then(|b| serde_json::from_slice(&b).ok())),
        }
    }

    /// The stronger of the gate's mute and the old voice's, written into the
    /// old voice's record, which the gate reads again once its mark is gone.
    /// At a put-back the gate's own record goes too: an old one would shut a
    /// lamp a person has opened since. In this order, so that a cut anywhere
    /// leaves the stronger of the two.
    pub(super) fn carry_mute(&mut self, putting_back: bool) -> Result<(), String> {
        let gate = self.mute_record(GATE);
        let marked = self.config.on(CARRIED).symlink_metadata().is_ok();
        if gate.is_none() && !marked {
            return Ok(());
        }
        let fail =
            |what: &str, error: io::Error| format!("the mute cannot be carried: {what}: {error}");
        let gate = gate.map_or(Mute::Open, |value| said(value.as_ref()));
        let stored = self.mute_record(VOICE_MUTE);
        let value = stored.as_ref().and_then(Option::as_ref);
        // The old voice's restart guard is not a person's mute.
        let guard = value.is_some_and(|value| {
            value["reason"].is_null()
                && fs::read_to_string(self.config.on(GUARD)).is_ok_and(|marker| {
                    let mut lines = marker.lines();
                    lines.next() == value["clock_id"].as_str()
                        && lines.next().and_then(|at| at.parse().ok())
                            == value["through_us"].as_u64()
                })
        });
        let voice = match &stored {
            None => Mute::Open,
            Some(_) if guard => Mute::Open,
            Some(value) => said(value.as_ref()),
        };
        if gate > voice {
            // Of this boot: the old voice ends a mute of an earlier one.
            let boot = crate::own::boot_id(&self.config.root).ok_or("this boot is not known")?;
            let through = value
                .filter(|value| value["clock_id"].as_str() == Some(&boot))
                .and_then(|value| value["through_us"].as_u64())
                .unwrap_or(0);
            let mut record = serde_json::json!({
                "version": 1, "clock_id": boot, "muted": true, "through_us": through,
            });
            if gate == Mute::Asleep {
                record["reason"] = "sleep".into();
            }
            let path = self.config.on(VOICE_MUTE);
            path.parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| records::write_whole(&path, record.to_string().as_bytes(), 0o600))
                .map_err(|e| fail("the voice's record", e))?;
            super::retire::gone(fs::remove_file(self.config.on(GUARD)))
                .map_err(|e| fail("the guard's mark", e))?;
        }
        for path in [Some(CARRIED), putting_back.then_some(GATE)]
            .into_iter()
            .flatten()
        {
            let path = self.config.on(path);
            super::retire::gone(fs::remove_file(&path))
                .and_then(|()| {
                    path.parent()
                        .map_or(Ok(()), |dir| fs::File::open(dir)?.sync_all())
                })
                .map_err(|e| fail("the gate's record", e))?;
        }
        Ok(())
    }

    fn yield_drop_in(&self) -> PathBuf {
        self.config.on(&format!("{}/{YIELD}", crate::added::UNITS))
    }

    /// Before a new unit is written in a switch that takes over from the old
    /// voice.
    pub(super) fn before_new_voice(&mut self) -> Result<(), String> {
        let carries = self
            .seen
            .as_ref()
            .is_some_and(|seen| super::retire::carries(seen, question::FORMER));
        let drop_in = self.yield_drop_in();
        if carries {
            return super::retire::gone(fs::remove_file(drop_in)).map_err(|e| e.to_string());
        }
        self.open_to_updater()
            .and_then(|()| drop_in.parent().map_or(Ok(()), fs::create_dir_all))
            .and_then(|()| fs::write(&drop_in, YIELD_TEXT))
            .map_err(|error| format!("the old voice cannot be told to yield: {error}"))?;
        if self.config.on(GATE).exists() || self.config.on(CARRIED).exists() {
            // Stopped, so that neither writes its record behind the carry.
            self.world.systemd.stop(question::FORMER)?;
            self.world.systemd.stop("pai-gate.service")?;
            self.carry_mute(false)?;
        }
        Ok(())
    }

    /// Before the old voice is started again by a put-back.
    pub(super) fn before_old_voice(&mut self) -> Result<(), String> {
        super::retire::gone(fs::remove_file(self.yield_drop_in()))
            .map_err(|error| format!("the old voice cannot be let start: {error}"))?;
        self.carry_mute(true)?;
        // The links went after the switch was kept.
        let links = self
            .records
            .way_back()
            .ok()
            .flatten()
            .map(|way| way.links)
            .unwrap_or_default();
        for (unit, link) in &links {
            let path = self.config.on(link);
            if path.symlink_metadata().is_ok() {
                continue;
            }
            path.parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| {
                    std::os::unix::fs::symlink(format!("{}/{unit}", crate::added::UNITS), &path)
                })
                .map_err(|error| format!("{link} cannot be made: {error}"))?;
        }
        self.world.systemd.reload()?;
        // Those stopped at the switch; the voice is started by the put-back.
        for (unit, _) in &links {
            if unit != question::FORMER {
                self.world.systemd.restart(unit)?;
            }
        }
        Ok(())
    }

    /// As the switch is kept: the journal, before it goes, with what the
    /// state said before the switch.
    pub(super) fn keep_way_back(
        &mut self,
        before: &State,
        state: &State,
        manifest: &Manifest,
    ) -> Result<(), String> {
        let Some(off) = &state.old_voice else {
            return Ok(());
        };
        // Only a switch from the old voice itself, whose links go after it.
        let from_the_old_voice = self
            .old_voice_links()
            .iter()
            .any(|link| self.config.on(link).symlink_metadata().is_ok());
        if off.sequence != manifest.sequence || !from_the_old_voice {
            return Ok(());
        }
        let journal = self
            .records
            .journal()
            .map_err(|error| format!("the journal cannot be read: {error}"))?
            .ok_or("there is no journal")?;
        let programs = question::folders(self.config, manifest, &[])?
            .into_iter()
            .map(|(part, path)| (part.to_owned(), path.to_string_lossy().into_owned()))
            .collect();
        self.records
            .keep_way_back(&WayBack {
                journal,
                boot: off.boot.clone(),
                installed: before.installed.clone(),
                previous: before.previous.clone(),
                models: before.models.clone(),
                models_before: before.models_before.clone(),
                settings: before.settings.clone(),
                programs,
                links: self.former_links(manifest),
            })
            .map_err(|error| format!("the way back cannot be kept: {error}"))
    }

    /// In a round that has reached the feed, so that a lamp with no internet
    /// is judged on nothing. `newer`: the round has a build to switch to,
    /// which waits while the way back is kept.
    pub(super) fn settle_way_back(&mut self, newer: bool) -> Option<Outcome> {
        let way = match self.records.way_back() {
            Ok(way) => way?,
            // The new voice stays: nothing is put back half.
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                let line = match self.records.set_way_back_aside() {
                    Ok(aside) => format!(
                        "the way back to the old voice could not be read ({error}): kept as {}, and the new voice stays",
                        aside.display()
                    ),
                    Err(aside) => {
                        format!("the way back to the old voice cannot be set aside: {aside}")
                    }
                };
                self.say(&line);
                self.records.log("way-back-set-aside", &line);
                return None;
            }
            Err(error) => {
                self.say(&format!(
                    "the way back to the old voice cannot be read: {error}"
                ));
                return None;
            }
        };
        if !self.config.apply {
            return None;
        }
        let waits = || {
            newer.then(|| {
                Outcome::NotQuiet(
                    "a newer build waits until the new voice has answered after a restart".into(),
                )
            })
        };
        let boot = crate::own::boot_id(&self.config.root);
        if boot.is_none_or(|boot| boot == way.boot)
            || crate::reset_hold::hold(self.config, self.forced()).is_some()
        {
            return waits();
        }
        match self.new_voice_after_boot(&way) {
            Ok(Judged::Answers) => {
                if let Err(error) = self.records.clear_way_back() {
                    self.say(&format!("the way back cannot be let go: {error}"));
                    return waits();
                }
                self.say("the new voice answered after a restart");
                None
            }
            // A newer build may be the mend: it does not wait. Its switch
            // ends this way back, as it writes over what this one needs.
            Ok(Judged::FailsLater(why)) => {
                self.say(&format!("the new voice has not answered yet: {why}"));
                None
            }
            Ok(Judged::NotUp) => {
                let mut journal = way.journal.clone();
                journal.refusing = Some(DEAD.into());
                match self.records.save_journal(&journal) {
                    Ok(()) => Some(self.recover(journal)),
                    Err(error) => Some(Outcome::Failed(format!(
                        "the journal cannot be written: {error}"
                    ))),
                }
            }
            Err(why) => {
                self.say(&format!("the new voice is not judged yet: {why}"));
                waits()
            }
        }
    }

    /// Before a switch writes anything: the way back kept from an earlier one
    /// ends here, the units' former texts and programs being written over.
    pub(super) fn end_way_back(&mut self, build: u64) -> Result<(), String> {
        let way = self.records.way_back().map_err(|error| error.to_string())?;
        if way.is_some_and(|way| way.journal.build.sequence != build) {
            self.records
                .clear_way_back()
                .map_err(|error| format!("the way back cannot be let go: {error}"))?;
            self.say("the way back to the old voice ends with this newer build");
        }
        Ok(())
    }

    /// An error: it cannot be told, which is not dead.
    fn new_voice_after_boot(&mut self, way: &WayBack) -> Result<Judged, String> {
        let units: Vec<String> = question::PARTS
            .iter()
            .map(|part| format!("pai-{part}.service"))
            .collect();
        // One a person holds is stopped by their choice.
        let states = self.world.systemd.states(&units)?;
        if let Some(held) = states.iter().find(|state| state.held().is_some()) {
            return Err(format!("{} is held", held.unit));
        }
        let failed = match self.stays_and_answers(way, &units, 0)? {
            Ok(None) => return Ok(Judged::Answers),
            Ok(Some(later)) => return Ok(Judged::FailsLater(later)),
            Err(why) => why,
        };
        // A lamp just booted is slow: once more, freshly started.
        self.say(&format!(
            "the new voice is started afresh and asked again: {failed}"
        ));
        let since = pai_bus::monotonic_us();
        for unit in &units {
            // One that is not there or cannot be started is found not
            // running below.
            if self
                .config
                .on(&format!("{}/{unit}", crate::added::UNITS))
                .is_file()
                && let Err(why) = self.world.systemd.restart(unit)
            {
                self.say(&why);
            }
        }
        Ok(match self.stays_and_answers(way, &units, since)? {
            Ok(None) => Judged::Answers,
            Ok(Some(later)) => Judged::FailsLater(later),
            Err(why) => {
                self.say(&why);
                Judged::NotUp
            }
        })
    }

    /// One asking, of reports made after `since`: the outer error, it cannot
    /// be told; the inner, what did not come up; inside that, the later step
    /// that failed.
    fn stays_and_answers(
        &mut self,
        way: &WayBack,
        units: &[String],
        since: u64,
    ) -> Result<Result<Option<String>, String>, String> {
        let programs: BTreeMap<&str, PathBuf> = way
            .programs
            .iter()
            .map(|(part, path)| (part.as_str(), PathBuf::from(path)))
            .collect();
        let mut watches: Vec<_> = question::PARTS
            .iter()
            .zip(units)
            .map(|(part, unit)| Watch::new(unit, part, Before::default()))
            .collect();
        if let Err((_, why, judged)) = self.watch(&mut watches) {
            return if judged { Ok(Err(why)) } else { Err(why) };
        }
        if let Err(why) = self.check_voice(false, since) {
            return Ok(Err(why));
        }
        self.listen(Duration::ZERO);
        match self
            .world
            .systemd
            .private_voice(&programs, way.journal.build.sequence, &mut || true)
            .map_err(String::from)
        {
            Ok(()) => Ok(Ok(None)),
            Err(why) if why.ends_with("failed at startup") => Ok(Err(why)),
            Err(why)
                if LATER
                    .iter()
                    .any(|step| why.ends_with(&format!("failed at {step}"))) =>
            {
                Ok(Ok(Some(why)))
            }
            Err(why) => Err(why),
        }
    }
}
