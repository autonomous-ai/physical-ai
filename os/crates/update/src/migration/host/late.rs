//! Kept maintenance can create these entries after the graph index is sealed.
//! Only compiled names absent at capture qualify. Graph slots always take
//! precedence, including when a gateway had been installed but disabled.
use super::{generated::Variant, helpers};
use crate::{
    apply, harness_install, hermes_gateway, manifest, openclaw_install, records, sdk_unit,
    tap_install, writer_unit,
};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub(in crate::migration) const UNITS: [&str; 3] = [
    hermes_gateway::UNIT,
    openclaw_install::UNIT,
    tap_install::START_UNIT,
];
const VARIANTS: [Variant; 6] = [
    Variant::Hermes(false),
    Variant::Hermes(true),
    Variant::OpenClaw,
    Variant::OnePath(false),
    Variant::OnePath(true),
    Variant::Start,
];
const BAD: &str = "unexpected generated installation during return";

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::migration) struct Late {
    writer_absent: bool,
    harness_absent: bool,
}

fn before_harness() -> String {
    // The 21233 and 21434 installer services differ from this one only in
    // the namespace folder. Never restore unit text supplied by a receipt.
    harness_install::TEXT.replace("/usr/local/lib/pai", "/usr/local/lib/lampos")
}

/// SHA-256 of the installer service as builds before 20336 wrote it, the oldest first. Only a round
/// that starts Harness's installer writes it again, so a lamp whose Harness was already there keeps
/// the text of its day: it was refused here at every try, and stayed on its old build.
const OLDER_HARNESS: [&str; 5] = [
    "64ce6e7fe807feec4eb90c8417fd3b8f4e2ed275f80c82c1f62fbc38b0c16b97",
    "e8b3e831dfb470cb1a1c3e955f8972bc0686ff0e36cd6f843b18cc3abd7fbb16",
    "f6d29345f7a0206ea1e783e0bdc016c452f1f8099f5985b068aa548b0d71411a",
    "f9c02c2ec34dbfec3fd2f0409a4c5c575bfeb2c84478de81f1fc69442de8974a",
    "d372e0dad6b4424a868c3044f09af9d044c79fa43cc7a3130c6db3a698fbeabf",
];

/// Whether `bytes` is the installer service as a build before the move wrote it.
fn harness_was_ours(bytes: &[u8]) -> bool {
    bytes == before_harness().as_bytes()
        || OLDER_HARNESS.contains(&manifest::sha256_hex(bytes).as_str())
}

fn path(root: &Path, name: &str) -> Result<PathBuf, String> {
    helpers::path(root, &format!("/{}/{name}", writer_unit::FOLDER), false)
}

fn absent(p: &Path) -> bool {
    fs::symlink_metadata(p).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
}
fn wants(name: &str) -> String {
    format!("multi-user.target.wants/{name}")
}

fn vacant_scratch(root: &Path) -> Result<(), String> {
    if !absent(&helpers::scratch(&path(root, harness_install::UNIT)?)) {
        return Err(BAD.into());
    }
    Ok(())
}

impl Late {
    pub(super) fn capture(root: &Path) -> Result<Self, String> {
        let plan = Self {
            writer_absent: absent(&path(root, writer_unit::UNIT)?),
            harness_absent: absent(&path(root, harness_install::UNIT)?),
        };
        plan.verify(root)?;
        Ok(plan)
    }

    pub(in crate::migration) fn verify(self, root: &Path) -> Result<(), String> {
        for name in UNITS {
            if !absent(&path(root, name)?) || !absent(&path(root, &wants(name))?) {
                return Err(BAD.into());
            }
        }
        for (name, _) in self.additions() {
            if !absent(&path(root, name)?) {
                return Err(BAD.into());
            }
        }
        vacant_scratch(root)?;
        if !self.harness_absent
            && !helpers::read(
                root,
                &path(root, harness_install::UNIT)?,
                0o644,
                manifest::MOST_UNIT_BYTES,
            )?
            .is_some_and(|bytes| harness_was_ours(&bytes))
        {
            return Err(BAD.into());
        }
        Ok(())
    }

    fn additions(self) -> impl Iterator<Item = (&'static str, &'static str)> {
        [
            (apply::PRODUCT_UNIT, apply::PRODUCT_TEXT),
            (sdk_unit::UNIT, sdk_unit::TEXT),
        ]
        .into_iter()
        .chain(
            self.writer_absent
                .then_some((writer_unit::UNIT, writer_unit::TEXT)),
        )
        .chain(
            self.harness_absent
                .then_some((harness_install::UNIT, harness_install::TEXT)),
        )
    }

    // Check before stopping the product and again under the fence. Validate the whole
    // set before unlinking. Never follow a wants link, even on replay when
    // its target may already be absent.
    pub(in crate::migration) fn inspect(
        self,
        root: &Path,
        indexed: impl Fn(&str) -> bool,
    ) -> Result<Pending, String> {
        let mut remove = Vec::new();
        for name in UNITS {
            let link = wants(name);
            if !indexed(&link) {
                let p = path(root, &link)?;
                if !absent(&p) {
                    let meta = fs::symlink_metadata(&p).map_err(|_| BAD)?;
                    let target = format!("/{}/{name}", writer_unit::FOLDER);
                    if !meta.is_symlink()
                        || meta.nlink() != 1
                        || meta.uid() != fs::symlink_metadata(root).map_err(|_| BAD)?.uid()
                        || fs::read_link(&p).map_err(|_| BAD)?.as_os_str() != target.as_str()
                    {
                        return Err(BAD.into());
                    }
                    remove.push(p);
                }
            }
            if !indexed(name) {
                let p = path(root, name)?;
                if let Some(bytes) = helpers::read(root, &p, 0o644, manifest::MOST_UNIT_BYTES)? {
                    if !VARIANTS.iter().any(|v| {
                        let (_, unit, text) = v.unit();
                        name == unit && bytes == text.as_bytes()
                    }) {
                        return Err(BAD.into());
                    }
                    remove.push(p);
                }
            }
        }
        for (name, text) in self.additions() {
            let p = path(root, name)?;
            if let Some(bytes) = helpers::read(root, &p, 0o644, manifest::MOST_UNIT_BYTES)? {
                if bytes != text.as_bytes() {
                    return Err(BAD.into());
                }
                remove.push(p);
            }
        }
        let mut restore = None;
        if !self.harness_absent {
            let p = path(root, harness_install::UNIT)?;
            let old = before_harness();
            let bytes = helpers::read(root, &p, 0o644, manifest::MOST_UNIT_BYTES)?.ok_or(BAD)?;
            // Rewritten since: the text of the build it returns to goes back, also where an older
            // one was. One not rewritten stays as it is.
            if bytes == harness_install::TEXT.as_bytes() {
                restore = Some((p, old));
            } else if !harness_was_ours(&bytes) {
                return Err(BAD.into());
            }
        }
        Ok(Pending { remove, restore })
    }
}

pub(in crate::migration) struct Pending {
    remove: Vec<PathBuf>,
    restore: Option<(PathBuf, String)>,
}

impl Pending {
    // Before Kept becomes Active no partial write can belong to this return.
    pub(in crate::migration) fn check_fresh(&self, root: &Path) -> Result<(), String> {
        vacant_scratch(root)
    }

    pub(in crate::migration) fn withdraw(self, root: &Path) -> Result<(), String> {
        if let Some((p, old)) = self.restore {
            helpers::clear_partial(root, &p, old.as_bytes(), 0o644)?;
            records::write_whole(&p, old.as_bytes(), 0o644).map_err(|_| BAD)?;
        } else {
            vacant_scratch(root)?;
        }
        for p in self.remove {
            fs::remove_file(&p)
                .and_then(|()| records::sync_parent(&p))
                .map_err(|_| BAD)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    impl Late {
        fn withdraw(self, root: &Path, indexed: impl Fn(&str) -> bool) -> Result<(), String> {
            self.inspect(root, indexed)?.withdraw(root)
        }
    }
    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(writer_unit::FOLDER);
        fs::create_dir_all(dir.join("multi-user.target.wants")).unwrap();
        (tmp, dir)
    }

    #[test]
    fn refuses_foreign_entries_without_deleting_a_valid_sibling() {
        let (tmp, dir) = fixture();
        let root = tmp.path();
        let plan = Late::capture(root).unwrap();
        let good = dir.join(wants(hermes_gateway::UNIT));
        symlink(
            format!("/etc/systemd/system/{}", hermes_gateway::UNIT),
            &good,
        )
        .unwrap();
        assert!(Late::capture(root).is_err());
        let other = dir.join(wants(openclaw_install::UNIT));
        for bad in [
            "../other",
            "/etc/systemd/system//pai-openclaw-gateway.service",
            "/etc/systemd/system/pai-hermes-gateway.service",
        ] {
            symlink(bad, &other).unwrap();
            assert!(plan.withdraw(root, |_| false).is_err());
            assert_eq!(fs::read_link(&other).unwrap().as_os_str(), bad);
            fs::remove_file(&other).unwrap();
        }
        fs::write(&other, b"foreign").unwrap();
        assert!(plan.withdraw(root, |_| false).is_err());
        assert_eq!(fs::read(&other).unwrap(), b"foreign");
        fs::remove_file(&other).unwrap();
        let unit = dir.join(openclaw_install::UNIT);
        records::write_whole(&unit, b"edited", 0o644).unwrap();
        assert!(plan.withdraw(root, |_| false).is_err());
        assert_eq!(fs::read(&unit).unwrap(), b"edited");
        assert!(good.is_symlink());
        fs::remove_file(unit).unwrap();
        plan.withdraw(root, |_| false).unwrap();
        plan.withdraw(root, |_| false).unwrap();
        plan.verify(root).unwrap();
    }

    #[test]
    fn only_unindexed_entries_are_withdrawn_and_prior_writer_is_preserved() {
        let (tmp, dir) = fixture();
        let root = tmp.path();
        assert_eq!(
            before_harness(),
            include_str!("../../../tests/fixtures/21233/lamp-update-harness.service.fixture")
        );
        writer_unit::write(root).unwrap();
        writer_unit::write_unit(root, harness_install::UNIT, &before_harness()).unwrap();
        let plan = Late::capture(root).unwrap();
        let indexed = dir.join(openclaw_install::UNIT);
        records::write_whole(&indexed, b"graph owned", 0o644).unwrap();
        let late = dir.join(wants(openclaw_install::UNIT));
        symlink(
            format!("/etc/systemd/system/{}", openclaw_install::UNIT),
            &late,
        )
        .unwrap();
        writer_unit::write_unit(root, harness_install::UNIT, harness_install::TEXT).unwrap();
        for (unit, text) in plan.additions() {
            writer_unit::write_unit(root, unit, text).unwrap();
        }
        let scratch = helpers::scratch(&dir.join(harness_install::UNIT));
        records::write_whole(&scratch, b"foreign", 0o644).unwrap();
        assert!(
            plan.withdraw(root, |name| name == openclaw_install::UNIT)
                .is_err()
        );
        assert_eq!(fs::read(&scratch).unwrap(), b"foreign");
        records::write_whole(&scratch, &before_harness().as_bytes()[..17], 0o644).unwrap();
        let pending = plan
            .inspect(root, |name| name == openclaw_install::UNIT)
            .unwrap();
        assert!(pending.check_fresh(root).is_err());
        assert!(late.is_symlink());
        assert!(scratch.exists());
        // Active replay under the fence can finish this exact partial write.
        for _ in 0..2 {
            plan.withdraw(root, |name| name == openclaw_install::UNIT)
                .unwrap();
            assert!(absent(&late));
            assert_eq!(fs::read(&indexed).unwrap(), b"graph owned");
            assert!(dir.join(writer_unit::UNIT).is_file());
            assert_eq!(
                fs::read_to_string(dir.join(harness_install::UNIT)).unwrap(),
                before_harness()
            );
        }
        fs::remove_file(indexed).unwrap();
        plan.verify(root).unwrap();
    }

    /// Every text an earlier build of ours wrote passes, and one byte more doesn't. A return leaves
    /// such a text alone, or gives 21233's where the new build wrote its own.
    #[test]
    fn an_older_builds_installer_service_is_ours_and_a_changed_one_is_not() {
        let older = [
            &include_bytes!("../../../tests/fixtures/21233/older-harness/64ce6e7f.service.fixture")
                [..],
            include_bytes!("../../../tests/fixtures/21233/older-harness/e8b3e831.service.fixture"),
            include_bytes!("../../../tests/fixtures/21233/older-harness/f6d29345.service.fixture"),
            include_bytes!("../../../tests/fixtures/21233/older-harness/f9c02c2e.service.fixture"),
            include_bytes!("../../../tests/fixtures/21233/older-harness/d372e0da.service.fixture"),
        ];
        assert_eq!(older.map(manifest::sha256_hex), OLDER_HARNESS);
        for text in older {
            let (tmp, dir) = fixture();
            let root = tmp.path();
            let unit = dir.join(harness_install::UNIT);
            records::write_whole(&unit, text, 0o644).unwrap();
            let plan = Late::capture(root).unwrap();
            plan.withdraw(root, |_| false).unwrap();
            assert_eq!(fs::read(&unit).unwrap(), text);

            writer_unit::write_unit(root, harness_install::UNIT, harness_install::TEXT).unwrap();
            assert!(plan.verify(root).is_err());
            for _ in 0..2 {
                plan.withdraw(root, |_| false).unwrap();
                assert_eq!(fs::read_to_string(&unit).unwrap(), before_harness());
            }
            plan.verify(root).unwrap();

            let changed = [text, b"#"].concat();
            records::write_whole(&unit, &changed, 0o644).unwrap();
            assert!(Late::capture(root).is_err());
            assert!(plan.withdraw(root, |_| false).is_err());
            assert_eq!(fs::read(&unit).unwrap(), changed);
        }
    }

    /// The whole reading of the host before the rename takes a lamp with the text 18890 wrote.
    #[test]
    fn a_lamp_with_an_older_installer_service_is_read_for_the_move() {
        let (tmp, state, _build) = super::super::tests::fixture();
        let unit = tmp
            .path()
            .join(writer_unit::FOLDER)
            .join(harness_install::UNIT);
        let old =
            include_bytes!("../../../tests/fixtures/21233/older-harness/f9c02c2e.service.fixture");
        records::write_whole(&unit, old, 0o644).unwrap();
        super::super::capture(tmp.path(), &state).unwrap();
        records::write_whole(&unit, b"edited", 0o644).unwrap();
        assert_eq!(
            super::super::capture(tmp.path(), &state).err().as_deref(),
            Some(BAD)
        );
    }
}
