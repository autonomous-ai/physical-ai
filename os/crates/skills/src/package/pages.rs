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
    let (name, description, _) = crate::front_matter(page)?;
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
    if !skill_name_ok(&name) || name_reserved(&name) {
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
        let page =
            "---\nname: movie\ndescription: Film time, lower the light.\n---\nDim the light.";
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
        assert_eq!(put(page).unwrap()["state"], "on");
        let skill = load(&root.join("movie")).unwrap();
        assert!(skill.page && skill.enabled && skill.triggers.is_empty());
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
