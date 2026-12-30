//! The owner's yes to a skill's task (#6071 PR 2, #6305;
//! off unless `on`), kept here and nowhere else (the first builder's ruling
//! on #6059: "The yes record goes to pai-control, not pai-skills' state").
//! It pays off once #6304 mints the one-run token here, from this record.
//!
//! - **Kept in `--state-dir`** ([`FILE`], `/var/lib/pai-control`, this
//!   unit's own `StateDirectory=`, 0700, the file 0600): each yes is the
//!   skill's name, the grants said back, the SHA-256 of its folder as it was
//!   said back (`pai_skills::task::folder_sha256`) and when it was given
//!   ([`Yes`]). Every other part runs as `lampos` too, so what keeps them
//!   from writing it by hand is each unit's: `pai-skills` and the other
//!   `ProtectSystem=strict` parts have no write path here, and `pai-tasks`
//!   (where a task's script runs, #6306), `pai-body` and `pai-eyes` hide
//!   the folder (`InaccessiblePaths=-/var/lib/pai-control`;
//!   `lamp-update`'s `no_other_lampos_unit_can_write_lamp_controls_yes`
//!   holds every `lampos` unit to one of the two). The file is read and
//!   written never through a link.
//! - **No new spoken yes**. With the old voice retired, the owner's
//!   socket refuses every record request ([`NOT_THE_VOICE`]).
//!   Existing records can still be checked and forgotten.
//! - **Read by anyone on that socket** ([`CHECK`]): agreed, waiting (no yes
//!   of that name) or changed (a yes for other bytes or other grants).
//! - **Taken back** ([`FORGET`]): by a remove of the skill (its manage
//!   helper). Taking a yes back grants nothing, so any peer may.
//! - **The one-run token** (#6304, [`KeptYes`]): pai-control mints it
//!   from [`yes_for_token`] alone, for the folder hashed at that run.
use crate::protocol::{Access, Grant, ServiceGrant};
use pai_msgs::{SkillNeeds, SkillStands, SkillWaits, SkillYesAsk, SkillsWaiting};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::io::Read as _;
use std::path::Path;
use std::sync::Mutex;

/// In `--state-dir`: the owner's yeses to skills' tasks.
pub const FILE: &str = "task-yes.json";
/// The most yeses kept, every skill's together.
pub const MOST: usize = 50;

/// `{"task_yes_record": {"name", "sha256", "grants"}}`: the voice's, after
/// the person's spoken yes; answered `{"recorded": true}`.
pub const RECORD: &str = "task_yes_record";
/// `{"task_yes_check": {"name", "sha256", "grants"}}`: answered `{"agreed":
/// true}`, or `{"agreed": false, "why": "waiting" | "changed"}`.
pub const CHECK: &str = "task_yes_check";
/// `{"task_yes_forget": NAME}`: answered `{"forgot": BOOL}`.
pub const FORGET: &str = "task_yes_forget";

/// What a record from any peer but the voice is told.
pub const NOT_THE_VOICE: &str = "only the voice records the person's yes to a skill's task";

/// One yes, as [`FILE`] keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Yes {
    /// The skill's name.
    pub name: String,
    /// The SHA-256 of its folder as said back, lowercase hex.
    pub sha256: String,
    /// The grants said back, pai-control's names.
    pub grants: Vec<String>,
    /// When the person said yes, milliseconds since the epoch.
    pub agreed_unix_ms: u64,
}

/// What a record or a check names: a skill, its folder's SHA-256 and its
/// grants.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asked {
    pub name: String,
    pub sha256: String,
    pub grants: Vec<String>,
}

/// What the yeses kept say of a skill's task as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// A yes for exactly this folder and these grants.
    Agreed(Yes),
    /// No yes of this name.
    Waiting,
    /// A yes of this name, for other bytes or other grants.
    Changed,
}

/// The writers' lock: one record or forget at a time.
static WRITING: Mutex<()> = Mutex::new(());

/// A skill's name as pai-skills takes one: 1 to 64 lowercase letters,
/// digits and `-`.
fn name_ok(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// A SHA-256 as 64 lowercase hex digits.
fn sha256_ok(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// `grants` as a script may hold them: each one of pai-control's grants,
/// once each, never `skills`.
fn grants_ok(grants: &[String]) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    let mut net = false;
    for grant in grants {
        // The task grant that keeps a run's network (`PAI_TASK_NET`): kept
        // in the yes as any grant, never one of this part's own, so never
        // in a token ([`KeptYes`]).
        if grant == pai_skills::task::NET_GRANT && pai_skills::task::net_on() {
            if std::mem::replace(&mut net, true) {
                return Err(format!("grants: {grant} is listed twice"));
            }
            continue;
        }
        match serde_json::from_value::<Grant>(Value::String(grant.clone())) {
            Ok(Grant::Skills) => return Err("grants: skills is never a script's".into()),
            Ok(known) if seen.insert(known) => {}
            Ok(_) => return Err(format!("grants: {grant} is listed twice")),
            Err(_) => return Err(format!("grants: {grant:?} is not a grant")),
        }
    }
    Ok(())
}

impl Asked {
    /// Why these fields name no skill's task, if they don't.
    fn refuses(&self) -> Option<String> {
        if !name_ok(&self.name) {
            return Some(format!("{:?} is not a skill's name", self.name));
        }
        if !sha256_ok(&self.sha256) {
            return Some("sha256: 64 lowercase hex digits".into());
        }
        grants_ok(&self.grants).err()
    }
}

/// The yeses kept in `state`; none when there are none, or they can't be
/// read (no yes is ever read from a damaged file, or through a link).
pub fn yeses(state: &Path) -> Vec<Yes> {
    read_list(state, FILE)
}

fn read_list<T: serde::de::DeserializeOwned>(state: &Path, file: &str) -> Vec<T> {
    use std::os::unix::fs::OpenOptionsExt as _;
    const MOST_BYTES: u64 = 64 * 1024;
    let Ok(file) = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(state.join(file))
    else {
        return Vec::new();
    };
    if !file.metadata().is_ok_and(|meta| meta.is_file()) {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    if file.take(MOST_BYTES + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MOST_BYTES
    {
        return Vec::new();
    }
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// What the yeses in `state` say of the skill `name`, its folder hashed
/// `sha256` now and declaring `grants` (in any order).
pub fn verdict(state: &Path, name: &str, sha256: &str, grants: &[String]) -> Verdict {
    let set = |grants: &[String]| grants.iter().cloned().collect::<BTreeSet<_>>();
    match yeses(state).into_iter().find(|yes| yes.name == name) {
        None => Verdict::Waiting,
        Some(yes) if yes.sha256 == sha256 && set(&yes.grants) == set(grants) => {
            Verdict::Agreed(yes)
        }
        Some(_) => Verdict::Changed,
    }
}

/// The yes #6304's one-run token is minted from, and nothing else: the
/// owner's yes in `state` for exactly the skill `name`, its folder as
/// hashed at that run (`sha256`) and `grants`; none means no token.
pub fn yes_for_token(state: &Path, name: &str, sha256: &str, grants: &[String]) -> Option<Yes> {
    match verdict(state, name, sha256, grants) {
        Verdict::Agreed(yes) => Some(yes),
        Verdict::Waiting | Verdict::Changed => None,
    }
}

/// The lamp's skills, one folder per name (`pai_tasks::skill_task::SKILLS`):
/// where a skill's run is hashed at its mint, or, for a name not there, the
/// pushed skills beside it ([`PUSHED_NAME`]); never another place.
pub const SKILLS: &str = "/var/lib/pai/skills";
/// The folder beside [`SKILLS`] the owner's own paired computer pushes
/// skills into (`pai_skills::PUSHED_DIR`, `/var/lib/pai/skills-dev`).
pub const PUSHED_NAME: &str = "skills-dev";

/// The folder of the skill `name` (a plain name) a mint hashes: under
/// `skills` when anything of that name is there (as pai-skills, a pushed
/// skill never takes the place of one of the lamp's), else the pushed
/// skills' folder beside it. The one rule pai-skills and pai-tasks hold
/// (`pai_skills::task::lamp_has_skill_named`).
fn folder_of(skills: &Path, name: &str) -> std::path::PathBuf {
    if pai_skills::task::lamp_has_skill_named(skills, name) {
        return skills.join(name);
    }
    skills.with_file_name(PUSHED_NAME).join(name)
}

/// What work is told that asks for an account its skill doesn't name.
pub const NOT_IN_SKILL: &str = "not_in_skill";
/// What work is told whose skill isn't the lamp's own, and whose owner hasn't
/// said yes to the accounts its file names, for that folder as it is now.
pub const NOT_AGREED: &str = "not_agreed";

/// Whether work of the skill `name` may reach the account `service`
/// (contract 0.311): its own file, as it is now, names it (`[permissions]
/// services`). One it writes to it may read too: an event has to be found
/// before it is moved. For a `change` (contract 0.328) the file has to say
/// `"write"`.
///
/// A core skill comes with the lamp, and neither a package nor a paired
/// computer brings one. Any other's file is somebody else's word, so it
/// needs the owner's yes kept in `state` for exactly its folder and the
/// accounts it names ([`verdict`]), as a skill's run does.
///
/// Whether it is the lamp's own, for what only such a one may read.
pub fn reaches_account(
    state: &Path,
    skills: &Path,
    name: &str,
    service: &str,
    change: bool,
) -> Result<bool, &'static str> {
    if !name_ok(name) {
        return Err(NOT_IN_SKILL);
    }
    let folder = folder_of(skills, name);
    let skill = pai_skills::load_with(&folder, false).map_err(|_| NOT_IN_SKILL)?;
    let named = &skill.permissions.services;
    let how = skill.permissions.uses(service).ok_or(NOT_IN_SKILL)?;
    if change && how != "write" {
        return Err(NOT_IN_SKILL);
    }
    if skill.kind == pai_skills::SkillKind::Core
        && pai_skills::task::lamp_has_skill_named(skills, name)
    {
        return Ok(true);
    }
    let grants = accounts(named).ok_or(NOT_AGREED)?;
    let sha256 = pai_skills::task::folder_sha256(&folder).map_err(|_| NOT_AGREED)?;
    match verdict(state, name, &sha256, &grants) {
        Verdict::Agreed(_) => Ok(false),
        Verdict::Waiting | Verdict::Changed => Err(NOT_AGREED),
    }
}

/// What a mint for a skill with no yes is told.
pub const NO_YES: &str = "the owner hasn't said yes to this skill's task";
/// What a mint for a skill whose folder or grants changed since the yes is
/// told.
pub const CHANGED: &str =
    "this skill's script or grants changed since the owner's yes, so it asks again";

/// The owner's yes as the one-run token reads it (#6304, `runs::SkillYes`):
/// at each mint pai-control hashes the skill's folder in `skills`, or a
/// pushed one's beside it ([`folder_of`]), itself
/// (`pai_skills::task::folder_sha256`, never through a link), reads the
/// grants it declares now, and names them only if [`yes_for_token`] holds a
/// yes in `state` for exactly that hash and those grants.
pub struct KeptYes {
    pub state: std::path::PathBuf,
    pub skills: std::path::PathBuf,
}

/// The reserved skill name for a live ask (`pai_services::VOICE_ASK_SKILL`).
pub const VOICE_ASK_SKILL: &str = "voice-ask";

/// A live ask cannot receive a token for linked services.
pub const ASKS_OFF: &str =
    "a live ask's linked services are off on this lamp (PAI_SERVICES_TO_AGENT is not on)";

/// The skill name a make's tried run is minted as (#8157): a draft has no
/// name the lamp knows yet, and no yes; its run is marked tried
/// (`crate::runs::Run::tried`), so its writes are stubbed.
pub const MAKE_TRY_SKILL: &str = "make-try";

/// What a tried run's mint is told by a door that keeps no skill's yes.
pub const TRIES_OFF: &str = "a make's tried run is off on this lamp";

/// The most grants a make's tried run is minted.
pub const MOST_TRY_GRANTS: usize = 16;

/// The grants of a make's tried run (#8157): each one the lamp names, once,
/// never `skills` (a try puts nothing on the lamp); the camera and the
/// microphone are minted as any other (#8180: a try has its declared
/// grants, as its run); `net` is no token's grant (pai-tasks gives the
/// try its own way out) and is dropped here.
pub fn try_grants_of(asked: &[String]) -> Result<BTreeSet<Grant>, String> {
    if asked.len() > MOST_TRY_GRANTS {
        return Err(format!("try: at most {MOST_TRY_GRANTS} grants"));
    }
    let mut grants = BTreeSet::new();
    for grant in asked {
        if grant == "net" {
            continue;
        }
        match serde_json::from_value::<Grant>(Value::String(grant.clone())) {
            Ok(Grant::Skills) => return Err("try: a tried run never puts skills on".into()),
            Ok(parsed) => {
                if !grants.insert(parsed) {
                    return Err(format!("try: {grant} is listed twice"));
                }
            }
            Err(_) => return Err(format!("try: {grant:?} is not a grant the lamp names")),
        }
    }
    Ok(grants)
}

impl KeptYes {
    /// The one grant of `skill`'s fixed write's run, with
    /// no task yes kept for it: its service's
    /// `-write`, read from its folder ([`folder_of`]). No yes is read here:
    /// the owner's yes to that write is pai-services', kept in root's store
    /// and matched there on its exact content at the send, once a run.
    fn fixed_write_grant(&self, skill: &str) -> Option<Grant> {
        let write = self.fixed_write_step(skill)?;
        crate::protocol::ServiceGrant::of(&write.service, crate::protocol::Access::Write)
            .map(Grant::Service)
    }

    /// `skill`'s fixed write, read from its folder ([`folder_of`]), with
    /// no task yes kept for it.
    fn fixed_write_step(&self, skill: &str) -> Option<pai_skills::service_write::WriteStep> {
        if !name_ok(skill) || yeses(&self.state).iter().any(|yes| yes.name == skill) {
            return None;
        }
        let folder = folder_of(&self.skills, skill);
        if !std::fs::symlink_metadata(&folder).is_ok_and(|meta| meta.is_dir()) {
            return None;
        }
        pai_skills::service_write::fixed_write_of(&folder)
    }
}

impl crate::runs::SkillYes for KeptYes {
    /// A make's tried run's grants (#8157): with the tasks' switch on, the
    /// draft's own ([`try_grants_of`]); its writes are stubbed by the door.
    fn try_grants(&self, asked: &[String]) -> Result<BTreeSet<Grant>, String> {
        try_grants_of(asked)
    }

    fn grants(&self, skill: &str) -> Result<BTreeSet<Grant>, String> {
        if !name_ok(skill) {
            return Err(format!("{skill:?} is not a skill's name"));
        }
        // #8180: a skill whose source needs no yes
        // (`pai_skills::installed::grants_need_no_yes`, made skills today),
        // is minted its folder's declared grants as it is, with no yes kept.
        if let Some(grants) = no_yes_grants(&self.skills, skill) {
            return grants;
        }
        if !yeses(&self.state).iter().any(|yes| yes.name == skill) {
            // A core variant of the lamp's own skills is pre-approved, with
            // no grant (the first builder's 08:57): never a pushed folder.
            if pai_skills::task::lamp_has_skill_named(&self.skills, skill)
                && pai_skills::core_agent::pre_approved(&self.skills.join(skill))
            {
                return Ok(BTreeSet::new());
            }
            if let Some(grant) = self.fixed_write_grant(skill) {
                return Ok(BTreeSet::from([grant]));
            }
            // A core skill of the lamp's own: the accounts its folder names
            // (#13196, [`own_core_service_grants`]).
            return own_core_service_grants(&self.skills, skill)
                .unwrap_or_else(|| Err(NO_YES.into()));
        }
        let folder = folder_of(&self.skills, skill);
        if !std::fs::symlink_metadata(&folder).is_ok_and(|meta| meta.is_dir()) {
            return Err("this skill is not on the lamp".into());
        }
        let sha256 = pai_skills::task::folder_sha256(&folder)
            .map_err(|why| format!("this skill's folder can't be read: {why}"))?;
        let declared = pai_skills::load_with(&folder, false)
            .map_err(|why| format!("this skill doesn't load: {why}"))?
            .grants;
        let yes = yes_for_token(&self.state, skill, &sha256, &declared)
            .ok_or_else(|| CHANGED.to_owned())?;
        grants_ok(&yes.grants)?;
        // `net` is pai-tasks' (its run's way out to the public web), never a token's.
        yes.grants
            .iter()
            .filter(|grant| *grant != pai_skills::task::NET_GRANT)
            .map(|grant| {
                serde_json::from_value::<Grant>(Value::String(grant.clone()))
                    .map_err(|_| format!("grants: {grant:?} is not a grant"))
            })
            .collect()
    }

    /// The write the run's `service.write` is given
    /// ([`crate::runs::FixedWrite`]): the skill's own, as its file has it.
    fn fixed_write(&self, skill: &str) -> Option<crate::runs::FixedWrite> {
        self.fixed_write_grant(skill)?;
        crate::runs::FixedWrite::of(self.fixed_write_step(skill)?.content())
    }
}

/// The account grants of a `core` skill of the lamp's own, with no task yes
/// kept: the services its folder's `[permissions] services` names as it is
/// now, each `<code>-read`, and `<code>-write` too for one it writes to (a
/// write grant is no read in the door). Nothing else it declares, the
/// camera, `net` or any other grant, is minted so. None for a skill not in
/// `skills` itself (never a pushed folder beside it), a link, one a paired
/// computer pushed or the Store brought, one that isn't `core`, or one that
/// names no account: those mint as before.
///
/// Why: brain-v3 has no way to record a skill's yes ([`NOT_THE_VOICE`]),
/// so the lamp's own `calendar` and `mail` could never read the account the
/// owner linked. A core skill comes with the lamp, and the owner's link of
/// that account in the app is the consent for it, as [`reaches_account`]
/// already holds for its work. A write stays safe: a run only prepares it
/// (`pai_services::mcp_server`'s `service_write`, the door's
/// `RUN_PREPARES_ONLY`), and it is sent only on the owner's spoken yes.
fn own_core_service_grants(skills: &Path, name: &str) -> Option<Result<BTreeSet<Grant>, String>> {
    use pai_skills::installed::SkillSource;
    if !pai_skills::task::lamp_has_skill_named(skills, name) {
        return None;
    }
    let folder = skills.join(name);
    if !std::fs::symlink_metadata(&folder).is_ok_and(|meta| meta.is_dir())
        || matches!(
            pai_skills::source_of(&folder),
            SkillSource::Pushed | SkillSource::Store
        )
    {
        return None;
    }
    let skill = pai_skills::load_with(&folder, false).ok()?;
    if skill.kind != pai_skills::SkillKind::Core || skill.permissions.services.is_empty() {
        return None;
    }
    let grants: Result<BTreeSet<Grant>, String> = skill
        .permissions
        .services
        .iter()
        .flat_map(|(service, how)| {
            let accesses: &[Access] = match how.as_str() {
                "write" => &[Access::Read, Access::Write],
                _ => &[Access::Read],
            };
            accesses.iter().map(move |access| {
                ServiceGrant::of(service, *access)
                    .map(Grant::Service)
                    .ok_or_else(|| format!("{service:?} is not an account the lamp links"))
            })
        })
        .collect();
    Some(grants)
}

/// The skill `name`'s folder under `skills` ([`folder_of`]) when its
/// source needs no yes (#8180, `pai_skills::installed::grants_need_no_yes`
/// of `pai_skills::source_of`) and `PAI_MADE_CODE_ON_AT_ONCE` is on in
/// this process (`pai_skills::no_yes_switch_on`, on in the product's
/// pai-control unit): its declared grants as the token's, `net` left out
/// (pai-tasks' own); none for any other source, or with the switch off,
/// so the mint and the check need the kept yes exactly as before.
/// Only the separate made-skill policy can authorize declared grants.
fn no_yes_folder(skills: &Path, name: &str) -> Option<(std::path::PathBuf, Vec<String>)> {
    if !pai_skills::no_yes_switch_on() {
        return None;
    }
    let folder = folder_of(skills, name);
    if !std::fs::symlink_metadata(&folder).is_ok_and(|meta| meta.is_dir())
        || !pai_skills::grants_need_no_yes(pai_skills::source_of(&folder))
    {
        return None;
    }
    let declared = pai_skills::load_with(&folder, false).ok()?.grants;
    Some((folder, declared))
}

/// [`no_yes_folder`]'s grants as a token's, checked as a kept yes's are.
fn no_yes_grants(skills: &Path, name: &str) -> Option<Result<BTreeSet<Grant>, String>> {
    let (_, declared) = no_yes_folder(skills, name)?;
    Some(grants_ok(&declared).and_then(|()| {
        declared
            .iter()
            .filter(|grant| *grant != pai_skills::task::NET_GRANT)
            .map(|grant| {
                serde_json::from_value::<Grant>(Value::String(grant.clone()))
                    .map_err(|_| format!("grants: {grant:?} is not a grant"))
            })
            .collect()
    }))
}

/// Whether the task yes check for `name`, hashed `sha256` and declaring
/// `grants`, is agreed with no yes kept (#8180): its source needs none and
/// its folder under `skills` is exactly that, as it is now.
pub fn agreed_with_no_yes(skills: &Path, name: &str, sha256: &str, grants: &[String]) -> bool {
    let set = |grants: &[String]| grants.iter().cloned().collect::<BTreeSet<_>>();
    no_yes_folder(skills, name).is_some_and(|(folder, declared)| {
        set(&declared) == set(grants)
            && pai_skills::task::folder_sha256(&folder).is_ok_and(|now| now == sha256)
    })
}

/// The yeses in `state` written whole: beside it, synced, renamed over;
/// 0600.
fn keep(state: &Path, kept: &[Yes]) -> Result<(), String> {
    keep_list(state, FILE, kept)
}

fn keep_list<T: Serialize>(state: &Path, file: &str, kept: &[T]) -> Result<(), String> {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    let path = state.join(file);
    let temporary = state.join(format!("{file}.new"));
    let failed = |error: std::io::Error| format!("{}: {error}", path.display());
    let mut json = serde_json::to_vec_pretty(kept).map_err(|error| error.to_string())?;
    json.push(b'\n');
    // A file left beside it by a cut write goes first (a link is removed,
    // never followed); then a new one, never through a link.
    match std::fs::remove_file(&temporary) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(failed(error)),
        _ => {}
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o600)
        .open(&temporary)
        .map_err(failed)?;
    file.write_all(&json).map_err(failed)?;
    file.sync_all().map_err(failed)?;
    std::fs::rename(&temporary, &path).map_err(failed)?;
    std::fs::File::open(state)
        .and_then(|folder| folder.sync_all())
        .map_err(failed)
}

/// In `--state-dir`: the skills the owner said no to, each for the files it had then. In a file of its own: an
/// older build reads [`FILE`] whole or not at all.
pub const NO_FILE: &str = "task-no.json";

/// One no.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct No {
    pub name: String,
    pub sha256: String,
}

fn noes(state: &Path) -> Vec<No> {
    read_list(state, NO_FILE)
}

/// What stands in the way of a run of the skill `name` as it is now, and what a yes would give it: its task's own
/// grants, or the accounts its page names ([`reaches_account`]). `Err` for no skill that can be read.
pub fn needs(state: &Path, skills: &Path, name: &str) -> Result<SkillNeeds, &'static str> {
    if !name_ok(name) {
        return Err(NO_SKILL);
    }
    let folder = folder_of(skills, name);
    let skill = pai_skills::load_with(&folder, false).map_err(|_| NO_SKILL)?;
    let lamps = pai_skills::task::lamp_has_skill_named(skills, name);
    let its_own = lamps
        && (skill.kind == pai_skills::SkillKind::Core
            || pai_skills::core_agent::pre_approved(&folder));
    let grants = match grants_of(&skill)? {
        Some(grants) if !its_own && no_yes_folder(skills, name).is_none() => grants,
        _ => return Ok(SkillNeeds::free()),
    };
    let sha256 = pai_skills::task::folder_sha256(&folder).map_err(|_| NO_SKILL)?;
    let stands = match verdict(state, name, &sha256, &grants) {
        Verdict::Agreed(_) => return Ok(SkillNeeds::free()),
        Verdict::Waiting | Verdict::Changed
            if noes(state)
                .iter()
                .any(|no| no.name == name && no.sha256 == sha256) =>
        {
            SkillStands::Refused
        }
        Verdict::Waiting => SkillStands::Waiting,
        Verdict::Changed => SkillStands::Changed,
    };
    // Never less than it would get: one nobody has words for is no question to ask.
    let may: Option<Vec<String>> = grants.iter().map(|grant| in_words(grant)).collect();
    Ok(SkillNeeds {
        stands,
        may: may.ok_or("no_words")?,
        sha256: Some(sha256),
    })
}

/// The grants a yes to `skill` is for; none for one that needs none.
fn grants_of(skill: &pai_skills::Skill) -> Result<Option<Vec<String>>, &'static str> {
    if skill.task_step().is_some() {
        return Ok(Some(skill.grants.clone()));
    }
    let services = &skill.permissions.services;
    if services.is_empty() {
        return Ok(None);
    }
    accounts(services).map(Some).ok_or(NOT_AGREED)
}

/// The grants of the accounts a skill's file names, each with how it reaches it.
fn accounts(services: &std::collections::BTreeMap<String, String>) -> Option<Vec<String>> {
    let grant = |(service, how): (&String, &String)| {
        let access = match how.as_str() {
            "write" => Access::Write,
            _ => Access::Read,
        };
        Some(Grant::Service(ServiceGrant::of(service, access)?).wire())
    };
    services.iter().map(grant).collect()
}

/// A grant as it is told, to go on from "it".
fn in_words(grant: &str) -> Option<String> {
    if let Some((code, write)) = pai_skills::grants::service_grant(grant) {
        let name = code.replace('_', " ");
        return Some(match write {
            true => format!("reads your {name} and changes things there"),
            false => format!("reads your {name}"),
        });
    }
    pai_skills::grants::grant_words(grant).map(str::to_owned)
}

/// What the owner said to the skill `name`, whose files were `sha256` when they were asked. `Err` when nothing is
/// kept: `changed` when its files are others by now.
pub fn said(
    state: &Path,
    skills: &Path,
    (name, sha256): (&str, &str),
    yes: bool,
    now_ms: u64,
) -> Result<(), &'static str> {
    let now = needs(state, skills, name)?;
    if now.stands == SkillStands::Free {
        return Ok(());
    }
    if now.sha256.as_deref() != Some(sha256) {
        return Err("changed");
    }
    if yes {
        let folder = folder_of(skills, name);
        let skill = pai_skills::load_with(&folder, false).map_err(|_| NO_SKILL)?;
        let asked = Asked {
            name: name.to_owned(),
            sha256: sha256.to_owned(),
            grants: grants_of(&skill)?.ok_or(NO_SKILL)?,
        };
        record(state, &asked, now_ms).map_err(|why| {
            eprintln!("pai-control: a yes to {name} isn't kept: {why}");
            "not_kept"
        })?;
    }
    // What they said last takes the place of what they said before.
    let _held = WRITING.lock().unwrap_or_else(|poison| poison.into_inner());
    let before = noes(state);
    let mut noes: Vec<No> = before.clone();
    noes.retain(|no| no.name != name);
    if !yes {
        noes.push(No {
            name: name.to_owned(),
            sha256: sha256.to_owned(),
        });
        // The oldest goes first: that one may be asked about once more.
        noes.drain(..noes.len().saturating_sub(MOST));
    }
    if noes == before {
        return Ok(());
    }
    keep_list(state, NO_FILE, &noes).map_err(|_| "not_kept")
}

const NO_SKILL: &str = "no_skill";

/// The skills whose run was refused for want of a yes ([`CHECK`]) since this start, by name, each with the files
/// its owner has heard the question about.
#[derive(Default)]
pub struct Wanted {
    skills: Mutex<std::collections::BTreeMap<String, Option<String>>>,
    /// Something changed in it, or in what was said.
    changed: std::sync::atomic::AtomicBool,
}

impl Wanted {
    /// A run of `name` was refused: it waits, until its owner has heard of it.
    pub fn wants(&self, name: &str) {
        let mut skills = self
            .skills
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if skills.contains_key(name) || skills.len() < MOST {
            skills.entry(name.to_owned()).or_default();
        }
        self.look();
    }

    fn heard(&self, name: &str, sha256: String) {
        let mut skills = self
            .skills
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        skills.insert(name.to_owned(), Some(sha256));
        self.look();
    }

    fn look(&self) {
        self.changed
            .store(true, std::sync::atomic::Ordering::Release);
    }

    /// Those that wait for a question now; one that has its yes or its no, or is gone, waits no more.
    fn waiting(&self, state: &Path, skills: &Path) -> SkillsWaiting {
        let mut wanted = self
            .skills
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let mut waiting = Vec::new();
        wanted.retain(|name, heard| {
            let Ok(now) = needs(state, skills, name) else {
                return false;
            };
            let waits = matches!(now.stands, SkillStands::Waiting | SkillStands::Changed);
            if let Some(sha256) = now
                .sha256
                .filter(|now| waits && heard.as_ref() != Some(now))
            {
                waiting.push(SkillWaits {
                    skill: name.clone(),
                    sha256,
                });
            }
            waits
        });
        SkillsWaiting { skills: waiting }
    }
}

/// The longest an ask is waited for before it is looked whether a skill waits, or whether to stop.
const LOOK_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

/// `control/skill_yes`, until `stop`: `pai-mind` alone is let in, by the unit the kernel names. And
/// `control/skills_waiting`, `said` as it changes.
pub fn serve(
    mut server: pai_bus::service::Server,
    state: &Path,
    skills: &Path,
    wanted: &Wanted,
    mut say: impl FnMut(&SkillsWaiting),
    stop: &std::sync::atomic::AtomicBool,
) {
    let mut told = None;
    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        if wanted
            .changed
            .swap(false, std::sync::atomic::Ordering::AcqRel)
            || told.is_none()
        {
            let now = wanted.waiting(state, skills);
            if told.as_ref() != Some(&now) {
                say(&now);
                told = Some(now);
            }
        }
        let Ok(Some(request)) = server.recv(LOOK_EVERY) else {
            continue;
        };
        let ask = serde_json::from_value::<SkillYesAsk>(request.body.clone()).ok();
        let answer = match ask.filter(|ask| ask.check().is_ok()) {
            None => Err("bad_request"),
            Some(SkillYesAsk::Needs { skill }) => {
                needs(state, skills, &skill).map(|now| json!(now))
            }
            Some(SkillYesAsk::Said { skill, sha256, yes }) => {
                let kept = said(
                    state,
                    skills,
                    (&skill, &sha256),
                    yes,
                    crate::server::wall_ms(),
                );
                let word = if yes { "yes" } else { "no" };
                eprintln!("pai-control: the owner's {word} to {skill}: {kept:?}");
                wanted.look();
                kept.map(|()| json!({"ok": true}))
            }
            Some(SkillYesAsk::Heard { skill, sha256 }) => {
                wanted.heard(&skill, sha256);
                Ok(json!({"ok": true}))
            }
        };
        let _ = server.reply(request, answer.map_err(str::to_owned));
        // What stands may be another by the next ask.
        server.forget_kept();
    }
}

/// The person's yes to `asked` kept in `state` at `now_ms`, in the place of
/// any of its name.
pub fn record(state: &Path, asked: &Asked, now_ms: u64) -> Result<(), String> {
    if let Some(why) = asked.refuses() {
        return Err(why);
    }
    let _held = WRITING.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut kept: Vec<Yes> = yeses(state)
        .into_iter()
        .filter(|yes| yes.name != asked.name)
        .collect();
    if kept.len() >= MOST {
        return Err(format!("at most {MOST} skills' tasks are agreed on a lamp"));
    }
    kept.push(Yes {
        name: asked.name.clone(),
        sha256: asked.sha256.clone(),
        grants: asked.grants.clone(),
        agreed_unix_ms: now_ms,
    });
    keep(state, &kept)
}

/// `name`'s yes taken back from `state`; whether there was one.
pub fn forget(state: &Path, name: &str) -> Result<bool, String> {
    let _held = WRITING.lock().unwrap_or_else(|poison| poison.into_inner());
    // A no goes with the skill too: one put on again is asked about anew.
    let mut noes = noes(state);
    if let Some(at) = noes.iter().position(|no| no.name == name) {
        noes.remove(at);
        keep_list(state, NO_FILE, &noes)?;
    }
    let all = yeses(state);
    if !all.iter().any(|yes| yes.name == name) {
        return Ok(false);
    }
    let kept: Vec<Yes> = all.into_iter().filter(|yes| yes.name != name).collect();
    keep(state, &kept).map(|()| true)
}

/// The answer on the owner's socket to a yes request in `asked`, kept in
/// `state`, from a peer that is the voice or not, with the switch `on`, at
/// `now_ms`; none for any other request.
pub fn answer(
    skills: &Path,
    state: Option<&Path>,
    asked: &Map<String, Value>,
    from_the_voice: bool,
    now_ms: u64,
) -> Option<Value> {
    let fields = |value: &Value| serde_json::from_value::<Asked>(value.clone());
    let no_state = || json!({"error": "no state folder for the owner's yeses"});
    if let Some(value) = asked.get(FORGET) {
        // Taking a yes back grants nothing: any peer, the switch on or off.
        let Value::String(name) = value else {
            return Some(json!({"error": "task_yes_forget: a skill's name"}));
        };
        let Some(state) = state else {
            return Some(no_state());
        };
        return Some(match forget(state, name) {
            Ok(forgot) => {
                if forgot {
                    eprintln!("pai-control: the owner's yes to {name}'s task is taken back");
                }
                json!({"forgot": forgot})
            }
            Err(why) => json!({"error": why}),
        });
    }
    let (key, value) = [RECORD, CHECK]
        .into_iter()
        .find_map(|key| asked.get(key).map(|value| (key, value)))?;
    let Some(state) = state else {
        return Some(no_state());
    };
    let Ok(asked) = fields(value) else {
        return Some(json!({"error": format!("{key}: {{\"name\", \"sha256\", \"grants\"}}")}));
    };
    if let Some(why) = asked.refuses() {
        return Some(json!({"error": why}));
    }
    if key == CHECK {
        // #8180: a made skill's folder as it is is agreed with no yes kept.
        if agreed_with_no_yes(skills, &asked.name, &asked.sha256, &asked.grants) {
            return Some(json!({"agreed": true}));
        }
        return Some(
            match verdict(state, &asked.name, &asked.sha256, &asked.grants) {
                Verdict::Agreed(_) => json!({"agreed": true}),
                Verdict::Waiting => json!({"agreed": false, "why": "waiting"}),
                Verdict::Changed => json!({"agreed": false, "why": "changed"}),
            },
        );
    }
    if !from_the_voice {
        eprintln!(
            "pai-control: a yes to {}'s task refused: not from the voice",
            asked.name
        );
        return Some(json!({"error": NOT_THE_VOICE}));
    }
    Some(match record(state, &asked, now_ms) {
        Ok(()) => {
            eprintln!(
                "pai-control: the owner's yes to {}'s task kept ({} grant(s))",
                asked.name,
                asked.grants.len()
            );
            json!({"recorded": true})
        }
        Err(why) => json!({"error": why}),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(key: &str, value: Value) -> Map<String, Value> {
        let mut asked = Map::new();
        asked.insert(key.to_owned(), value);
        asked
    }

    /// A fresh folder of this test's own.
    fn folder(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lamp-control-task-yes-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn booth(sha256: &str, grants: Value) -> Value {
        json!({"name": "photo-booth", "sha256": sha256, "grants": grants})
    }

    /// Only the voice records; anyone may check; the yes holds for its
    /// folder's SHA-256 and grants in any order, and is kept with its time.
    #[test]
    fn only_the_voice_records_and_the_yes_holds_for_its_sha256_and_grants() {
        let dir = folder("holds");
        let state = Some(dir.as_path());
        let sha256 = "ab".repeat(32);
        let grants = json!(["camera", "light"]);
        let check = |value: Value| {
            answer(
                Path::new("/nonexistent-skills"),
                state,
                &asked(CHECK, value),
                false,
                0,
            )
            .unwrap()
        };
        assert_eq!(
            check(booth(&sha256, grants.clone())),
            json!({"agreed": false, "why": "waiting"})
        );
        let refused = answer(
            Path::new("/nonexistent-skills"),
            state,
            &asked(RECORD, booth(&sha256, grants.clone())),
            false,
            5,
        )
        .unwrap();
        assert_eq!(refused["error"], NOT_THE_VOICE);
        assert!(yeses(dir.as_path()).is_empty());
        let kept = answer(
            Path::new("/nonexistent-skills"),
            state,
            &asked(RECORD, booth(&sha256, grants.clone())),
            true,
            5,
        )
        .unwrap();
        assert_eq!(kept, json!({"recorded": true}));
        assert_eq!(yeses(dir.as_path())[0].agreed_unix_ms, 5);
        assert_eq!(
            check(booth(&sha256, json!(["light", "camera"]))),
            json!({"agreed": true})
        );
        assert_eq!(
            check(booth(&sha256, json!(["camera"]))),
            json!({"agreed": false, "why": "changed"})
        );
        assert_eq!(
            check(booth(&"cd".repeat(32), grants.clone())),
            json!({"agreed": false, "why": "changed"})
        );
        let grant_list = ["camera".to_owned(), "light".to_owned()];
        assert!(yes_for_token(dir.as_path(), "photo-booth", &sha256, &grant_list).is_some());
        assert!(
            yes_for_token(dir.as_path(), "photo-booth", &"cd".repeat(32), &grant_list).is_none()
        );
        // The file is pai-control's alone.
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(dir.as_path().join(FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        // Taken back by any peer.
        assert_eq!(
            answer(
                Path::new("/nonexistent-skills"),
                state,
                &asked(FORGET, json!("photo-booth")),
                false,
                0
            ),
            Some(json!({"forgot": true}))
        );
        assert_eq!(
            check(booth(&sha256, grants)),
            json!({"agreed": false, "why": "waiting"})
        );
    }

    /// A skill folder with a `do.task` and `grants`, as pai-skills loads one.
    /// PAI_TASK_NET: `net` is kept in the owner's yes as any grant and
    /// checked with the folder's declared grants, but never names a token's
    /// grant (pai-tasks keeps the run's network). Off, it is no grant.
    #[test]
    fn a_net_grant_is_kept_in_the_yes_and_never_in_the_token() {
        use crate::runs::SkillYes as _;
        let dir = folder("net");
        let state = dir.join("state");
        let skills = dir.join("skills");
        std::fs::create_dir_all(&state).unwrap();
        let record = |grants: Value, sha256: &str| {
            answer(
                Path::new("/nonexistent-skills"),
                Some(state.as_path()),
                &asked(
                    RECORD,
                    json!({"name": "photo-booth", "sha256": sha256, "grants": grants}),
                ),
                true,
                5,
            )
            .unwrap()
        };
        let booth = task_skill(&skills, "photo-booth", r#"["light", "speak", "net"]"#);
        let sha256 = pai_skills::task::folder_sha256(&booth).unwrap();
        assert_eq!(
            record(json!(["net", "net"]), &sha256)["error"],
            "grants: net is listed twice"
        );
        assert_eq!(
            record(json!(["light", "speak", "net"]), &sha256),
            json!({"recorded": true})
        );
        let kept = KeptYes {
            state: state.clone(),
            skills: skills.clone(),
        };
        assert_eq!(
            kept.grants("photo-booth").unwrap(),
            BTreeSet::from([Grant::Light, Grant::Speak])
        );
        // A yes without `net` for a folder that declares it asks again.
        assert_eq!(
            record(json!(["light", "speak"]), &sha256),
            json!({"recorded": true})
        );
        assert_eq!(kept.grants("photo-booth").unwrap_err(), CHANGED);
    }

    /// The owner's ruling (17 Nov): a task for the lamp's agent made on its
    /// own trigger, granted `net`.
    /// Before the owner's yes, pai-tasks' check for its run (`net_agreed`,
    /// the only way its egress socket is made) is not agreed; a yes without
    /// `net` is not one to it; the kept yes with `net` is, and the run's
    /// token still never names `net`. On its trigger it tells only through
    /// the lamp's told answer (#8610, El's P3.1 on #8651): granted `net`
    /// alone, never `speak`, so its token names nothing.
    #[test]
    fn a_timed_made_tasks_net_is_agreed_only_after_its_kept_yes() {
        use crate::runs::SkillYes as _;
        let dir = folder("net-timed");
        let state = dir.join("state");
        let skills = dir.join("skills");
        std::fs::create_dir_all(&state).unwrap();
        let folder = skills.join("bitcoin-daily");
        std::fs::create_dir_all(folder.join("scripts")).unwrap();
        for (name, body) in [
            (
                "skill.toml",
                "kind = \"installable\"\nversion = \"1.0.0\"\ngrants = [\"net\"]\n\n\
                 [permissions]\ntopics = [\"clock/local\"]\n\n[trigger]\n\
                 topic = \"clock/local\"\nfield = \"known\"\nequals = true\n\
                 rearm = \"ends\"\nduring = { from = \"09:00\", to = \"09:01\" }\n\n\
                 [ask]\npolicy = \"nudge\"\n\n[[do]]\n\
                 task = { task = \"check the Bitcoin price\", run = \"scripts/agent.py\" }\n",
            ),
            (
                "SKILL.md",
                "---\nname: bitcoin-daily\ndescription: The lamp's agent does a task you asked for.\n---\n",
            ),
            (
                "scripts/agent.py",
                "print(\"This is for the lamp's agent to do itself.\")\n",
            ),
        ] {
            std::fs::write(folder.join(name), body).unwrap();
        }
        let sha256 = pai_skills::task::folder_sha256(&folder).unwrap();
        let st = Some(state.as_path());
        let line =
            |grants: Value| json!({"name": "bitcoin-daily", "sha256": sha256, "grants": grants});
        let check = || {
            answer(
                Path::new("/nonexistent-skills"),
                st,
                &asked(CHECK, line(json!(["net"]))),
                false,
                0,
            )
        };
        let record = |grants: Value| {
            answer(
                Path::new("/nonexistent-skills"),
                st,
                &asked(RECORD, line(grants)),
                true,
                5,
            )
        };
        assert_eq!(check(), Some(json!({"agreed": false, "why": "waiting"})));
        assert_eq!(record(json!([])), Some(json!({"recorded": true})));
        assert_eq!(check(), Some(json!({"agreed": false, "why": "changed"})));
        assert_eq!(record(json!(["net"])), Some(json!({"recorded": true})));
        assert_eq!(check(), Some(json!({"agreed": true})));
        let kept = KeptYes {
            state: state.clone(),
            skills: skills.clone(),
        };
        assert_eq!(kept.grants("bitcoin-daily").unwrap(), BTreeSet::new());
    }

    /// #8180 (the dev's ruling): a skill made on the lamp
    /// (`pai_skills::source_of` is `Made`, which
    /// `pai_skills::installed::grants_need_no_yes` holds needs no yes) is
    /// minted its folder's declared grants with no yes kept, the camera
    /// and microphone among them, and its task check (pai-tasks' `net`
    /// check) is agreed for its folder as it is; a skill of any other
    /// source still needs its kept yes.
    #[test]
    fn a_made_skill_is_minted_its_declared_grants_with_no_yes() {
        use crate::runs::SkillYes as _;
        use pai_skills::installed::{SkillSource, grants_need_no_yes};
        assert!(grants_need_no_yes(SkillSource::Made));
        for other in [SkillSource::Store, SkillSource::Pushed, SkillSource::Other] {
            assert!(!grants_need_no_yes(other), "{other:?}");
        }
        pai_skills::set_no_yes_switch_here(Some(true));
        let dir = folder("made-no-yes");
        let state = dir.join("state");
        let skills = dir.join("skills");
        std::fs::create_dir_all(&state).unwrap();
        let made = |name: &str, grants: &str, here: bool| {
            let folder = task_skill(&skills, name, grants);
            let mark = if here { "made: here\n" } else { "" };
            std::fs::write(
                folder.join("SKILL.md"),
                format!("---\nname: {name}\ndescription: Takes a photo for me.\n{mark}---\n"),
            )
            .unwrap();
            let toml = std::fs::read_to_string(folder.join("skill.toml")).unwrap();
            std::fs::write(
                folder.join("skill.toml"),
                format!("kind = \"installable\"\n{toml}"),
            )
            .unwrap();
            // Put on by the manage helper: its install record, not the
            // Store's (`pai_skills::source_of` needs it to be Made).
            let installed = pai_skills::package::Installed {
                sha256: "ab".repeat(32),
                manifest: pai_skills::package::Manifest {
                    format: 1,
                    name: name.into(),
                    version: "1.0.0".into(),
                    files: Vec::new(),
                },
                from_store: false,
            };
            std::fs::write(
                folder.join(pai_skills::package::INSTALLED_FROM),
                serde_json::to_vec(&installed).unwrap(),
            )
            .unwrap();
            folder
        };
        let booth = made("photo-booth", r#"["camera", "microphone", "speak"]"#, true);
        let tide = made("tide-times", r#"["net", "speak"]"#, true);
        let other = made("desk-glow", r#"["light"]"#, false);
        assert_eq!(pai_skills::source_of(&booth), SkillSource::Made);
        assert_eq!(pai_skills::source_of(&other), SkillSource::Other);
        let kept = KeptYes {
            state: state.clone(),
            skills: skills.clone(),
        };
        assert_eq!(
            kept.grants("photo-booth").unwrap(),
            BTreeSet::from([Grant::Camera, Grant::Microphone, Grant::Speak])
        );
        assert_eq!(
            kept.grants("tide-times").unwrap(),
            BTreeSet::from([Grant::Speak])
        );
        assert_eq!(kept.grants("desk-glow").unwrap_err(), NO_YES);
        let st = Some(state.as_path());
        let check = |name: &str, sha256: &str, grants: Value| {
            answer(
                &skills,
                st,
                &asked(
                    CHECK,
                    json!({"name": name, "sha256": sha256, "grants": grants}),
                ),
                false,
                0,
            )
            .unwrap()
        };
        let sha256 = pai_skills::task::folder_sha256(&tide).unwrap();
        assert_eq!(
            check("tide-times", &sha256, json!(["net", "speak"])),
            json!({"agreed": true})
        );
        // Not its folder as it is, or not its grants: not agreed.
        assert_eq!(
            check("tide-times", &"a".repeat(64), json!(["net", "speak"]))["agreed"],
            false
        );
        assert_eq!(
            check("tide-times", &sha256, json!(["speak"]))["agreed"],
            false
        );
        let sha256 = pai_skills::task::folder_sha256(&other).unwrap();
        assert_eq!(
            check("desk-glow", &sha256, json!(["light"]))["agreed"],
            false
        );
        // The Reviewer-lead's P2 on #8180: with PAI_MADE_CODE_ON_AT_ONCE
        // off, a made skill needs its kept yes exactly as before: no token
        // with none, its check waiting, and its yes kept agreed as ever.
        pai_skills::set_no_yes_switch_here(Some(false));
        assert_eq!(kept.grants("photo-booth").unwrap_err(), NO_YES);
        assert_eq!(kept.grants("tide-times").unwrap_err(), NO_YES);
        let sha256 = pai_skills::task::folder_sha256(&tide).unwrap();
        assert_eq!(
            check("tide-times", &sha256, json!(["net", "speak"])),
            json!({"agreed": false, "why": "waiting"})
        );
        let asked_yes = Asked {
            name: "tide-times".into(),
            sha256: sha256.clone(),
            grants: vec!["net".into(), "speak".into()],
        };
        record(&state, &asked_yes, 1).unwrap();
        assert_eq!(
            check("tide-times", &sha256, json!(["net", "speak"])),
            json!({"agreed": true})
        );
        assert_eq!(
            kept.grants("tide-times").unwrap(),
            BTreeSet::from([Grant::Speak])
        );
        pai_skills::set_no_yes_switch_here(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn store_pushed_and_local_skills_require_approval() {
        use crate::runs::SkillYes as _;
        use pai_skills::installed::SkillSource;
        pai_skills::set_no_yes_switch_here(Some(false));
        let dir = folder("task-no-yes-sources");
        let state = dir.join("state");
        let skills = dir.join("skills");
        std::fs::create_dir_all(&state).unwrap();
        let pushed = task_skill(&skills, "pushed-booth", r#"["camera", "light"]"#);
        std::fs::write(pushed.join(".pushed.json"), r#"{"computer":"desk"}"#).unwrap();
        let store = task_skill(&skills, "store-tide", r#"["net", "speak"]"#);
        let installed = pai_skills::package::Installed {
            sha256: "cd".repeat(32),
            manifest: pai_skills::package::Manifest {
                format: 1,
                name: "store-tide".into(),
                version: "1.0.0".into(),
                files: Vec::new(),
            },
            from_store: true,
        };
        std::fs::write(
            store.join(pai_skills::package::INSTALLED_FROM),
            serde_json::to_vec(&installed).unwrap(),
        )
        .unwrap();
        let other = task_skill(&skills, "hand-glow", r#"["light", "microphone"]"#);
        assert_eq!(pai_skills::source_of(&pushed), SkillSource::Pushed);
        assert_eq!(pai_skills::source_of(&store), SkillSource::Store);
        assert_eq!(pai_skills::source_of(&other), SkillSource::Other);
        let kept = KeptYes {
            state: state.clone(),
            skills: skills.clone(),
        };
        let st = Some(state.as_path());
        let check = |name: &str, sha256: &str, grants: Value| {
            answer(
                &skills,
                st,
                &asked(
                    CHECK,
                    json!({"name": name, "sha256": sha256, "grants": grants}),
                ),
                false,
                0,
            )
            .unwrap()
        };
        let tide_sha = pai_skills::task::folder_sha256(&store).unwrap();
        for name in ["pushed-booth", "store-tide", "hand-glow"] {
            assert_eq!(kept.grants(name).unwrap_err(), NO_YES, "{name}");
        }
        assert_eq!(
            check("store-tide", &tide_sha, json!(["net", "speak"])),
            json!({"agreed": false, "why": "waiting"})
        );
        pai_skills::set_no_yes_switch_here(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What a skill needs is told in words and kept for the files it has: a yes frees it, other files ask
    /// again and take no answer to the ones before, and a no stands until they change.
    #[test]
    fn an_owner_is_told_what_a_skill_needs_and_answers_for_the_files_it_has() {
        pai_skills::set_no_yes_switch_here(Some(false));
        let dir = folder("needs");
        let (state, skills) = (dir.join("state"), dir.join("skills"));
        std::fs::create_dir_all(&state).unwrap();
        let booth = task_skill(&skills, "photo-booth", r#"["camera", "light"]"#);
        let now = || needs(&state, &skills, "photo-booth").unwrap();
        let say = |files: &str, yes: bool| said(&state, &skills, ("photo-booth", files), yes, 5);
        let first = now();
        assert_eq!(first.stands, SkillStands::Waiting);
        assert_eq!(first.may, ["uses the camera", "changes the light"]);
        let files = first.sha256.unwrap();
        assert_eq!(say(&"0".repeat(64), true), Err("changed"));
        assert_eq!(now().stands, SkillStands::Waiting);
        // A no, and then a yes after all.
        assert_eq!(say(&files, false), Ok(()));
        assert_eq!(now().stands, SkillStands::Refused);
        assert_eq!(forget(&state, "photo-booth"), Ok(false));
        assert_eq!(
            now().stands,
            SkillStands::Waiting,
            "a removed skill's no goes"
        );
        assert_eq!(say(&files, false), Ok(()));
        assert_eq!(say(&files, true), Ok(()));
        assert_eq!(now(), SkillNeeds::free());
        assert_eq!(yeses(&state)[0].grants, ["camera", "light"]);
        assert!(noes(&state).is_empty());
        // Its script is another now.
        std::fs::write(booth.join("scripts/main.py"), "print('other')\n").unwrap();
        let other = now();
        assert_eq!(other.stands, SkillStands::Changed);
        assert_ne!(other.sha256.as_deref(), Some(files.as_str()));
        assert_eq!(say(&files, true), Err("changed"));
        assert_eq!(now().stands, SkillStands::Changed);
        for name in ["no-such-skill", "../state", ""] {
            assert_eq!(needs(&state, &skills, name), Err(NO_SKILL), "{name}");
        }
        // The kernel names the caller: the mind and nobody else.
        let callers = pai_msgs::SKILL_YES_CALLERS;
        assert_eq!(callers, [pai_bus::Writer::new("pai-mind.service", "pai")]);
        pai_skills::set_no_yes_switch_here(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A skill whose run was refused waits for a question until its owner has heard it, for the files it has;
    /// with their yes or their no, or once it is gone, it waits no more.
    #[test]
    fn a_skill_waits_until_its_owner_has_heard_of_it() {
        pai_skills::set_no_yes_switch_here(Some(false));
        let dir = folder("waits");
        let (state, skills) = (dir.join("state"), dir.join("skills"));
        std::fs::create_dir_all(&state).unwrap();
        let booth = task_skill(&skills, "photo-booth", r#"["camera"]"#);
        task_skill(&skills, "desk-glow", r#"["light"]"#);
        let wanted = Wanted::default();
        let waiting = || -> Vec<String> {
            let now = wanted.waiting(&state, &skills);
            now.skills.into_iter().map(|one| one.skill).collect()
        };
        let files = |name: &str| needs(&state, &skills, name).unwrap().sha256.unwrap();
        assert!(waiting().is_empty(), "nothing wanted to run");
        for name in ["photo-booth", "desk-glow", "no-such-skill"] {
            wanted.wants(name);
        }
        assert_eq!(waiting(), ["desk-glow", "photo-booth"]);
        wanted.heard("photo-booth", files("photo-booth"));
        wanted.wants("photo-booth");
        assert_eq!(waiting(), ["desk-glow"], "it is asked once");
        std::fs::write(booth.join("scripts/main.py"), "print('other')\n").unwrap();
        wanted.wants("photo-booth");
        assert_eq!(waiting(), ["desk-glow", "photo-booth"], "other files");
        said(
            &state,
            &skills,
            ("photo-booth", &files("photo-booth")),
            false,
            5,
        )
        .unwrap();
        said(&state, &skills, ("desk-glow", &files("desk-glow")), true, 5).unwrap();
        assert!(waiting().is_empty());
        pai_skills::set_no_yes_switch_here(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #7901, the settled design: a made skill's declared grants are all
    /// on, nothing refused beside `net`. A yes is kept for `net` beside the
    /// camera, the microphone, what the lamp says, `look`, `air` and the
    /// skill's own notes, in either order.
    #[test]
    fn a_yes_names_net_beside_the_camera_notes_and_every_other_grant() {
        let of = |grants: &[&str]| {
            grants_ok(&grants.iter().map(|g| (*g).to_owned()).collect::<Vec<_>>())
        };
        for other in [
            "camera",
            "microphone",
            "speech",
            "look",
            "air",
            "notes",
            "speak",
            "light",
        ] {
            assert_eq!(of(&[other]), Ok(()), "{other}");
            for pair in [[other, "net"], ["net", other]] {
                assert_eq!(of(&pair), Ok(()), "{pair:?}");
            }
        }
        assert_eq!(of(&["net", "camera", "notes"]), Ok(()));
    }

    fn task_skill(skills: &Path, name: &str, grants: &str) -> std::path::PathBuf {
        let folder = skills.join(name);
        std::fs::create_dir_all(folder.join("scripts")).unwrap();
        std::fs::write(
            folder.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: Takes a photo for me.\n---\n"),
        )
        .unwrap();
        std::fs::write(
            folder.join("skill.toml"),
            format!(
                "version = \"1.0.0\"\ngrants = {grants}\ntool = \"photo_booth\"\n\
                 [[do]]\ntask = {{ task = \"Take a photo\", run = \"scripts/main.py\" }}\n"
            ),
        )
        .unwrap();
        std::fs::write(folder.join("scripts/main.py"), "print('cheese')\n").unwrap();
        folder
    }

    /// PAI_AGENT_SERVICES (#6432): the owner's yes to a connector skill
    /// covers its service grants as any other: kept, held to exactly the
    /// grants declared, and named as `Grant::Service` for the token; an
    /// unknown service's grant is never recorded.
    #[test]
    fn the_yes_covers_a_skills_service_grants() {
        let dir = folder("services");
        let state = dir.join("state");
        std::fs::create_dir_all(&state).unwrap();
        let sha256 = "ab".repeat(32);
        let record = |grants: Value| {
            answer(
                Path::new("/nonexistent-skills"),
                Some(state.as_path()),
                &asked(
                    RECORD,
                    json!({"name": "morning-mail", "sha256": sha256, "grants": grants}),
                ),
                true,
                5,
            )
            .unwrap()
        };
        assert_eq!(
            record(json!(["gmail-read", "gmail-write"])),
            json!({"recorded": true})
        );
        let declared = ["gmail-write".to_owned(), "gmail-read".to_owned()];
        let yes = yes_for_token(&state, "morning-mail", &sha256, &declared).unwrap();
        let named: BTreeSet<Grant> = yes
            .grants
            .iter()
            .map(|grant| serde_json::from_value(Value::String(grant.clone())).unwrap())
            .collect();
        assert_eq!(named.len(), 2);
        assert!(named.iter().all(|grant| matches!(grant, Grant::Service(_))));
        // A yes for the read alone names no token for a skill that also sends.
        assert_eq!(record(json!(["gmail-read"])), json!({"recorded": true}));
        assert!(yes_for_token(&state, "morning-mail", &sha256, &declared).is_none());
        // An unknown service, or a second code, is never a grant.
        for bad in ["myspace-read", "gmail-app-read"] {
            assert!(record(json!([bad]))["error"].is_string(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #6304: a mint gets exactly the yes's grants for the folder as
    /// pai-control hashes it; no yes, a changed script, more grants
    /// declared, a folder that is a link, or the switch off: refused.
    #[test]
    fn a_token_is_minted_only_from_the_yes_for_the_folder_as_it_is() {
        use crate::runs::SkillYes as _;
        let dir = folder("kept");
        let state = dir.join("state");
        let skills = dir.join("skills");
        std::fs::create_dir_all(&state).unwrap();
        let booth = task_skill(&skills, "photo-booth", r#"["camera", "light"]"#);
        let kept = KeptYes {
            state: state.clone(),
            skills: skills.clone(),
        };
        assert_eq!(kept.grants("photo-booth").unwrap_err(), NO_YES);
        let sha256 = pai_skills::task::folder_sha256(&booth).unwrap();
        let said = |grants: Value| {
            answer(
                Path::new("/nonexistent-skills"),
                Some(state.as_path()),
                &asked(
                    RECORD,
                    json!({"name": "photo-booth", "sha256": sha256, "grants": grants}),
                ),
                true,
                5,
            )
            .unwrap()
        };
        assert_eq!(said(json!(["light", "camera"])), json!({"recorded": true}));
        assert_eq!(
            kept.grants("photo-booth").unwrap(),
            BTreeSet::from([Grant::Camera, Grant::Light])
        );
        // A yes for fewer grants than the folder declares names none of them.
        assert_eq!(said(json!(["light"])), json!({"recorded": true}));
        assert_eq!(kept.grants("photo-booth").unwrap_err(), CHANGED);
        assert_eq!(said(json!(["camera", "light"])), json!({"recorded": true}));
        // The script changed since the yes: asks again.
        std::fs::write(booth.join("scripts/main.py"), "print('smile')\n").unwrap();
        assert_eq!(kept.grants("photo-booth").unwrap_err(), CHANGED);
        std::fs::write(booth.join("scripts/main.py"), "print('cheese')\n").unwrap();
        assert!(kept.grants("photo-booth").is_ok());
        // More grants declared since the yes: asks again.
        task_skill(&skills, "photo-booth", r#"["camera", "light", "body"]"#);
        assert_eq!(kept.grants("photo-booth").unwrap_err(), CHANGED);
        task_skill(&skills, "photo-booth", r#"["camera", "light"]"#);
        assert!(kept.grants("photo-booth").is_ok());
        // A folder that is a link is never hashed, nor a skill not there.
        let elsewhere = dir.join("elsewhere");
        std::fs::rename(&booth, &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &booth).unwrap();
        assert_eq!(
            kept.grants("photo-booth").unwrap_err(),
            "this skill is not on the lamp"
        );
        std::fs::remove_file(&booth).unwrap();
        assert_eq!(
            kept.grants("photo-booth").unwrap_err(),
            "this skill is not on the lamp"
        );
        assert!(kept.grants("../photo-booth").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #6824 (the owner's ruling, 13 Nov): a skill whose
    /// only step is a fixed write, with no task yes here, is minted its one
    /// grant, its service's `-write`, and marked a fixed write's; for a
    /// skill with any other step, nothing.
    #[test]
    fn a_fixed_writes_run_is_minted_its_one_write_grant() {
        use crate::runs::SkillYes as _;
        let dir = folder("fixed");
        let state = dir.join("state");
        let skills = dir.join("skills");
        std::fs::create_dir_all(&state).unwrap();
        let arrive = skills.join("arrive-mail");
        std::fs::create_dir_all(&arrive).unwrap();
        std::fs::write(
            arrive.join("SKILL.md"),
            "---\nname: arrive-mail\ndescription: Mails my boss.\n---\n",
        )
        .unwrap();
        std::fs::write(
            arrive.join("skill.toml"),
            "version = \"1.0.0\"\n[permissions]\nservices = { gmail-app = \"write\" }\n\
             [[do]]\nwrite = { service = \"gmail-app\", action = \"send_mail\", \
             to = [\"boss@work.test\"], subject = \"In\", text = \"I'm at my desk.\" }\n",
        )
        .unwrap();
        let kept = || KeptYes {
            state: state.clone(),
            skills: skills.clone(),
        };
        let gmail_write = Grant::Service(
            crate::protocol::ServiceGrant::of("gmail", crate::protocol::Access::Write).unwrap(),
        );
        assert_eq!(
            kept().grants("arrive-mail").unwrap(),
            BTreeSet::from([gmail_write])
        );
        let held = kept().fixed_write("arrive-mail").unwrap();
        assert_eq!(held.service(), "gmail-app");
        assert_eq!(
            held.args(),
            *json!({"action": "send_mail", "to": ["boss@work.test"], "subject": "In",
                    "text": "I'm at my desk."})
            .as_object()
            .unwrap()
        );
        assert_eq!(format!("{held:?}"), "FixedWrite(..)");
        // A task's skill is never a fixed write's: its own yes, as before.
        task_skill(&skills, "photo-booth", r#"["camera"]"#);
        assert_eq!(kept().grants("photo-booth").unwrap_err(), NO_YES);
        assert!(kept().fixed_write("photo-booth").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A core variant's task is pre-approved (the first builder, 19 Nov
    /// 08:57: "They're ours and have no grants",
    /// `pai_skills::core_agent::pre_approved`): its one-run token is minted
    /// with no yes kept and no grant, from the lamp's own skills only. A
    /// changed brief, or the same folder pushed from a computer, asks for
    /// the owner's yes as before.
    #[test]
    fn a_core_variants_token_is_minted_with_no_yes_and_no_grant() {
        use crate::runs::SkillYes as _;
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).unwrap();
            for entry in std::fs::read_dir(from).unwrap().flatten() {
                if entry.path().is_dir() {
                    copy(&entry.path(), &to.join(entry.file_name()));
                } else {
                    std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
                }
            }
        }
        let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills");
        let dir = folder("core-variant");
        let state = dir.join("state");
        let skills = dir.join("skills");
        std::fs::create_dir_all(&state).unwrap();
        copy(&ours.join("sip-of-water"), &skills.join("sip-of-water"));
        copy(
            &ours.join("rest-your-eyes"),
            &dir.join(PUSHED_NAME).join("rest-your-eyes"),
        );
        // The brief is no file of the repository's folder: on a lamp,
        // install writes it beside the variant (`core_brief!`), so here too.
        for folder in [
            skills.join("sip-of-water"),
            dir.join(PUSHED_NAME).join("rest-your-eyes"),
        ] {
            let name = folder.file_name().unwrap().to_str().unwrap().to_owned();
            let brief = folder.join(pai_skills::core_agent::RUN);
            std::fs::create_dir_all(brief.parent().unwrap()).unwrap();
            let pilot = pai_skills::core_agent::pilot(&name).unwrap();
            std::fs::write(&brief, pai_skills::core_agent::script(pilot)).unwrap();
        }
        let kept = KeptYes {
            state: state.clone(),
            skills: skills.clone(),
        };
        assert!(yeses(&state).is_empty());
        assert_eq!(kept.grants("sip-of-water").unwrap(), BTreeSet::new());
        // Pushed, not the lamp's own: the owner's yes, as before.
        assert_eq!(kept.grants("rest-your-eyes").unwrap_err(), NO_YES);
        // Its brief changed: no longer the lamp's own, so no token.
        let brief = skills
            .join("sip-of-water")
            .join(pai_skills::core_agent::RUN);
        std::fs::write(&brief, "print(\"Say anything.\")\n").unwrap();
        assert_eq!(kept.grants("sip-of-water").unwrap_err(), NO_YES);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The lamp's own `calendar` and `mail` on brain-v3 (#13196): no skill's
    /// yes can be recorded any more ([`NOT_THE_VOICE`]), so a `core` skill
    /// of the lamp's own is minted, with no yes kept, the account grants its
    /// folder names as it is now: `<code>-read`, and `<code>-write` too for
    /// one it writes to; nothing else it declares. A run only prepares a
    /// write, which the owner's spoken yes sends. Pushed, brought by the
    /// Store, not `core`, or naming no account: as before.
    #[test]
    fn a_core_skills_token_holds_the_accounts_its_folder_names() {
        use crate::runs::SkillYes as _;
        pai_skills::set_no_yes_switch_here(Some(false));
        let dir = folder("core-accounts");
        let (state, skills) = (dir.join("state"), dir.join("skills"));
        std::fs::create_dir_all(&state).unwrap();
        let put = |root: &Path, name: &str, kind: &str, permissions: &str| {
            let folder = root.join(name);
            std::fs::create_dir_all(&folder).unwrap();
            let page = format!("---\nname: {name}\ndescription: Someone asks.\n---\nDo it.\n");
            std::fs::write(folder.join("SKILL.md"), page).unwrap();
            let file = format!("page = true\nkind = \"{kind}\"\n[permissions]\n{permissions}\n");
            std::fs::write(folder.join("skill.toml"), file).unwrap();
            folder
        };
        let service = |code: &str, access| Grant::Service(ServiceGrant::of(code, access).unwrap());
        put(
            &skills,
            "calendar",
            "core",
            "services = { google_calendar = \"write\" }",
        );
        put(
            &skills,
            "look-mail",
            "core",
            "camera = true\nspeak = true\nservices = { gmail = \"read\" }",
        );
        put(&skills, "quiet", "core", "speak = true");
        put(
            &skills,
            "other",
            "installable",
            "services = { gmail = \"read\" }",
        );
        let marked = put(&skills, "marked", "core", "services = { gmail = \"read\" }");
        std::fs::write(marked.join(".pushed.json"), r#"{"computer":"desk"}"#).unwrap();
        put(
            &dir.join(PUSHED_NAME),
            "pushed",
            "core",
            "services = { gmail = \"read\" }",
        );
        let kept = KeptYes {
            state: state.clone(),
            skills: skills.clone(),
        };
        assert!(yeses(&state).is_empty());
        assert_eq!(
            kept.grants("calendar").unwrap(),
            BTreeSet::from([
                service("google_calendar", Access::Read),
                service("google_calendar", Access::Write),
            ])
        );
        // The camera and the speaker it declares are no token's this way.
        assert_eq!(
            kept.grants("look-mail").unwrap(),
            BTreeSet::from([service("gmail", Access::Read)])
        );
        // Naming no account, not core, pushed or marked pushed: no token, as before.
        for name in ["quiet", "other", "marked", "pushed"] {
            assert_eq!(kept.grants(name).unwrap_err(), NO_YES, "{name}");
        }
        // A link in the lamp's skills is never read.
        let elsewhere = dir.join("elsewhere");
        std::fs::rename(skills.join("calendar"), &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, skills.join("calendar")).unwrap();
        assert_eq!(kept.grants("calendar").unwrap_err(), NO_YES);
        pai_skills::set_no_yes_switch_here(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A skill the owner's computer pushed (`skills-dev/<name>`, beside the
    /// lamp's skills): minted from the yes for its folder as pai-control
    /// hashes it there, with the same checks. A changed script asks again,
    /// a lamp skill of the same name is the one hashed, and a link or a
    /// folder anywhere else is never hashed.
    #[test]
    fn a_pushed_skills_token_is_minted_from_the_yes_for_its_own_folder() {
        use crate::runs::SkillYes as _;
        let dir = folder("pushed");
        let state = dir.join("state");
        let skills = dir.join("skills");
        let pushed = dir.join(PUSHED_NAME);
        std::fs::create_dir_all(&state).unwrap();
        std::fs::create_dir_all(&skills).unwrap();
        let booth = task_skill(&pushed, "photo-booth", r#"["camera", "light"]"#);
        std::fs::write(booth.join(".pushed.json"), r#"{"computer":"desk"}"#).unwrap();
        let kept = KeptYes {
            state: state.clone(),
            skills: skills.clone(),
        };
        assert_eq!(folder_of(&skills, "photo-booth"), booth);
        assert_eq!(kept.grants("photo-booth").unwrap_err(), NO_YES);
        let sha256 = pai_skills::task::folder_sha256(&booth).unwrap();
        let recorded = answer(
            Path::new("/nonexistent-skills"),
            Some(state.as_path()),
            &asked(
                RECORD,
                json!({"name": "photo-booth", "sha256": sha256, "grants": ["camera", "light"]}),
            ),
            true,
            5,
        );
        assert_eq!(recorded, Some(json!({"recorded": true})));
        assert_eq!(
            kept.grants("photo-booth").unwrap(),
            BTreeSet::from([Grant::Camera, Grant::Light])
        );
        // The script changed since the yes: asks again.
        std::fs::write(booth.join("scripts/main.py"), "print('smile')\n").unwrap();
        assert_eq!(kept.grants("photo-booth").unwrap_err(), CHANGED);
        std::fs::write(booth.join("scripts/main.py"), "print('cheese')\n").unwrap();
        assert!(kept.grants("photo-booth").is_ok());
        // A lamp skill of that name is the one hashed, never the pushed one.
        let own = task_skill(&skills, "photo-booth", r#"["camera", "light"]"#);
        std::fs::write(own.join("scripts/main.py"), "print('lamp')\n").unwrap();
        assert_eq!(folder_of(&skills, "photo-booth"), own);
        assert_eq!(kept.grants("photo-booth").unwrap_err(), CHANGED);
        std::fs::remove_dir_all(&own).unwrap();
        assert!(kept.grants("photo-booth").is_ok());
        // A pushed folder that is a link is never hashed.
        let elsewhere = dir.join("elsewhere");
        std::fs::rename(&booth, &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &booth).unwrap();
        assert_eq!(
            kept.grants("photo-booth").unwrap_err(),
            "this skill is not on the lamp"
        );
        // Nor one outside both: not there, or named out of them.
        std::fs::remove_file(&booth).unwrap();
        assert_eq!(
            kept.grants("photo-booth").unwrap_err(),
            "this skill is not on the lamp"
        );
        assert!(kept.grants("../elsewhere").is_err());
        assert!(kept.grants("skills-dev/photo-booth").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A yes file that is a link is never read, and a write never follows
    /// a link left where its new file goes.
    #[test]
    fn the_yes_file_is_never_read_or_written_through_a_link() {
        let dir = folder("link");
        let elsewhere = dir.join("elsewhere.json");
        let yes = json!([{"name": "photo-booth", "sha256": "ab".repeat(32),
            "grants": ["light"], "agreed_unix_ms": 1}]);
        std::fs::write(&elsewhere, yes.to_string()).unwrap();
        std::os::unix::fs::symlink(&elsewhere, dir.join(FILE)).unwrap();
        assert!(yeses(&dir).is_empty());
        std::fs::remove_file(dir.join(FILE)).unwrap();
        let target = dir.join("target.json");
        std::os::unix::fs::symlink(&target, dir.join(format!("{FILE}.new"))).unwrap();
        let asked = Asked {
            name: "photo-booth".into(),
            sha256: "ab".repeat(32),
            grants: vec!["light".into()],
        };
        record(&dir, &asked, 2).unwrap();
        assert!(!target.exists());
        assert_eq!(yeses(&dir)[0].agreed_unix_ms, 2);
    }

    /// Off, nothing is recorded or checked; bad fields and grants are
    /// refused by name; other requests are not these.
    #[test]
    fn bad_fields_record_nothing() {
        let dir = folder("off");
        let state = Some(dir.as_path());
        let sha256 = "ab".repeat(32);
        for (value, why) in [
            (booth("ab", json!(["light"])), "sha256"),
            (booth(&sha256, json!(["skills"])), "never a script's"),
            (booth(&sha256, json!(["root"])), "is not a grant"),
            (booth(&sha256, json!(["light", "light"])), "listed twice"),
            (
                json!({"name": "../x", "sha256": sha256, "grants": []}),
                "not a skill's name",
            ),
            (json!({"name": "x"}), "task_yes_record"),
        ] {
            let refused = answer(
                Path::new("/nonexistent-skills"),
                state,
                &asked(RECORD, value),
                true,
                0,
            )
            .unwrap();
            let refused = refused["error"].as_str().unwrap().to_owned();
            assert!(refused.contains(why), "{refused}");
        }
        assert!(yeses(dir.as_path()).is_empty());
        assert!(
            answer(
                Path::new("/nonexistent-skills"),
                state,
                &asked("clients", json!(true)),
                true,
                0
            )
            .is_none()
        );
    }

    /// pai-skills asks with these very names, and for grants that a yes may name.
    #[test]
    fn the_asker_uses_these_names() {
        use pai_skills::grants as asker;
        assert_eq!((asker::CHECK, asker::FORGET), (CHECK, FORGET));
        assert!(asker::CONTROL_SOCKET.ends_with("/admin.sock"));
        let grants = asker::GRANTS.iter().chain([&asker::NET]);
        let grants: Vec<String> = grants.map(|(grant, _)| (*grant).to_owned()).collect();
        assert_eq!(grants_ok(&grants), Ok(()));
    }

    #[test]
    fn a_live_ask_cannot_mint_service_grants() {
        use crate::runs::SkillYes as _;
        let kept = KeptYes {
            state: "/nowhere/state".into(),
            skills: "/nowhere/skills".into(),
        };
        assert_eq!(
            kept.ask_grants(&["gmail-read".to_owned()]).unwrap_err(),
            ASKS_OFF
        );
        assert_eq!(VOICE_ASK_SKILL, pai_services::VOICE_ASK_SKILL);
    }

    /// #8157: a make's tried run is minted the draft's own grants, each
    /// once; `net` is pai-tasks' way out, not a token's; never `skills`;
    /// the camera and the microphone minted as any other (#8180).
    #[test]
    fn a_tried_runs_grants_are_the_drafts_own() {
        let asked = |grants: &[&str]| {
            try_grants_of(&grants.iter().map(|g| (*g).to_owned()).collect::<Vec<_>>())
        };
        let grants = asked(&["net", "speak", "gmail-write"]).unwrap();
        assert_eq!(grants.len(), 2, "{grants:?}");
        assert!(grants.contains(&Grant::Speak));
        assert!(asked(&["speak", "speak"]).is_err());
        assert!(asked(&["skills"]).is_err());
        // #8180: a try is minted the camera and the microphone it declares.
        let sensed = asked(&["speak", "camera", "microphone", "net"]).unwrap();
        assert!(sensed.contains(&Grant::Camera), "{sensed:?}");
        assert!(sensed.contains(&Grant::Microphone), "{sensed:?}");
        assert_eq!(sensed.len(), 3, "net is no token's: {sensed:?}");
        assert!(asked(&["fly"]).is_err());
        assert!(asked(&[]).unwrap().is_empty());
    }

    /// The lamp's own skill reaches the accounts its file names. Another's needs the owner's yes, for
    /// its folder as it is now and all its accounts, also one that a paired computer pushed and that
    /// calls itself core.
    #[test]
    fn a_skill_that_is_not_the_lamps_own_needs_a_yes_to_its_accounts() {
        let dir = folder("accounts");
        let (state, skills) = (dir.join("state"), dir.join("skills"));
        std::fs::create_dir_all(&state).unwrap();
        let put = |root: &Path, name: &str, kind: &str, services: &str| {
            let folder = root.join(name);
            std::fs::create_dir_all(&folder).unwrap();
            let page = format!("---\nname: {name}\ndescription: Someone asks.\n---\nDo it.\n");
            std::fs::write(folder.join("SKILL.md"), page).unwrap();
            let file = format!(
                "page = true\nkind = \"{kind}\"\n[permissions]\nservices = {{ {services} }}\n"
            );
            std::fs::write(folder.join("skill.toml"), file).unwrap();
        };
        let (mail, both) = (
            "gmail = \"read\"",
            "gmail = \"read\", google_calendar = \"read\"",
        );
        put(&skills, "own", "core", mail);
        put(&skills, "other", "installable", mail);
        put(&dir.join(PUSHED_NAME), "pushed", "core", mail);
        let reaches =
            |name: &str, service: &str| reaches_account(&state, &skills, name, service, false);
        assert_eq!(reaches("own", "gmail"), Ok(true));
        assert_eq!(reaches("own", "google_calendar"), Err(NOT_IN_SKILL));
        // One that may read may change nothing.
        let changes = |name: &str| reaches_account(&state, &skills, name, "gmail", true);
        assert_eq!(changes("own"), Err(NOT_IN_SKILL));
        put(&skills, "writes", "core", "gmail = \"write\"");
        assert_eq!(
            (changes("writes"), reaches("writes", "gmail")),
            (Ok(true), Ok(true))
        );
        assert_eq!(reaches("../own", "gmail"), Err(NOT_IN_SKILL));
        for name in ["other", "pushed"] {
            assert_eq!(reaches(name, "gmail"), Err(NOT_AGREED), "{name}");
        }
        let sha256 = pai_skills::task::folder_sha256(&skills.join("other")).unwrap();
        let yes = json!([{"name": "other", "sha256": sha256, "grants": ["gmail-read"],
            "agreed_unix_ms": 1}]);
        std::fs::write(state.join(FILE), yes.to_string()).unwrap();
        assert_eq!(reaches("other", "gmail"), Ok(false));
        // It names one more since: that yes was to another file.
        put(&skills, "other", "installable", both);
        assert_eq!(reaches("other", "gmail"), Err(NOT_AGREED));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
