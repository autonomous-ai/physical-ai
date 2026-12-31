//! The product skills' own functions, as install writes the skills and `pai-skills` lists them, reach the
//! talk (`pai-mind`): the model starts a skill by its function alone, so one that is left out can't be
//! asked for by anybody.
use pai_mind::acts;
use pai_update::install;

/// Those the talk has a function of its own for: a move by its name, and how high it stands.
const ITS_OWN: [&str; 2] = ["set_pose", "move_lamp"];

/// The product's skills as install writes them, so those it installs off are off.
fn installed() -> Vec<pai_skills::Skill> {
    let folder = tempfile::tempdir().unwrap();
    for (path, text) in install::SETTINGS {
        if let Some(file) = path.strip_prefix("/var/lib/pai/skills/") {
            let at = folder.path().join(file);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
        }
    }
    (install::PRODUCT_SKILLS.iter())
        .map(|name| pai_skills::load(&folder.path().join(name)).unwrap())
        .collect()
}

/// None is left out by the talk's own bounds, on how many it takes and on the list's size. "I'm unplugging
/// you" is among them: the lamp folds first (#4595).
#[test]
fn every_product_skills_function_reaches_the_talk() {
    let mut skills = installed();
    assert!(!skills.iter().any(pai_skills::Skill::prepares_unplug));
    pai_skills::unplug::bind_body(&mut skills, true);
    let asked_for: Vec<_> = (skills.iter())
        .filter(|skill| skill.enabled)
        .filter_map(|skill| skill.tool.as_deref())
        .collect();
    assert_eq!(
        asked_for,
        [
            "lamp_help",
            "set_pose",
            "move_lamp",
            "light_scene",
            "point_light",
            "prepare_to_unplug"
        ]
    );
    let listed = pai_skills::tools_file(&skills);
    let bytes = listed.to_string().len() as u64;
    assert!(bytes <= acts::MOST_SKILLS_BYTES, "{bytes} bytes");
    let functions = acts::skill_functions(&listed, &acts::settings());
    let reached: Vec<_> = (functions.iter())
        .map(|function| &function.declared["function"])
        .collect();
    let names: Vec<_> = (reached.iter())
        .map(|function| function["name"].as_str().unwrap())
        .collect();
    let mut expected: Vec<_> = (asked_for.into_iter())
        .filter(|name| !ITS_OWN.contains(name))
        .collect();
    // `pai-skills` lists them by name.
    expected.sort_unstable();
    assert_eq!(names, expected);
    for function in reached {
        assert_ne!(function["description"], "", "{function}");
    }
}
