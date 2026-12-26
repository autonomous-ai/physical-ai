//! `controls/state` opens every sense, so the gate takes it from named services alone
//! (`ControlsState::WRITERS`). Those are every unit of every robot that runs `pai-controls serve`: one
//! forgotten there would leave that robot deaf and blind.
use pai_msgs::ControlsState;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

fn units(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() && !path.is_symlink() {
            units(&path, found);
        } else if path.extension().is_some_and(|kind| kind == "service") && path.is_file() {
            found.push(path);
        }
    }
}

#[test]
fn the_gate_takes_the_slide_from_every_unit_that_runs_the_controls() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut found = Vec::new();
    units(&root.join("os/deploy"), &mut found);
    units(&root.join("robots"), &mut found);
    let mut run = BTreeSet::new();
    for unit in found {
        let text = std::fs::read_to_string(&unit).unwrap();
        let mut starts = text.lines().filter(|line| line.starts_with("ExecStart="));
        if starts.any(|line| line.contains("/pai-controls serve ")) {
            let user = text.lines().find_map(|line| line.strip_prefix("User="));
            let name = unit.file_name().unwrap().to_str().unwrap();
            run.insert((name.to_owned(), user.unwrap_or("root").to_owned()));
        }
    }
    let taken = (ControlsState::WRITERS.iter()).map(|by| (by.unit.to_owned(), by.user.to_owned()));
    assert_eq!(run, taken.collect());
}
