// Include only in a scratch copy of pai-mind's tests.rs, on 85c0685128.
// Exercise the ordinary line path. Stop at Model::ask. No credentials or network.
#[tokio::test]
async fn capture_unknown_speaker_request() {
    struct Desk;
    impl Senses for Desk {
        fn world(&self) -> Option<Value> {
            let mut world = standing();
            world["people"] = json!([{"track":"7","face":{"ids":["7"],"n":7}}]);
            Some(world)
        }
        fn time(&self) -> Option<String> {
            Some(crate::time::told(
                &pai_local_time::LocalTime::Offset(0),
                1_903_856_460_000,
            ))
        }
        fn recall(&self, _: &str, _: &str) -> Vec<String> {
            vec!["__SYNTHETIC_RECALL__".into()]
        }
    }
    struct Capture(Arc<Scripted>);
    impl crate::model::Model for Capture {
        fn ask(&self, ask: crate::model::Ask) -> mpsc::Receiver<crate::model::Piece> {
            let request = json!({
                "model":"x", "temperature":crate::model::REPLY_TEMPERATURE, "stream":true,
                "messages":ask.messages, "tools":ask.tools
            });
            let path = std::env::var_os("SYNTHETIC_OUT").unwrap();
            std::fs::write(path, serde_json::to_vec(&request).unwrap()).unwrap();
            self.0.ask(ask)
        }
    }
    let model = Arc::new(Capture(Scripted::new(vec![Turn::says(&["Okay."])])));
    let stage = Arc::new(Stage {
        settings: acts::settings(),
        ..Default::default()
    });
    let mind = Mind::with_tasks(
        model,
        Arc::new(Desk),
        Arc::new(Kept::default()),
        stage,
        Handed::answering(Ok(())),
    );
    hear(&mind, from("7", "__SYNTHETIC_QUESTION__")).await;
}
