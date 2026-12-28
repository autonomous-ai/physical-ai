//! Contract 0.298. Neither the author nor the agent supplies a manifest,
//! a destination path, a grant, or a file other than the page.
use super::*;
use serde_json::{Value, json};

const MARKER: &str = ".personal-page";
/// The app's limit for an uploaded SKILL.md, before JSON escaping.
const PAGE_BYTES: usize = 64 * 1024;
pub(super) const LINE_BYTES: u64 = 6 * PAGE_BYTES as u64 + ASKED_MOST;

pub(super) const WAITING: &str = ".waiting-for-key";
pub(super) const WHY: &str =
    "This skill is saved but off. It needs a private key before it can run.";

struct Page {
    name: String,
    description: String,
    time: Option<pai_msgs::SkillTime>,
    only_when_asked: bool,
}

/// Read the writer's fields together. The manifest and receipt use this same answer.
fn read_page(page: &str, uploaded: bool) -> Result<Page, String> {
    // Direct uploads keep the ordinary SKILL.md format and cannot set an alarm.
    if uploaded {
        let (name, description, _) = crate::front_matter(page)?;
        return Ok(Page {
            name,
            description,
            time: None,
            only_when_asked: false,
        });
    }
    const WHY: &str = "I couldn't save the skill's time. Please clarify when it should run.";
    // A loose reading can lose a condition and leave an unconditional alarm.
    // Check the writer's whole header, with the same exact keys the loader reads.
    let (header, rest) = crate::page_header(page)?;
    if !rest.starts_with('\n') {
        return Err(WHY.into());
    }
    let mut fields = std::collections::BTreeMap::new();
    for line in header.lines().filter(|line| !line.trim().is_empty()) {
        let (key, value) = line.split_once(':').ok_or(WHY)?;
        let value = value.trim();
        if !matches!(key, "name" | "description" | "schedule" | "when")
            || value.is_empty()
            || fields.insert(key, value).is_some()
        {
            return Err(WHY.into());
        }
    }
    let time: Option<pai_msgs::SkillTime> =
        serde_json::from_str(fields.get("schedule").ok_or(WHY)?).map_err(|_| WHY)?;
    if let Some(when) = fields.get("when")
        && (time.is_some()
            || crate::checked_when(
                Some(when.to_string()),
                crate::WHEN_PICKED_MOST_BYTES,
                "SKILL.md's",
            )
            .is_none())
    {
        return Err(WHY.into());
    }
    if let Some(time) = &time {
        pai_schedule::time::skill_when(time).map_err(|_| WHY)?;
    }
    Ok(Page {
        name: fields
            .get("name")
            .ok_or("SKILL.md's front matter has no name")?
            .to_string(),
        description: fields
            .get("description")
            .ok_or("SKILL.md's front matter has no description")?
            .to_string(),
        only_when_asked: time.is_none() && !fields.contains_key("when"),
        time,
    })
}

pub(super) fn change(
    root: &Path,
    state: &Path,
    dev: &Path,
    wait: Duration,
    keep: Option<&Value>,
    remove: Option<&Value>,
    uploaded: bool,
) -> Result<Value, String> {
    let _guard = locked_within(root, wait)?;
    if let Some(Value::String(name)) = remove {
        if !skill_name_ok(name) || !root.join(name).join(MARKER).is_file() {
            return Err("no such personal page".into());
        }
        let folder = root.join(name);
        let expected = fs::read_to_string(folder.join(MARKER)).map_err(|_| "no personal page")?;
        let page = fs::read(folder.join("SKILL.md")).map_err(|_| "no personal page")?;
        if sha256_hex(&page) != expected || !load(&folder)?.page {
            return Err("the page changed".into());
        }
        taken_off_held(root, Some(state), name, None)?;
        return Ok(json!({"removed":name}));
    }
    let mut keys = Vec::new();
    let card = match keep {
        Some(value) if uploaded && value.is_object() => {
            keys = serde_json::from_value::<Vec<String>>(value["keys"].clone())
                .map_err(|_| NOT_A_REQUEST)?;
            value["upload"].as_str()
        }
        _ => keep.and_then(Value::as_str),
    };
    let page = card
        .filter(|s| s.len() <= PAGE_BYTES && !s.contains('\0'))
        .ok_or(NOT_A_REQUEST)?;
    let Page {
        name,
        description,
        time,
        only_when_asked,
    } = read_page(page, uploaded)?;
    if pai_services::skill_secrets::carries_secret(page) {
        return Err("Remove the key or token from the skill file before installing it.".into());
    }
    keys.extend(pai_services::skill_secrets::names_in(page));
    keys.sort();
    keys.dedup();
    if keys.len() > pai_services::skill_secrets::MOST_NAMES
        || keys
            .iter()
            .any(|k| !pai_services::skill_secrets::name_ok(k))
    {
        return Err(NOT_A_REQUEST.into());
    }
    let waiting = !keys.is_empty();
    if waiting && !uploaded {
        return Err(pai_services::skill_secrets::PAGE_NEEDS_KEY.into());
    }
    if name_reserved(&name) {
        return Err(own_name_refused(&name));
    }
    if !skill_name_ok(&name) {
        return Err("invalid page name".into());
    }
    for dir in [root, dev] {
        if !matches!(fs::symlink_metadata(dir.join(&name)), Err(e) if e.kind()==io::ErrorKind::NotFound)
        {
            return Err("skill name in use".into());
        }
    }
    let manifest = if waiting {
        "page = true\nenabled = false\n"
    } else {
        "page = true\n"
    };
    let mut manifest = manifest.to_owned();
    if let Some(time) = &time {
        manifest.push_str("[schedule]\n");
        manifest.push_str(&toml::to_string(time).map_err(|_| "Could not save the time.")?);
    }
    let files = Files::from([
        ("SKILL.md".into(), page.as_bytes().to_vec()),
        ("skill.toml".into(), manifest.as_bytes().to_vec()),
    ]);
    let hash = sha256_hex(page.as_bytes());
    let mut metadata = vec![(MARKER, hash.as_bytes().to_vec())];
    if waiting {
        metadata.push((
            WAITING,
            serde_json::to_vec(&keys).map_err(|_| NOT_A_REQUEST)?,
        ));
    }
    put_in(
        root,
        &[],
        &name,
        &files,
        None,
        Some(state),
        false,
        &metadata,
    )?;
    let mut receipt = json!({"name":name,"description":description,"sha256":hash,"state":"on"});
    if let Some(time) = time {
        receipt["schedule"] = json!(time);
    } else if only_when_asked {
        receipt["only_when_asked"] = json!(true);
    }
    if waiting {
        receipt["state"] = json!("off");
        receipt["why"] = json!(WHY);
        receipt["waiting_for"] = json!("key");
        receipt["secrets"] = json!(keys);
    }
    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_made_page_runs_at_its_saved_minute_without_a_second_trigger() {
        use pai_schedule::{engine::Engine, protocol::Request, store::Store, time::ClockSample};
        use std::collections::BTreeMap;
        for time in [
            json!({"kind":"daily","time":"22:00"}),
            json!({"kind":"weekdays","time":"22:00"}),
            json!({"kind":"weekly","weekday":"wednesday","time":"22:00"}),
            json!({"kind":"days","days":["monday","wednesday"],"time":"22:00"}),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path();
            let state = root.join("state");
            fs::create_dir(&state).unwrap();
            let page = format!(
                "---\nname: sunset\ndescription: Dim the light.\nschedule: {time}\n---\nDim the light."
            );
            let kept = change(
                root,
                &state,
                &root.join("dev"),
                Duration::ZERO,
                Some(&json!(page)),
                None,
                false,
            )
            .unwrap();
            let skill = load(&root.join("sunset")).unwrap();
            assert_eq!(json!(skill.schedule), time);
            assert_eq!(kept["schedule"], time);
            assert!(crate::moment::told(&skill).is_none());

            let list = BTreeMap::from([("sunset".to_owned(), skill.schedule.unwrap())]);
            // Wednesday 2026-10-14 at 21:59:59 UTC.
            let mut at = ClockSample {
                unix_ms: 1_791_964_800_000 + 14 * 3_600_000 - 1000,
                boot_ms: 1,
                boot_id: "boot-a".into(),
                wall_trusted: true,
            };
            let store = "0123456789abcdef0123456789abcdef";
            let mut clock = Engine::open(
                Store::open(&state.join("db")).unwrap(),
                "Etc/UTC",
                &at,
                store,
            )
            .unwrap();
            clock.installed(Some(&list), &at).unwrap();
            clock.installed(Some(&list), &at).unwrap();
            let next = clock.next();
            assert_eq!(next.items.len(), 1);
            let get = Request::GetSkill {
                store_id: store.into(),
                id: next.items[0].id,
                delivery: 1,
            };
            assert!(clock.answer(get.clone(), &at).is_err());
            at.unix_ms += 1000;
            at.boot_ms += 1000;
            clock.tick(&at).unwrap();
            let work = clock.answer(get, &at).unwrap();
            assert_eq!(work["work"]["skill"], "sunset");
            assert!(
                work["work"]["because"]
                    .as_str()
                    .unwrap()
                    .contains("22:00:00")
            );
        }
    }

    #[test]
    fn no_broken_time_becomes_an_occasion_or_a_partial_install() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let state = root.join("state");
        fs::create_dir(&state).unwrap();
        for header in [
            "when: Every evening",
            "schedule: unresolved",
            "description: no schedule field",
            r#"schedule: {"kind":"daily","time":"24:00"}"#,
            r#"schedule: {"kind":"weekly","time":"22:00","weekday":"noday"}"#,
            r#"schedule: {"kind":"days","time":"22:00","days":["monday","monday"]}"#,
            r#"schedule: {"kind":"daily","time":"22:00","camera":true}"#,
            "schedule: null\nwhen:",
            "schedule: null\n  when: The room gets dark",
            "schedule: null\nwhen : The room gets dark",
            "schedule: null\nwhen: Day\nwhen: Night",
            "schedule: null\n---broken\nwhen: Only when someone is there",
            "schedule: {\"kind\":\"daily\",\"time\":\"22:00\"}\n  when: Only when someone is there",
            "schedule: {\"kind\":\"daily\",\"time\":\"22:00\"}\nwhen : Only when someone is there",
            "schedule: {\"kind\":\"daily\",\"time\":\"22:00\"}\nwhen:\nwhen: Only when someone is there",
            "schedule: {\"kind\":\"daily\",\"time\":\"22:00\"}\nschedule : null",
            "schedule: null\nschedule: null\nwhen: Movie night",
            "schedule: {\"kind\":\"daily\",\"time\":\"22:00\"}\nwhen: Only when someone is there",
        ] {
            let page = format!(
                "---\nname: sunset\ndescription: Dim the light.\n{header}\n---\nDim the light."
            );
            let error = change(
                root,
                &state,
                &root.join("dev"),
                Duration::ZERO,
                Some(&json!(page)),
                None,
                false,
            )
            .unwrap_err();
            assert!(error.contains("time"), "{header}: {error}");
            assert!(!root.join("sunset").exists());
        }
    }

    #[test]
    fn uploading_a_file_does_not_set_an_alarm() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let state = root.join("state");
        fs::create_dir(&state).unwrap();
        let page = "---\nname: sunset\ndescription: Dim the light.\nschedule: {\"kind\":\"daily\",\"time\":\"22:00\"}\n---\nDim the light.";
        let kept = change(
            root,
            &state,
            &root.join("dev"),
            Duration::ZERO,
            Some(&json!(page)),
            None,
            true,
        )
        .unwrap();
        assert!(kept.get("schedule").is_none());
        assert!(load(&root.join("sunset")).unwrap().schedule.is_none());
    }

    #[test]
    fn an_upload_needing_a_key_is_kept_off_even_when_turned_on() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("skills");
        let state = tmp.path().join("state");
        for p in [&root, &state] {
            fs::create_dir(p).unwrap();
        }
        for (name, line, keys) in [
            (
                "weather",
                "Use the WEATHER_API_KEY environment variable.",
                vec![],
            ),
            ("news", "Read the headlines.", vec!["NEWS_API_KEY"]),
        ] {
            let card = format!("---\nname: {name}\ndescription: A personal briefing.\n---\n{line}");
            let receipt = change(
                &root,
                &state,
                &tmp.path().join("dev"),
                Duration::ZERO,
                Some(&json!({"upload":card,"keys":keys})),
                None,
                true,
            )
            .unwrap();
            assert_eq!(receipt["state"], "off");
            assert_eq!(receipt["waiting_for"], "key");
            assert_eq!(receipt["why"], WHY);
            assert_eq!(receipt["secrets"].as_array().unwrap().len(), 1);
            assert_eq!(
                fs::read_to_string(root.join(name).join("SKILL.md")).unwrap(),
                card
            );
            assert!(!load(&root.join(name)).unwrap().enabled);
            assert_eq!(
                super::super::turn(&root, &state, name, false, Duration::ZERO).unwrap_err(),
                WHY
            );
        }
    }

    #[test]
    fn an_occasion_can_still_be_picked_without_a_clock() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let state = root.join("state");
        fs::create_dir(&state).unwrap();
        let page = "---\nname: sunset\ndescription: Dim the light.\nschedule: null\nwhen: The room gets dark.\n---\nDim the light.";
        let receipt = change(
            root,
            &state,
            &root.join("dev"),
            Duration::ZERO,
            Some(&json!(page)),
            None,
            false,
        )
        .unwrap();
        let skill = load(&root.join("sunset")).unwrap();
        assert!(receipt.get("only_when_asked").is_none());
        assert!(skill.schedule.is_none());
        assert!(crate::moment::told(&skill).is_some());
    }

    #[test]
    fn one_plain_page_no_overwrite_no_scripts() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let state = root.join("state");
        fs::create_dir(&state).unwrap();
        let dev = root.join("dev");
        let change = |put: Option<&Value>, remove: Option<&Value>| {
            super::change(root, &state, &dev, Duration::ZERO, put, remove, false)
        };
        let put = |page: &str| change(Some(&json!(page)), None);
        let page = "---\nname: movie\ndescription: Film time, lower the light.\nschedule: null\n---\nDim the light.";
        assert!(put(&page.replace("movie", "../bad")).is_err());
        assert!(put(&page.replace("Dim the light.", "")).is_err());
        assert_eq!(
            put(&format!(
                "{page}\nUse the WEATHER_API_KEY environment variable."
            ))
            .unwrap_err(),
            pai_services::skill_secrets::PAGE_NEEDS_KEY
        );
        let secret = "example1234567890example1234";
        let refused = put(&format!("{page}\nKey: {secret}")).unwrap_err();
        assert!(!refused.contains(secret));
        assert!(!root.join("movie").exists());
        let receipt = put(page).unwrap();
        assert_eq!(receipt["state"], "on");
        assert_eq!(receipt["only_when_asked"], true);
        let skill = load(&root.join("movie")).unwrap();
        assert!(skill.page && skill.enabled && skill.triggers.is_empty());
        assert!(skill.schedule.is_none());
        assert!(crate::moment::told(&skill).is_none());
        assert!(put(page).is_err());
        let file = root.join("movie/SKILL.md");
        fs::write(&file, page.replace("Dim", "Raise")).unwrap();
        assert!(change(None, Some(&json!("movie"))).is_err());
        assert!(file.exists());
        fs::write(&file, page).unwrap();
        assert!(change(None, Some(&json!("state"))).is_err());
        assert_eq!(
            change(None, Some(&json!("movie"))).unwrap()["removed"],
            "movie"
        );
        assert!(!root.join("movie").exists());
    }
}
