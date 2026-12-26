//! The yeses and nos a person gives the voice itself, kept in the consent folder, where setup's
//! settings program (`pai-setup settings`) reads them and says them.
use std::io;
use std::path::{Path, PathBuf};

/// In the consent folder, the voice's and root's helper's own store
/// (`deploy/product/pai.conf` makes it 0750 root:pai, for pai-cloud's
/// answer to the app's `consent.get`): every reader of a yes takes it on
/// `consent/state` instead.
pub const ROOM_SOUNDS_PATH: &str = "/var/lib/pai/consent/room-sounds.json";
/// The group, by name in `/etc/group`, that may read [`ROOM_SOUNDS_PATH`].
pub const ROOM_SOUNDS_GROUP: &str = "pai";
/// The face expressions yes's file, beside [`ROOM_SOUNDS_PATH`]: said to
/// pai-eyes and pai-skills on `consent/state`.
pub const FACE_EXPRESSIONS_PATH: &str = "/var/lib/pai/consent/face-expressions.json";
/// [`FACE_EXPRESSIONS_PATH`] for a voice whose room sounds yes is at
/// `room_sounds`: its sibling, so a test's folder keeps both.
pub fn face_expressions_beside(room_sounds: &Path) -> PathBuf {
    room_sounds.with_file_name("face-expressions.json")
}
/// The owner's yes to seen activity for pai-seen (#6543,
/// `pai_msgs::consent::SEEN_ACTIVITY`) beside `room_sounds`: kept the same
/// way, but given by voice at any time ([`crate::seen_yes`]), never asked
/// at onboarding.
pub fn seen_activity_beside(room_sounds: &Path) -> PathBuf {
    room_sounds.with_file_name("seen-activity.json")
}
/// [`ROOM_SOUNDS_GROUP`]'s id, from `/etc/group`. Not known: a yes kept is
/// root's alone (0600), which its reader takes as no, said once here.
pub(crate) fn consent_group() -> Option<u32> {
    let name = ROOM_SOUNDS_GROUP;
    let id = std::fs::read_to_string("/etc/group")
        .ok()
        .and_then(|groups| crate::say::group_id(&groups, name));
    if id.is_none() {
        eprintln!("pai-voice: the group {name:?} is not known; a room sounds yes is root's alone");
    }
    id
}

/// `key`'s yes kept at `path`, whole, as given by voice at `at`:
/// `{"version":1,KEY:"yes","at_unix_s":AT,"by":"voice","rev":REV}`, written beside
/// it and renamed into place, 0640 and `group`'s (0600 with no group). The
/// onboarding steps' yeses ([`consent`]) and seen activity's
/// (`crate::seen_yes`, #6543) alike. A write that fails leaves no yes.
///
/// Kept holding the consent folder, a fresh revision first and the yes
/// with it (`pai_msgs::consent::keep_yes_holding`, #5500), so the app's
/// `consent.set` made before it is stale after. A caller holding the mark's
/// lock takes it first.
pub(crate) fn keep_yes(path: &Path, key: &str, at: u64, group: Option<u32>) -> io::Result<()> {
    pai_msgs::consent::keep_yes_holding(path, key, at, pai_msgs::consent::BY_VOICE, group)
        .map(|_| ())
}

/// `key`'s no kept at `path` as [`keep_yes`] keeps a yes, given by voice at
/// `at`: `{"version":1,KEY:"no","at_unix_s":AT,"by":"voice"}`
/// (`pai_msgs::consent::no_bytes`, #7767), so that with
/// `PAI_NOTICING_BY_DEFAULT` on a stop is never read as the default.
/// Kept as [`keep_yes`] keeps a yes: holding the folder, a fresh revision
/// first (`pai_msgs::consent::keep_no_holding`, #5500).
pub(crate) fn keep_no(path: &Path, key: &str, at: u64, group: Option<u32>) -> io::Result<()> {
    pai_msgs::consent::keep_no_holding(path, key, at, pai_msgs::consent::BY_VOICE, group)
        .map(|_| ())
}
