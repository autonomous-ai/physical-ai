//! What a timer or reminder says when no model words it, rendered while the speech service answers.
//! `pai-mind` asks for those words as any exact line ([`pai_msgs::RING_REMINDER_DUE`] and the
//! person's own text), and an exact line whose clip is here is played from it. So a lamp with no
//! link still says them, and nothing here or in the mind decides whether there is one.
//!
//! A thread of the voice's own ([`spawn`]) lists `pai-schedule`'s items when `schedule/due` says they
//! changed, and keeps one clip for each ([`DIR`], 0700), named by its words and the voice it is in
//! ([`TtsCache::key`]). One whose item is gone (said, cancelled, forgotten), or that another voice
//! said, goes at the next change. A render that fails is tried again as the speech cache's own
//! lines are ([`WarmAgain`]).
use crate::language::ring_words;
use crate::say::tts_cache::{Keep, MOST_FRAMES, TtsCache, WarmAgain};
use pai_msgs::ScheduleDue;
use pai_schedule::{client, protocol::Request};
use std::{
    collections::BTreeSet,
    fs, io,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Where the clips are kept: the voice's own state (root's, 0700), under a folder a factory reset
/// wipes (`crates/setup/fixtures/reset-plan-product.json`).
pub const DIR: &str = "/var/lib/pai/voice/schedule-delivery/ring-clips";

/// PARKED (#8906, #8671): where the clips were kept before #8671, a folder
/// no reset plan path covers. #8906 turned `PAI_OFFLINE_RINGS` on, so a
/// lamp on a build between the two holds clips here, the person's
/// reminders as sound; each served voice start removes them
/// ([`remove_old_dir`]). Drop this, [`remove_old_dir`] and its call in
/// `coordinator.rs` once no lamp can be on a build between #8906 and #8671.
pub const OLD_DIR: &str = "/var/lib/pai/voice/ring-clips";

/// The thread's longest wait for `schedule/due` to say something, before it waits again.
const LOOK_EVERY: Duration = Duration::from_secs(60);
/// How long `pai-schedule` has to answer the thread's reads.
const ANSWERS_WITHIN: Duration = Duration::from_millis(250);

/// The folder of clips ([`DIR`]).
#[derive(Clone, Debug)]
pub struct Clips {
    dir: PathBuf,
}

impl Clips {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The clips at [`DIR`].
    pub fn at_dir() -> Self {
        Self::new(DIR)
    }

    /// An act's own sounds ([`crate::act_sounds`]).
    pub fn of_acts() -> Self {
        Self::new(crate::act_sounds::DIR)
    }

    fn path(&self, cache: &TtsCache, words: &str) -> PathBuf {
        self.dir.join(format!("{}.wav", cache.key(words)))
    }

    /// `words` in `cache`'s voice, if they were rendered ahead.
    pub fn kept(&self, cache: &TtsCache, words: &str) -> Option<Vec<i16>> {
        crate::say::tts_cache::read_clip(&self.path(cache, words))
    }

    fn keep(&self, cache: &TtsCache, words: &str, samples: &[i16]) -> io::Result<()> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.dir)?;
        fs::set_permissions(&self.dir, fs::Permissions::from_mode(0o700))?;
        let path = self.path(cache, words);
        let tmp = path.with_extension("tmp");
        let mut writer = hound::WavWriter::create(&tmp, crate::say::tts_cache::clip_spec())
            .map_err(io::Error::other)?;
        for sample in samples {
            writer.write_sample(*sample).map_err(io::Error::other)?;
        }
        writer.finalize().map_err(io::Error::other)?;
        fs::File::open(&tmp)?.sync_all()?;
        fs::rename(&tmp, &path)?;
        fs::File::open(&self.dir)?.sync_all()
    }

    /// Every file but the clips of `words` removed.
    fn keep_only(&self, cache: &TtsCache, words: &[String]) {
        let wanted: BTreeSet<PathBuf> = words.iter().map(|words| self.path(cache, words)).collect();
        for entry in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|kind| !kind.is_dir()) && !wanted.contains(&entry.path())
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Renders the clips, on [`spawn`]'s thread, and an act's sounds on theirs ([`crate::act_sounds`]).
pub(crate) struct Ahead {
    clips: Clips,
    cache: TtsCache,
    again: WarmAgain,
    /// What a clip is of, for the journal.
    of: &'static str,
    /// What wasn't rendered goes last the next time, so that words the voice can't say hold up no others.
    failed: BTreeSet<String>,
}

impl Ahead {
    pub(crate) fn new(clips: Clips, cache: TtsCache, of: &'static str) -> Self {
        Self {
            clips,
            cache,
            again: WarmAgain::default(),
            of,
            failed: BTreeSet::new(),
        }
    }

    /// The clips of `words` alone, each rendered once. How long until a failed one is tried again.
    pub(crate) fn pass(&mut self, words: &[String]) -> Option<Duration> {
        self.clips.keep_only(&self.cache, words);
        let (last, first): (Vec<_>, Vec<_>) =
            words.iter().partition(|words| self.failed.contains(*words));
        for words in first.into_iter().chain(last) {
            if self.clips.path(&self.cache, words).is_file() {
                continue;
            }
            let (why, wait) = match self.cache.render_once_to_keep(words) {
                Ok((_, Keep::NotUpYet)) => ("Phonon is not up yet".into(), self.again.not_up()),
                Ok((_, Keep::NotTheirs)) => (
                    "not in the voice the person chose".into(),
                    self.again.failed(),
                ),
                Ok((samples, Keep::Yes)) => {
                    if samples.len() > MOST_FRAMES as usize {
                        continue;
                    }
                    match self.clips.keep(&self.cache, words, &samples) {
                        Ok(()) => {
                            self.failed.remove(words);
                            continue;
                        }
                        Err(why) => (why.to_string(), self.again.failed()),
                    }
                }
                Err(why) => (why, self.again.failed()),
            };
            self.failed.insert(words.clone());
            eprintln!(
                "pai-voice: {} not rendered ahead ({why}): tried again in {} s",
                self.of,
                wait.as_secs()
            );
            return Some(wait);
        }
        self.again = WarmAgain::default();
        None
    }
}

/// What each item `pai-schedule` has would say, or none if it can't be asked now.
fn every_items_words(
    cache: &TtsCache,
    ask: impl Fn(&Request) -> Option<serde_json::Value>,
) -> Option<Vec<String>> {
    let (mut words, mut after_id) = (Vec::new(), 0);
    loop {
        let page = ask(&Request::List {
            after_id,
            limit: 8,
            pending_only: false,
        })
        .filter(|page| page["ok"] == true)?;
        for item in page["items"].as_array()? {
            let ring = ring_words(cache.owners(), item["kind"] == "timer");
            let kind = item["kind"].as_str().unwrap_or_default();
            words.push(match pai_msgs::ring_label(kind, item["text"].as_str()?) {
                Some(label) => format!("{ring} {label}"),
                None => ring.to_owned(),
            });
        }
        match page["next_after_id"].as_u64() {
            Some(next) if next > after_id => after_id = next,
            _ => return Some(words),
        }
    }
}

/// Keeps the clips on a thread of its own while the voice runs; with no speech service, none.
pub fn spawn(bus: pai_bus::Bus) -> io::Result<()> {
    let Some(cache) = crate::say::tts_cache::built_from_environment() else {
        return Ok(());
    };
    let mut dues = bus.subscribe_from(
        ScheduleDue::TOPIC,
        "voice_ring_clips",
        ScheduleDue::TYPE,
        client::SERVER,
    )?;
    let calls = client::calls(&bus, "voice");
    let mut ahead = Ahead::new(Clips::at_dir(), cache, "a reminder's words");
    std::thread::Builder::new()
        .name("ring-clips".into())
        .spawn(move || {
            let (mut done, mut retry_at) = (None, Instant::now());
            while let Ok(message) = dues.recv(LOOK_EVERY) {
                let Some(due) = message.and_then(|message| message.parse::<ScheduleDue>().ok())
                else {
                    continue;
                };
                let now = Some((due.store_id, due.revision));
                if done == now || Instant::now() < retry_at {
                    continue;
                }
                let ask = |request: &Request| {
                    let request = serde_json::to_value(request).ok()?;
                    client::call(&calls, &request, Instant::now() + ANSWERS_WITHIN).ok()
                };
                let Some(words) = every_items_words(&ahead.cache, ask) else {
                    continue;
                };
                match ahead.pass(&words) {
                    Some(wait) => retry_at = Instant::now() + wait,
                    None => done = now,
                }
            }
        })?;
    Ok(())
}

/// PARKED (#8906, #8671): the old folder ([`OLD_DIR`]) emptied and removed,
/// at the served voice's start. The folder itself is never followed
/// (Reviewer-four's P2 on #8671): a link there is removed as a link, its
/// target kept and nothing in it read; a folder is opened without following
/// a link and held, and its entries are read and removed relative to that
/// held folder. Only its regular files and symlinks go, each read without
/// following it, so a link is removed as a link and its target kept; then
/// the folder by [`fs::remove_dir`], never recursively, so any other entry
/// (a folder) leaves it in place. Returns the journal line, none with no old
/// folder.
pub fn remove_old_dir(dir: &Path) -> Option<String> {
    use rustix::fs::{AtFlags, FileType, Mode, OFlags};
    let unreadable = |error: io::Error| {
        Some(format!(
            "pai-voice: the old offline ring clips folder was left: unreadable ({error})"
        ))
    };
    match fs::symlink_metadata(dir) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Some(match fs::remove_file(dir) {
                Ok(()) => "pai-voice: the old offline ring clips folder was a link: the link \
                           was removed, its target kept"
                    .to_owned(),
                Err(error) => format!(
                    "pai-voice: the old offline ring clips folder was a link and was left \
                     ({error})"
                ),
            });
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => return unreadable(error),
    }
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let held = match rustix::fs::open(dir, flags, Mode::empty()) {
        Ok(held) => held,
        Err(rustix::io::Errno::NOENT) => return None,
        Err(error) => return unreadable(error.into()),
    };
    let mut names = Vec::new();
    match rustix::fs::Dir::read_from(&held) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let name = entry.file_name().to_owned();
                if !matches!(name.as_bytes(), b"." | b"..") {
                    names.push(name);
                }
            }
        }
        Err(error) => return unreadable(error.into()),
    }
    let mut removed = 0usize;
    for name in names {
        let Ok(stat) = rustix::fs::statat(&held, name.as_c_str(), AtFlags::SYMLINK_NOFOLLOW) else {
            continue;
        };
        let kind = FileType::from_raw_mode(stat.st_mode);
        if matches!(kind, FileType::RegularFile | FileType::Symlink)
            && rustix::fs::unlinkat(&held, name.as_c_str(), AtFlags::empty()).is_ok()
        {
            removed += 1;
        }
    }
    drop(held);
    Some(match fs::remove_dir(dir) {
        Ok(()) => {
            format!("pai-voice: the old offline ring clips folder was removed ({removed} files)")
        }
        Err(_) => format!(
            "pai-voice: the old offline ring clips folder was left: not empty \
             ({removed} files removed)"
        ),
    })
}

/// [`remove_old_dir`] over [`OLD_DIR`], its line to the journal.
pub fn remove_old_dir_at_start() {
    if let Some(line) = remove_old_dir(Path::new(OLD_DIR)) {
        eprintln!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };

    const STORE: &str = "0123456789abcdef0123456789abcdef";

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("lamp-ring-clips-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// A clip is rendered once while the service answers and read from then on, with no service at
    /// all; one whose item is gone goes, and so does one another voice said.
    #[test]
    fn what_a_reminder_says_is_rendered_ahead_and_read_with_no_link() {
        let dir = scratch("ahead");
        let (asked, down) = (
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicBool::new(false)),
        );
        let ahead = |voice: &str| {
            let (seen, off) = (Arc::clone(&asked), Arc::clone(&down));
            let render: crate::say::tts_cache::Render = Box::new(move |text: &str| {
                seen.fetch_add(1, Ordering::SeqCst);
                if off.load(Ordering::SeqCst) {
                    return Err("no host answers".into());
                }
                Ok(vec![text.len() as i16; 480])
            });
            let cache = TtsCache::new(dir.join("unused"), voice, "m", "en", render);
            Ahead::new(Clips::new(&dir), cache, "a reminder's words")
        };
        let mut one = ahead("ana");
        let list = |request: &Request| {
            let Request::List { after_id, .. } = request else {
                unreachable!()
            };
            Some(match after_id {
                0 => json!({"ok": true, "next_after_id": 3,
                    "items": [{"id": 3, "kind": "reminder", "text": "call Ana "}]}),
                _ => json!({"ok": true, "items": [{"id": 4, "kind": "timer", "text": "tea"}]}),
            })
        };
        let unnamed = every_items_words(&one.cache, |_| {
            Some(json!({"ok": true, "items": [{"id":5, "kind":"timer","text":"Timer"}]}))
        });
        assert_eq!(unnamed.unwrap(), ["Your timer is done."]);
        let words = every_items_words(&one.cache, list).unwrap();
        assert_eq!(
            words,
            ["You have a reminder. call Ana", "Your timer is done. tea"]
        );
        down.store(true, Ordering::SeqCst);
        assert!(one.pass(&words).is_some(), "tried again later");
        assert_eq!(one.clips.kept(&one.cache, &words[0]), None);
        down.store(false, Ordering::SeqCst);
        assert_eq!(one.pass(&words), None);
        down.store(true, Ordering::SeqCst);
        let before = asked.load(Ordering::SeqCst);
        assert_eq!(one.pass(&words), None);
        for words in &words {
            assert_eq!(
                one.clips.kept(&one.cache, words),
                Some(vec![words.len() as i16; 480])
            );
        }
        assert_eq!(asked.load(Ordering::SeqCst), before, "never rendered twice");
        assert_eq!(one.pass(&words[1..]), None);
        assert_eq!(
            one.clips.kept(&one.cache, &words[0]),
            None,
            "its item is gone"
        );
        let mut other = ahead("bo");
        assert!(other.pass(&words[1..]).is_some());
        assert_eq!(
            one.clips.kept(&one.cache, &words[1]),
            None,
            "another voice's"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// The old folder and the new one under one scratch root, as on a lamp:
    /// `<root>/ring-clips` (before #8671) and
    /// `<root>/schedule-delivery/ring-clips` (now).
    fn old_and_new(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = scratch(name);
        let old = root.join("ring-clips");
        let new = root.join("schedule-delivery").join("ring-clips");
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join(format!("{STORE}-7.wav")), b"new").unwrap();
        fs::write(new.join(format!("{STORE}-7.json")), b"{}").unwrap();
        (root, old, new)
    }

    fn new_is_untouched(new: &Path) {
        assert_eq!(
            fs::read(new.join(format!("{STORE}-7.wav"))).unwrap(),
            b"new"
        );
        assert_eq!(
            fs::read(new.join(format!("{STORE}-7.json"))).unwrap(),
            b"{}"
        );
    }

    /// The Reviewer-lead's point 1a and 1c on #8671: a lamp updated between
    /// #8906 and #8671 holds clips in the old folder; the voice's start
    /// removes them and the folder, one journal line with the count, and the
    /// new folder's clips stay.
    #[test]
    fn a_start_removes_the_old_folders_clips_and_the_folder_with_one_line() {
        let (root, old, new) = old_and_new("old-removed");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join(format!("{STORE}-1.wav")), b"one").unwrap();
        fs::write(old.join(format!("{STORE}-1.json")), b"{}").unwrap();
        fs::write(old.join(format!("{STORE}-2.wav")), b"two").unwrap();
        let line = remove_old_dir(&old);
        assert_eq!(
            line.as_deref(),
            Some("pai-voice: the old offline ring clips folder was removed (3 files)")
        );
        assert!(
            fs::symlink_metadata(&old).is_err(),
            "the old folder is gone"
        );
        new_is_untouched(&new);
        let _ = fs::remove_dir_all(&root);
    }

    /// Point 1b and 1c: with no old folder a start does nothing and journals
    /// nothing, and the new folder's clips stay.
    #[test]
    fn a_start_with_no_old_folder_does_nothing_and_says_nothing() {
        let (root, old, new) = old_and_new("old-absent");
        assert_eq!(remove_old_dir(&old), None);
        assert!(fs::symlink_metadata(&old).is_err());
        new_is_untouched(&new);
        let _ = fs::remove_dir_all(&root);
    }

    /// Point 1d: an entry that is not a clip (a folder) is never removed, so
    /// the old folder is left and the journal says so; its clips still go.
    #[test]
    fn an_old_folder_holding_a_folder_is_left_and_said() {
        let (root, old, new) = old_and_new("old-not-empty");
        fs::create_dir_all(old.join("inner")).unwrap();
        fs::write(old.join("inner").join("kept.wav"), b"kept").unwrap();
        fs::write(old.join(format!("{STORE}-1.wav")), b"one").unwrap();
        let line = remove_old_dir(&old);
        assert_eq!(
            line.as_deref(),
            Some(
                "pai-voice: the old offline ring clips folder was left: not empty \
                 (1 files removed)"
            )
        );
        assert!(old.join("inner").join("kept.wav").is_file());
        assert!(fs::symlink_metadata(old.join(format!("{STORE}-1.wav"))).is_err());
        new_is_untouched(&new);
        let _ = fs::remove_dir_all(&root);
    }

    /// Point 1d: a symlink in the old folder is removed as a link, never
    /// followed, so its target stays.
    #[test]
    fn a_symlink_in_the_old_folder_is_removed_as_a_link_and_its_target_kept() {
        let (root, old, new) = old_and_new("old-symlink");
        fs::create_dir_all(&old).unwrap();
        let target = root.join("elsewhere.wav");
        fs::write(&target, b"theirs").unwrap();
        std::os::unix::fs::symlink(&target, old.join(format!("{STORE}-1.wav"))).unwrap();
        // A link to a folder is removed as a link too, the folder kept.
        let folder = root.join("elsewhere");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("inside.wav"), b"inside").unwrap();
        std::os::unix::fs::symlink(&folder, old.join("to-folder")).unwrap();
        let line = remove_old_dir(&old);
        assert_eq!(
            line.as_deref(),
            Some("pai-voice: the old offline ring clips folder was removed (2 files)")
        );
        assert!(fs::symlink_metadata(&old).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"theirs");
        assert_eq!(fs::read(folder.join("inside.wav")).unwrap(), b"inside");
        new_is_untouched(&new);
        let _ = fs::remove_dir_all(&root);
    }

    /// Reviewer-four's P2 on #8671: the old folder itself a link to another
    /// folder is removed as a link, never read through, so nothing in its
    /// target goes; the journal says so.
    #[test]
    fn an_old_folder_that_is_a_link_is_removed_as_a_link_and_its_target_kept() {
        let (root, old, new) = old_and_new("old-is-link");
        let target = root.join("someone-elses");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join(format!("{STORE}-1.wav")), b"theirs").unwrap();
        fs::write(target.join("notes.txt"), b"theirs too").unwrap();
        std::os::unix::fs::symlink(&target, &old).unwrap();
        let line = remove_old_dir(&old);
        assert_eq!(
            line.as_deref(),
            Some(
                "pai-voice: the old offline ring clips folder was a link: the link was \
                 removed, its target kept"
            )
        );
        assert!(fs::symlink_metadata(&old).is_err(), "the link is gone");
        assert_eq!(
            fs::read(target.join(format!("{STORE}-1.wav"))).unwrap(),
            b"theirs"
        );
        assert_eq!(fs::read(target.join("notes.txt")).unwrap(), b"theirs too");
        new_is_untouched(&new);
        let _ = fs::remove_dir_all(&root);
    }
}
