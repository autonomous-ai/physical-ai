//! Contract 0.298. Neither the author nor the agent supplies a manifest,
//! a destination path, a grant, or a file other than the page.
use super::*;
use serde_json::{Value, json};

const MARKER: &str = ".personal-page";
/// The app's limit for an uploaded SKILL.md, before JSON escaping.
const PAGE_BYTES: usize = 64 * 1024;
pub(super) const LINE_BYTES: u64 = 6 * PAGE_BYTES as u64 + ASKED_MOST;

pub(super) fn change(
    root: &Path,
    state: &Path,
    dev: &Path,
    wait: Duration,
    keep: Option<&Value>,
    remove: Option<&Value>,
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
    let page = keep
        .and_then(Value::as_str)
        .filter(|s| s.len() <= PAGE_BYTES && !s.contains('\0'))
        .ok_or(NOT_A_REQUEST)?;
    let (name, description, _) = crate::front_matter(page)?;
    if pai_services::skill_secrets::carries_secret(page) {
        return Err("Remove the key or token from the skill file before installing it.".into());
    }
    if !pai_services::skill_secrets::names_in(page).is_empty() {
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
    let files = Files::from([
        ("SKILL.md".into(), page.as_bytes().to_vec()),
        ("skill.toml".into(), b"page = true\n".to_vec()),
    ]);
    let hash = sha256_hex(page.as_bytes());
    put_in(
        root,
        &[],
        &name,
        &files,
        None,
        Some(state),
        false,
        &[(MARKER, hash.as_bytes().to_vec())],
    )?;
    Ok(json!({"name":name,"description":description,"sha256":hash,"state":"on"}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_plain_page_no_overwrite_no_scripts() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let state = root.join("state");
        fs::create_dir(&state).unwrap();
        let dev = root.join("dev");
        let change = |put: Option<&Value>, remove: Option<&Value>| {
            super::change(root, &state, &dev, Duration::ZERO, put, remove)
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
