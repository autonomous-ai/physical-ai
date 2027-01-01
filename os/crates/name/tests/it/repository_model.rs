//! `models/name/name.onnx` in the repository is not the name model lamps fetch, and counts were once made with it for that one.
//! The note beside it says which is which, and follows the pin.
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

#[test]
fn the_note_beside_the_repositorys_model_names_it_and_the_one_lamps_fetch() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let read = |path: &str| fs::read(root.join(path)).unwrap_or_else(|why| panic!("{path}: {why}"));
    let digest = Sha256::digest(read("models/name/name.onnx"));
    let here: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    let pins: serde_json::Value =
        serde_json::from_slice(&read("os/deploy/product/models.json")).unwrap();
    let lamps = pins["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|model| model["path"] == "/opt/pai/name/models/name.onnx")
        .and_then(|model| model["sha256"].as_str())
        .expect("models.json pins the lamps' name model");
    let note = String::from_utf8(read("models/name/SOURCE.md")).unwrap();
    assert_ne!(here, lamps, "it is the lamps' now: the note says otherwise");
    for sum in [here.as_str(), lamps] {
        assert!(
            note.contains(sum),
            "models/name/SOURCE.md doesn't name {sum}"
        );
    }
}
