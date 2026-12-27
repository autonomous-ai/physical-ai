// For the disposable a3a77b0dc8 prompt probe in arm_night.md only.
#[test]
fn arena_night_offer() {
    let acts = library::of(&[("nod", "Nods."), ("bob", "Bobs.")]);
    let gone = json!([{"part":"body","level":"stale","since_us":1,"says":"has never reported"}]);
    for (label, posture, health, history) in [
        ("missing", json!(null), json!([]), json!([])),
        ("masked", json!(null), gone.clone(), json!([])),
        (
            "folded",
            json!({"stand":"folded","share":0,"since_us":1}),
            gone.clone(),
            json!([]),
        ),
        (
            "hand",
            json!({"stand":"folded","share":0,"since_us":1,"waits_for_hand":true}),
            gone.clone(),
            json!([]),
        ),
        (
            "refused",
            json!(null),
            json!([]),
            json!([{"ask":"aa","act":"move.nod","outcome":"dropped","why":"not_there"}]),
        ),
    ] {
        let w = json!({"at_ms":10000, "self":{"posture":posture,"unwell":health,"passed":history}});
        let prompt = prompt_remembering(
            &acts,
            None,
            &remembered::Remembered::default(),
            Some(&w),
            None,
            &[],
        );
        let thought = now::Now::of(&w).words_with_gate(10_000_000, true);
        let tools = acts::tools(&acts, &[], &[]);
        let offer = tools.iter().any(|t| t["function"]["name"] == "act");
        let fails = |s: &str| {
            s.contains("Without your body none of your moves")
                || s.contains("can't get up or move by yourself")
        };
        let blocked = matches!(label, "masked" | "hand");
        assert_eq!(fails(&prompt), blocked, "{label}");
        assert_eq!(fails(&thought), blocked, "{label}");
        assert!(offer && prompt.contains("nod: Nods."), "{label}");
        assert_eq!(prompt.contains("not_there"), label == "refused");
        assert_eq!(prompt.contains("Your body: folded"), label == "folded");
        eprintln!(
            "CASE {label} talk={} thought={} menu={} tool={offer} history={} folded={}",
            fails(&prompt),
            fails(&thought),
            prompt.contains("nod: Nods."),
            prompt.contains("not_there"),
            prompt.contains("Your body: folded")
        );
    }
}
