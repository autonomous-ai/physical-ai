//! What the voice keeps of the owner goes when memory forgets everything of them.
//!
//! `pai-mind` answers "forget everything about me" and asks memory and the eyes; the app asks
//! memory itself. Either way memory says whose it forgot (`memory/forgot`), and when that is the
//! owner, what this program keeps of them goes too: the place set in the app, their voice print,
//! the setup's kept journal, the made skills' undo keep, their notes and the ones just made, the
//! sessions the lamp started and, last, the name typed at setup, which is how the owner is told from
//! anybody else. Their reminders stay, as the mind tells them.
use serde_json::json;
use std::path::Path;

/// `person`'s everything was forgotten, as memory names them. On a thread of its own: files go and
/// other programs are asked. Nothing happens for anybody but the owner, for the room (`everyone`),
/// or for a forget that names nobody.
pub fn forgot(person: Option<&str>) {
    let Some(person) = person else {
        return;
    };
    // Read here, before the eyes' forget of the same face can empty it.
    let owners = crate::person::owner_ids();
    if !is_owner(person, &owners) {
        return;
    }
    let person = person.to_owned();
    let started = std::thread::Builder::new()
        .name("owner-forgot".into())
        .spawn(move || forget(&person, &owners));
    if let Err(error) = started {
        eprintln!("pai-voice: what is kept of the owner was not forgotten: {error}");
    }
}

fn is_owner(person: &str, owners: &[String]) -> bool {
    owners.iter().any(|owner| owner == person)
}

/// Each part's own forget; one that fails says so in the journal and leaves the others going.
fn forget(person: &str, owners: &[String]) {
    let emptied = || (json!({"forgotten": true}), true);
    let whose = Some(person);
    let made = Path::new(crate::made_skill::DIRECTORY);
    crate::owner_place::forget_if(
        Path::new(pai_msgs::owner_place::FILE),
        emptied(),
        whose,
        owners,
    );
    crate::owner_voice::forget_owner(emptied(), whose, owners);
    crate::setup_journal::forget_if(
        &pai_env::kept_journal(Path::new("/")),
        Path::new(crate::setup_journal::LINKS),
        Path::new(crate::setup_journal::BOOT_ID),
        emptied(),
        whose,
        owners,
    );
    crate::make_no_asks::forget_if(made, emptied(), whose, owners);
    crate::just_made::forget_if(emptied(), whose, owners);
    crate::made_skill::forget_all_notes_soon();
    if let Some(tasks) = pai_env::var_os(crate::agent_tasks::ENVIRONMENT) {
        crate::agent_tasks::forget_sessions_if(Path::new(&tasks), emptied(), whose, owners);
    }
    if let Some(name) = crate::person::path_from_environment().filter(|path| path.is_absolute()) {
        crate::person::forget_if(&name, emptied(), whose, owners);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The owner's forget, as memory tells it, takes the name typed at setup, and nobody else's
    /// does: a guest's, the room's, or one that names nobody.
    #[test]
    fn only_the_owners_forget_takes_what_is_kept_of_them() {
        let dir = std::env::temp_dir().join(format!("pai-owner-forgot-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("person");
        std::fs::write(&file, "Ada\n").unwrap();
        crate::person::set_for_test(Some(file.clone()));
        let owners = crate::person::owner_ids();
        let owner = crate::known_faces::memory_person("Ada");
        assert!(is_owner(&owner, &owners), "{owners:?}");
        for other in [None, Some("everyone"), Some("p-0123456789abcdef")] {
            forgot(other);
            assert!(!other.is_some_and(|other| is_owner(other, &owners)));
        }
        assert!(file.exists());
        let name = |person: &str| {
            let told = (json!({"forgotten": true}), true);
            crate::person::forget_if(&file, told, Some(person), &owners);
        };
        name("p-0123456789abcdef");
        assert!(file.exists());
        name(&owner);
        assert!(!file.exists());
        // Nothing left to know them by: the same forget again finds no owner.
        assert!(!is_owner(&owner, &crate::person::owner_ids()));
        crate::person::set_for_test(None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
