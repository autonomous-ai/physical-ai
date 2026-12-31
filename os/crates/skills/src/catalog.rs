//! `skills/catalog` (#10709): every skill folder on the lamp as `pai-skills`
//! loads it, with its own loader and its own unit's switches, read for
//! `pai-cloud` on a private service (the skills page, its remove and files
//! checks, Share and the health report), as [`crate::kept`] serves what the
//! state folder keeps: pai-cloud never loads a skill folder itself.
//!
//! One ask, `{"op": "list"}`: `{"skills": N}`, and the N [`Entry`]s as one
//! JSON array in the reply's attachment (`docs/bus.md`, "Attachments"), the
//! ordered pages first, then the remaining folders (`--dir`) by name
//! and the skills a computer pushed
//! (`--dev-dir`, each a real folder with its `.pushed.json`), loaded together
//! as the running program loads them ([`crate::load_each_with`]),
//! so no message holds more than the bus's 60,000 bytes however many skills
//! there are; entries past one attachment's 4 MiB are refused, `too_large`.
//! A folder that can't be read is refused, `unreadable`. Asked by
//! `pai-cloud` alone ([`callers`]); where the lamp's user `pai` is, the
//! asker takes answers from [`SKILLS_CATALOG_SERVER`] alone.
use crate::package::{self, PushedFrom};
use crate::{Permissions, Skill, SkillKind};
use pai_bus::service::{Client, Server, Writer};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The service's name.
pub const SKILLS_CATALOG: &str = "skills/catalog";
/// Its request and reply's stem.
pub const SKILLS_CATALOG_TYPE: &str = "pai_msgs/SkillsCatalog";
/// The only server an asker takes answers from, where the lamp's user `pai`
/// is: `pai-skills`' unit, as `pai`.
pub const SKILLS_CATALOG_SERVER: &[Writer] = &[Writer::new("pai-skills.service", "pai")];
/// How long a caller waits: `pai-skills` loads every folder for the answer,
/// as `pai-cloud` did for its page before (0.8 to 1.0 s on a lamp, tap to
/// list, the broker's round trip included).
pub const WAIT: Duration = Duration::from_secs(3);

/// The most bytes of a title, a description and a reason a skill does not
/// load, each cut at a character's edge.
pub const TITLE_MOST: usize = 80;
pub const DESCRIPTION_MOST: usize = 1_024;
pub const WHY_MOST: usize = 300;
/// The most bytes read of a `SKILL.md` or a `skill.toml`.
const FILE_MOST: u64 = 64 * 1_024;

/// What a person makes on this lamp by talking to it says so in its
/// `SKILL.md` front matter, `made: here`: an owner's skill, its own group
/// ("Made on this lamp", the first builder's 17:21). Only an installable
/// skill can be one; a core skill that says it is still core.
pub const MADE_HERE: &str = "here";

/// `SKILL.md` front matter `added: file` beside `made: here`: a skill added
/// from a file in the app (`pai-cloud`'s upload), listed `"uploaded": true`.
pub const ADDED_FILE: &str = "file";

/// What a skill written in the app in its person's own words says beside
/// `made: here` (`crate::installed::WRITTEN_MARK`, `written: app`):
/// shown as written there, never as one from the Store.
pub const WRITTEN_IN: &str = "app";

/// A skill's group on the app's skills page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// Comes with the lamp, always installed, never removed.
    Core,
    /// Put on by its owner, from a folder or a package.
    Installed,
    /// Made on this lamp by its person ([`MADE_HERE`]).
    MadeHere,
    /// Pushed from a paired computer (`lamp skill push`) or the developer
    /// kit (`lm skill push`), in the pushed folder beside the lamp's own: its
    /// `.pushed.json` says so. Not turned off from the page, and removed
    /// from it only when the kit pushed it; `camera_allowed` is the owner's
    /// yes to its seeing the picture.
    Pushed,
    /// A group a newer `pai-skills` names that this build does not know:
    /// the skill is still listed, never taken for one of the others.
    #[serde(other)]
    Unknown,
}

/// The computer that pushed a skill, as its `.pushed.json` says: `computer`
/// is the name the owner saw at pairing, `client` its id in
/// `control.clients`, each at most 64 bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushedBy {
    pub computer: String,
    pub client: String,
}

/// One skill folder, as `pai-skills` reads it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// The folder's name, which is the skill's.
    pub name: String,
    /// `SKILL.md`'s heading, else the name.
    pub title: String,
    /// `SKILL.md`'s description; empty when it has none.
    pub description: String,
    pub group: Group,
    /// The heading on the page, independent of where the skill came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<pai_msgs::SkillSection>,
    /// A partner's add-on (`kind = "addon"`).
    pub addon: bool,
    /// Its `skill.toml`'s version, if it says one.
    pub version: Option<String>,
    /// The SHA-256 of the package it was put on from
    /// ([`package::installed_from`]); none for a core or pushed skill, one
    /// put on from a folder, or one whose folder no longer says that
    /// package's version.
    pub sha256: Option<String>,
    /// It loads and its file does not ship it off; false when it does not
    /// load.
    pub enabled: bool,
    /// Why it does not load, in the lamp's words; none when it does.
    pub why: Option<String>,
    /// The parts it needs (`needs`), when it loads.
    pub needs: Vec<String>,
    /// What it may read and use, as loaded, or as its `skill.toml` says
    /// when it does not load. Read leniently ([`known_grants`]): a grant a
    /// newer `pai-skills` adds is left out here, never a reason to refuse
    /// the list.
    #[serde(deserialize_with = "known_grants")]
    pub permissions: Permissions,
    /// Its file says `format = 2` ([`Permissions::format_2`], never in the
    /// table itself).
    pub format_2: bool,
    /// Made here and added from a file in the app ([`ADDED_FILE`]).
    pub uploaded: bool,
    /// Made here and written in the app ([`WRITTEN_IN`]).
    pub written: bool,
    /// For a pushed skill only: who pushed it.
    pub pushed_by: Option<PushedBy>,
    /// For a pushed skill only: the owner's yes to its seeing the picture
    /// ([`package::picture_yes`]).
    pub picture_yes: bool,
    /// Where it came from, for the health report's counts: `core`, `store`,
    /// `made_voice`, `made_app`, `made_unknown`, `pushed` or `other`
    /// ([`crate::usage::source_of`] for one that loads; for one that does
    /// not, its install record and card alone, never `core`).
    pub source: String,
}

/// `[permissions]` as a newer `pai-skills` may send it: only the keys this
/// build's [`Permissions`] has are read, so an added grant never sinks the
/// whole list (`Permissions` refuses unknown keys, as a `skill.toml` must).
fn known_grants<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Permissions, D::Error> {
    let mut sent = serde_json::Map::<String, Value>::deserialize(de)?;
    let known = serde_json::to_value(Permissions::default()).map_err(serde::de::Error::custom)?;
    sent.retain(|key, _| known.get(key).is_some());
    Permissions::deserialize(Value::Object(sent)).map_err(serde::de::Error::custom)
}

/// Who may ask: `pai-cloud` (the skills page, Share, the reports), and
/// [`crate::with_own_user`]'s.
pub fn callers() -> Vec<Writer> {
    crate::with_own_user(vec![Writer::new("pai-cloud.service", "pai")])
}

/// Every skill in `folder`, then those a computer pushed in `dev`; an error
/// when `folder` can't be read.
pub fn entries(folder: &Path, dev: Option<&Path>) -> io::Result<Vec<Entry>> {
    fs::read_dir(folder)?;
    let dev = dev.filter(|dev| fs::symlink_metadata(dev).is_ok_and(|meta| meta.is_dir()));
    let yes = dev.map(package::picture_yes).unwrap_or_default();
    // As the running program loads them (`load_all_with`): a pushed skill
    // held to its refusals, never a lamp skill's name, group or tool, and
    // held off until the owner's yes to the picture.
    let pushed = dev.map(|dir| crate::Pushed {
        dir,
        picture_yes: &yes,
    });
    let mut entries = Vec::new();
    for (at, loaded) in crate::load_each_with(folder, pushed) {
        if dev.is_none_or(|dev| at.parent() != Some(dev)) {
            entries.push(entry(&at, loaded));
            continue;
        }
        // The folder first: a link is no pushed skill, and its
        // `.pushed.json` is never read through it.
        if !fs::symlink_metadata(&at).is_ok_and(|meta| meta.is_dir()) {
            continue;
        }
        let Some(from) = package::pushed_from(&at) else {
            continue;
        };
        entries.push(pushed_entry(entry(&at, loaded), from, &yes));
    }
    entries.sort_by_key(|e| pai_msgs::SkillSection::position(e.section.as_ref()));
    Ok(entries)
}

/// `listed`, a folder in the pushed folder, as a pushed skill.
fn pushed_entry(
    mut listed: Entry,
    from: PushedFrom,
    yes: &std::collections::BTreeSet<String>,
) -> Entry {
    listed.pushed_by = Some(PushedBy {
        computer: cut(&from.computer, 64),
        client: cut(&from.client, 64),
    });
    listed.group = Group::Pushed;
    listed.section = None;
    listed.sha256 = None;
    listed.picture_yes = yes.contains(&listed.name);
    listed.source = "pushed".to_owned();
    listed
}

/// A folder as `pai-skills` reads it, loaded or not.
fn entry(folder: &Path, loaded: Result<Skill, String>) -> Entry {
    let name = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let card = read_small(&folder.join("SKILL.md")).unwrap_or_default();
    let toml = read_small(&folder.join("skill.toml"))
        .and_then(|text| text.parse::<toml::Table>().ok())
        .unwrap_or_default();
    let installed = package::installed_from(folder);
    let made_by = crate::usage::made_by(folder);
    let (kind, version, permissions, description, enabled, needs, why, source) = match loaded {
        Ok(skill) => {
            let source = match crate::usage::source_of(&skill, folder) {
                crate::usage::Source::Core => "core",
                crate::usage::Source::Store(_) => "store",
                crate::usage::Source::Pushed => "pushed",
                crate::usage::Source::Made(maker) => made(maker),
                crate::usage::Source::Other => "other",
            };
            (
                skill.kind,
                skill.version,
                skill.permissions,
                skill.description,
                skill.enabled,
                skill.needs,
                None,
                source,
            )
        }
        // What a folder that does not load says of itself, read on its own,
        // as `pai-skills list` does.
        Err(why) => (
            SkillKind::read(toml.get("kind").and_then(toml::Value::as_str)).unwrap_or_default(),
            toml.get("version")
                .and_then(toml::Value::as_str)
                .map(str::to_owned),
            toml.get("permissions")
                .cloned()
                .and_then(|table| table.try_into::<Permissions>().ok())
                // Its format is the file's, not the table's: a format 2
                // `look` is presence even when the skill doesn't load.
                .map(|mut permissions| {
                    permissions.format_2 =
                        toml.get("format").and_then(toml::Value::as_integer) == Some(2);
                    permissions
                })
                .unwrap_or_default(),
            front_field(&card, "description").unwrap_or_default(),
            false,
            Vec::new(),
            Some(cut(&one_line(&why), WHY_MOST)),
            match (&installed, made_by) {
                (Some(installed), _) if installed.from_store => "store",
                (_, Some(maker)) => made(maker),
                _ => "other",
            },
        ),
    };
    let group = match kind {
        SkillKind::Core => Group::Core,
        SkillKind::Installable if front_field(&card, "made").as_deref() == Some(MADE_HERE) => {
            Group::MadeHere
        }
        // A partner's add-on is put on and taken off as an installed skill is:
        // the app's groups stay as they are (docs/addons.md).
        SkillKind::Installable | SkillKind::Addon => Group::Installed,
    };
    let marked = |key: &str, value: &str| {
        group == Group::MadeHere && front_field(&card, key).as_deref() == Some(value)
    };
    Entry {
        title: heading(&card).unwrap_or_else(|| name.clone()),
        description: cut(&description, DESCRIPTION_MOST),
        group,
        section: section(&card),
        addon: kind == SkillKind::Addon,
        version: version.map(|version| cut(&version, 32)),
        sha256: installed.map(|installed| installed.sha256),
        enabled,
        why,
        needs,
        format_2: permissions.format_2,
        permissions,
        uploaded: marked("added", ADDED_FILE),
        written: marked("written", WRITTEN_IN),
        pushed_by: None,
        picture_yes: false,
        source: source.to_owned(),
        name,
    }
}

fn made(maker: crate::usage::Maker) -> &'static str {
    match maker {
        crate::usage::Maker::Voice => "made_voice",
        crate::usage::Maker::App => "made_app",
        crate::usage::Maker::Unknown => "made_unknown",
    }
}

/// The answer to one ask: its body and the entries' bytes.
pub fn answer(
    folder: &Path,
    dev: Option<&Path>,
    body: &Value,
) -> (Result<Value, String>, Option<Vec<u8>>) {
    if body.get("op").and_then(Value::as_str) != Some("list") {
        return (Err("bad_request".to_owned()), None);
    }
    match entries(folder, dev)
        .and_then(|entries| Ok((entries.len(), serde_json::to_vec(&entries)?)))
    {
        // Past what one attachment holds: refused at once, never a reply
        // the bus can't send and the asker waits out.
        Ok((_, bytes)) if bytes.len() > pai_bus::attach::MOST_BYTES => {
            (Err("too_large".to_owned()), None)
        }
        Ok((count, bytes)) => (Ok(json!({ "skills": count })), Some(bytes)),
        Err(_) => (Err("unreadable".to_owned()), None),
    }
}

/// `server`'s asks answered from `folder` and `dev` on a thread of its own,
/// for as long as the program runs.
pub fn serve(mut server: Server, folder: PathBuf, dev: Option<PathBuf>) -> io::Result<()> {
    std::thread::Builder::new()
        .name("skills-catalog".into())
        .spawn(move || {
            loop {
                match server.recv(Duration::from_millis(500)) {
                    Ok(Some(request)) => {
                        let (answer, bytes) = answer(&folder, dev.as_deref(), &request.body);
                        if let Err(error) = server.reply_attached(request, answer, bytes.as_deref())
                        {
                            eprintln!("pai-skills: {SKILLS_CATALOG} not answered: {error}");
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("pai-skills: {SKILLS_CATALOG}: {error}");
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
            }
        })
        .map(|_| ())
}

/// `list` asked on `client`, a private caller of [`SKILLS_CATALOG`]
/// (`pai-cloud`'s); none when `pai-skills` did not answer or could not read
/// the folder.
pub fn list(client: &mut Client) -> Option<Vec<Entry>> {
    let (body, bytes) = client
        .call_attached(
            &call_id(),
            &json!({"op": "list"}),
            None,
            pai_bus::attach::MOST_BYTES,
            WAIT,
        )
        .ok()?;
    let entries: Vec<Entry> = serde_json::from_slice(&bytes?).ok()?;
    (body["skills"].as_u64() == Some(entries.len() as u64)).then_some(entries)
}

/// A call id no other call has: the server keeps its last answers by caller
/// and id, and a reused one would be given the old answer.
fn call_id() -> String {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU64, Ordering};
    static STARTED: OnceLock<u128> = OnceLock::new();
    static CALLS: AtomicU64 = AtomicU64::new(0);
    let started = STARTED.get_or_init(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos())
    });
    format!(
        "catalog.{}.{started}.{}",
        std::process::id(),
        CALLS.fetch_add(1, Ordering::Relaxed)
    )
}

/// A file of at most [`FILE_MOST`] bytes, or nothing.
fn read_small(path: &Path) -> Option<String> {
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(FILE_MOST)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// A field of `SKILL.md`'s front matter, as `pai-skills` reads its name
/// and description.
pub fn front_field(card: &str, key: &str) -> Option<String> {
    let front = card.strip_prefix("---\n")?.split_once("\n---")?.0;
    front
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// Optional page metadata. Old cards and personal pages need no section.
pub(crate) fn section(card: &str) -> Option<pai_msgs::SkillSection> {
    if front_field(card, "made").as_deref() == Some(MADE_HERE) {
        return None;
    }
    let section = pai_msgs::SkillSection {
        group: front_field(card, "group")?,
        order: front_field(card, "position")?.parse().ok()?,
    };
    section.valid().then_some(section)
}

/// `SKILL.md`'s first `# ` heading after its front matter.
fn heading(card: &str) -> Option<String> {
    let body = card
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---"))
        .map_or(card, |(_, body)| body);
    body.lines()
        .find_map(|line| line.strip_prefix("# "))
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(|title| cut(title, TITLE_MOST))
}

/// `text` on one line: each run of white space one space.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` cut to at most `most` bytes, at a character's edge.
pub fn cut(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_owned();
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::service::Caller;

    fn place(name: &str) -> PathBuf {
        // Under `/tmp`: a Mac's `$TMPDIR` is too long for a socket's path.
        let dir = PathBuf::from(format!("/tmp/catalog-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for folder in ["bus", "skills", "skills-dev"] {
            fs::create_dir_all(dir.join(folder)).unwrap();
        }
        dir
    }

    /// A skill folder in `folder` named `name`, its card's front matter
    /// with `front` added and its description `description`.
    fn skill(folder: &Path, name: &str, front: &str, description: &str, toml: &str) {
        let dir = folder.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: {description}\n{front}---\n\n# The {name}\n"),
        )
        .unwrap();
        fs::write(
            dir.join("skill.toml"),
            format!(
                "tool = \"{}\"\n{toml}\n\n[[do]]\nbody = {{ gesture = \"stretching\" }}\n",
                name.replace('-', "_")
            ),
        )
        .unwrap();
    }

    fn cloud() -> Caller {
        Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-cloud.service".into()),
        }
    }

    #[test]
    fn old_or_incomplete_pages_keep_their_place_and_their_switches() {
        for fields in [
            "",
            "group: Light",
            "position: 2",
            "group: Light\nposition: 0",
            "made: here\ngroup: Light\nposition: 1",
            "group: Light\nposition: text",
        ] {
            let card = format!("---\nname: lamp\n{fields}\n---\ngroup: Light\nposition: 2");
            assert_eq!(section(&card), None);
        }
    }

    /// The folder's skills by name, each as pai-skills reads it (its group,
    /// whether it loads and why not, what it may use, where it came from),
    /// then a pushed one with who pushed it; a link in the pushed folder and
    /// a folder with no `.pushed.json` there are no pushed skills. A folder
    /// that can't be read is refused.
    #[test]
    fn each_folder_is_answered_as_pai_skills_reads_it() {
        let dir = place("answer");
        let (folder, dev) = (dir.join("skills"), dir.join("skills-dev"));
        let body = "[permissions]\nbody = true";
        skill(
            &folder,
            "curtsy",
            "",
            "Dances.",
            &format!("kind = \"core\"\n{body}"),
        );
        skill(
            &folder,
            "water",
            "made: here\nmade_by: voice\n",
            "Water.",
            body,
        );
        skill(
            &folder,
            "broken",
            "",
            "Broken.",
            "kind = \"installable\"\nformat = 2\nnot_a_key = 1\n[permissions]\nlook = true",
        );
        skill(&dev, "wave", "", "Waves.", body);
        fs::write(
            dev.join("wave").join(crate::PUSHED_FROM),
            r#"{"computer":"laptop","client":"c_1","sha256":"ab","at_unix_ms":1}"#,
        )
        .unwrap();
        skill(&dev, "unsaid", "", "No record.", body);
        std::os::unix::fs::symlink(dev.join("wave"), dev.join("linked")).unwrap();
        let (said, bytes) = answer(&folder, Some(&dev), &json!({"op": "list"}));
        let entries: Vec<Entry> = serde_json::from_slice(&bytes.unwrap()).unwrap();
        assert_eq!(said, Ok(json!({"skills": entries.len()})));
        let names: Vec<(&str, Group, &str)> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.group, entry.source.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("broken", Group::Installed, "other"),
                ("curtsy", Group::Core, "core"),
                ("water", Group::MadeHere, "made_voice"),
                ("wave", Group::Pushed, "pushed"),
            ]
        );
        let broken = &entries[0];
        assert!(broken.why.is_some() && !broken.enabled);
        assert!(broken.permissions.look && broken.format_2);
        let dance = &entries[1];
        assert_eq!(
            (
                dance.title.as_str(),
                dance.description.as_str(),
                dance.why.as_ref()
            ),
            ("The curtsy", "Dances.", None)
        );
        assert!(dance.enabled && dance.permissions.body);
        assert_eq!(
            entries[3].pushed_by,
            Some(PushedBy {
                computer: "laptop".into(),
                client: "c_1".into()
            })
        );
        assert_eq!(
            answer(&folder, Some(&dev), &json!({"op": "write"})).0,
            Err("bad_request".to_owned())
        );
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(
            answer(&folder, Some(&dev), &json!({"op": "list"})),
            (Err("unreadable".to_owned()), None)
        );
        let _ = fs::remove_dir_all(dir);
    }

    /// A pushed skill as the running program loads it (`load_each_with`):
    /// one that asks the picture is held off until the owner's yes, and one
    /// with a lamp skill's name never loads.
    #[test]
    fn a_pushed_skill_is_read_as_pai_skills_runs_it() {
        let dir = place("pushed");
        let (folder, dev) = (dir.join("skills"), dir.join("skills-dev"));
        skill(
            &folder,
            "curtsy",
            "",
            "Dances.",
            "[permissions]\nbody = true",
        );
        for (name, toml) in [
            ("watch", "[permissions]\nbody = true\ncamera = true"),
            ("curtsy", "[permissions]\nbody = true"),
        ] {
            skill(&dev, name, "group: Light\nposition: 1\n", "Pushed.", toml);
            fs::write(
                dev.join(name).join(crate::PUSHED_FROM),
                r#"{"computer":"laptop","client":"c_1","sha256":"ab","at_unix_ms":1}"#,
            )
            .unwrap();
        }
        let entries = entries(&folder, Some(&dev)).unwrap();
        assert!(
            entries
                .iter()
                .filter(|e| e.group == Group::Pushed)
                .all(|e| e.section.is_none())
        );
        let pushed: Vec<(&str, bool, bool)> = entries
            .iter()
            .filter(|entry| entry.group == Group::Pushed)
            .map(|entry| (entry.name.as_str(), entry.enabled, entry.why.is_some()))
            .collect();
        assert_eq!(pushed, [("curtsy", false, true), ("watch", false, false)]);
        let _ = fs::remove_dir_all(dir);
    }

    /// An entry from a newer pai-skills, with a grant, a field and a group
    /// this build does not know, is still read: the grant left out, the
    /// group [`Group::Unknown`]; the list is never refused for it.
    #[test]
    fn a_newer_entry_is_read_never_refused() {
        let dir = place("newer");
        skill(
            &dir.join("skills"),
            "curtsy",
            "",
            "Dances.",
            "[permissions]\nbody = true",
        );
        let mut sent = serde_json::to_value(entries(&dir.join("skills"), None).unwrap()).unwrap();
        sent[0]["permissions"]["a_new_grant"] = json!(true);
        sent[0]["a_new_field"] = json!(1);
        sent[0]["group"] = json!("from_a_friend");
        let read: Vec<Entry> = serde_json::from_value(sent).unwrap();
        assert_eq!(read[0].group, Group::Unknown);
        assert!(read[0].permissions.body);
        let _ = fs::remove_dir_all(dir);
    }

    /// Over the bus, a catalog far past one message's 60,000 bytes comes
    /// back whole, its entries in the reply's attachment.
    #[test]
    fn a_catalog_past_one_message_comes_back_whole() {
        let dir = place("most");
        let words = "a long description ".repeat(50);
        for n in 0..100 {
            skill(
                &dir.join("skills"),
                &format!("skill-{n:03}"),
                "",
                &words,
                "[permissions]\nbody = true",
            );
        }
        let bus = pai_bus::Bus::new(dir.join("bus")).unwrap();
        let server = Server::bind_private_for_test(
            &bus,
            SKILLS_CATALOG,
            SKILLS_CATALOG_TYPE,
            "skills",
            &[Writer::new("pai-cloud.service", "root")],
            cloud(),
        )
        .unwrap();
        serve(server, dir.join("skills"), Some(dir.join("skills-dev"))).unwrap();
        let mut client =
            Client::new_private(&bus, SKILLS_CATALOG, SKILLS_CATALOG_TYPE, "cloud").unwrap();
        let entries = list(&mut client).unwrap();
        assert_eq!(entries.len(), 100);
        assert!(serde_json::to_vec(&entries).unwrap().len() > 60_000);
        let _ = fs::remove_dir_all(dir);
    }

    /// The product's callers: `pai-cloud.service` as `pai`, first, and on a
    /// lamp (Linux, not the virtual lamp's container) no one else.
    #[test]
    fn only_pai_cloud_may_ask_on_a_lamp() {
        let callers = callers();
        assert_eq!(callers[0], Writer::new("pai-cloud.service", "pai"));
        if cfg!(target_os = "linux") && pai_env::var_os("LAMPOS_CONTAINER").is_none() {
            assert_eq!(callers.len(), 1);
        }
    }

    /// Over the bus: a caller the server names is answered, one it doesn't
    /// is refused, and the asker takes the answer only from the server it
    /// names (as [`SKILLS_CATALOG_SERVER`], root here): one from another
    /// unit is passed over, counted, and the ask has no answer.
    #[test]
    fn the_service_answers_its_caller_only_and_the_asker_its_server_only() {
        const SERVER: &[Writer] = &[Writer::new("pai-skills.service", "root")];
        let named = |unit: &str| Caller {
            pid: 1,
            uid: 0,
            unit: Some(unit.into()),
        };
        let cases = [
            ("asked", "pai-cloud.service", "pai-skills.service", true),
            ("refused", "pai-voice.service", "pai-skills.service", false),
            ("spoofed", "pai-cloud.service", "pai-eyes.service", false),
        ];
        for (name, asker, server, answered) in cases {
            let dir = place(name);
            let bus = pai_bus::Bus::new(dir.join("bus")).unwrap();
            skill(
                &dir.join("skills"),
                "peek",
                "",
                "Peeks.",
                "[permissions]\nbody = true",
            );
            let bound = Server::bind_private_for_test(
                &bus,
                SKILLS_CATALOG,
                SKILLS_CATALOG_TYPE,
                "skills",
                &[Writer::new("pai-cloud.service", "root")],
                named(asker),
            )
            .unwrap();
            serve(bound, dir.join("skills"), None).unwrap();
            let server: &'static str = server;
            let mut client = Client::new_private_from_naming(
                &bus,
                SKILLS_CATALOG,
                SKILLS_CATALOG_TYPE,
                "cloud",
                SERVER,
                Box::new(move |_| Some(named(server))),
            )
            .unwrap();
            let names = list(&mut client).map(|entries| {
                entries
                    .into_iter()
                    .map(|entry| entry.name)
                    .collect::<Vec<_>>()
            });
            assert_eq!(names, answered.then(|| vec!["peek".to_owned()]), "{name}");
            assert_eq!(client.refused(), u64::from(name == "spoofed"), "{name}");
            let _ = fs::remove_dir_all(dir);
        }
    }
}
