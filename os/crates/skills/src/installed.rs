//! Provenance, switches and limits for existing skill folders.
//! The install record, never a self-declared mark, establishes origin.
use std::{
    fs, io,
    path::Path,
    time::{Duration, Instant},
};
pub const DIRECTORY: &str = "/var/lib/pai/voice/made-skills";

pub const LOOSE_ENVIRONMENT: &str = "PAI_MADE_SKILL_LOOSE";

pub const ASKS_ENVIRONMENT: &str = "PAI_MADE_SKILL_ASKS";

pub const SCRIPTS_ENVIRONMENT: &str = "PAI_MADE_SCRIPTS";

pub const AGENT_SERVICES_ENVIRONMENT: &str = "PAI_AGENT_SERVICES";

pub const CODE_AT_ONCE_ENVIRONMENT: &str = "PAI_MADE_CODE_ON_AT_ONCE";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillSource {
    Made,
    Store,
    Pushed,
    Other,
}

pub fn grants_need_no_yes(source: SkillSource) -> bool {
    matches!(source, SkillSource::Made)
}

pub const MOST_TASK_CHARS: usize = 120;

pub fn task_words_plain(words: &str) -> bool {
    !words.trim().is_empty()
        && words.chars().count() <= MOST_TASK_CHARS
        && words
            .chars()
            .all(|c| !c.is_control() && !crate::remind::is_format(c))
}

pub const MANNERS_MOST_A_DAY: u32 = 3;

pub const MANNERS_GROUP: &str = "wellbeing";

pub const MANNERS_PER_HOUR: u32 = 1;

pub const ADDED_FROM_FILE: &str = "added: file";

pub const LEAST_WATCH_SECS: u64 = 90 * 60;

pub const LIMITS_ASKED: &str = "limits: asked";

pub const WRITTEN_MARK: &str = "written: app";
pub const RUN: &str = "scripts/agent.py";

pub const ASKED_MARK: &str = "agent: asked";

pub const FROM: &str = "what you asked the lamp for";

pub const TELL_ONCE: &str = "once_while_holding";

thread_local! {
 static ASKS_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}
pub fn asks_on() -> bool {
    ASKS_OVERRIDE
        .with(std::cell::Cell::get)
        .unwrap_or_else(|| pai_env::var(ASKS_ENVIRONMENT).as_deref() == Ok("on"))
}
#[cfg(test)]
pub fn set_asks_here(on: Option<bool>) {
    ASKS_OVERRIDE.with(|slot| slot.set(on));
}

thread_local! {
 static LOOSE_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}
pub fn loose_on() -> bool {
    LOOSE_OVERRIDE
        .with(std::cell::Cell::get)
        .unwrap_or_else(|| pai_env::var(LOOSE_ENVIRONMENT).as_deref() == Ok("on"))
}
#[cfg(test)]
pub fn set_loose_here(on: Option<bool>) {
    LOOSE_OVERRIDE.with(|slot| slot.set(on));
}

// Remove the retired writer’s totals too when the owner clears usage.
pub const FILE: &str = "counts.json";

pub const LOCK: &str = ".counts.lock";

pub fn forget(directory: &Path, wait: Duration) -> io::Result<()> {
    if !directory.is_dir() {
        return Ok(());
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.join(LOCK))?;
    let until = Instant::now() + wait;
    loop {
        match lock.try_lock() {
            Ok(()) => break,
            Err(fs::TryLockError::WouldBlock) if Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(fs::TryLockError::WouldBlock) => {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    format!(
                        "{}: held by another run for {} ms",
                        directory.join(LOCK).display(),
                        wait.as_millis()
                    ),
                ));
            }
            Err(fs::TryLockError::Error(error)) => return Err(error),
        }
    }
    match fs::remove_file(directory.join(FILE)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
