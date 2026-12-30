//! What somebody asked the lamp to tell them once something happens, and it happens with nobody there: the lamp told the empty room, and it was off memory's list for good
//! (Reviewer 5 on #13270, 31 December).
use super::*;
use pai_msgs::memory_asked::TakeBack;

/// Says that the bang has come wherever it is told of one, up to so many times, and keeps what it was asked.
struct Hears {
    yes: Mutex<usize>,
    asked: Mutex<Vec<String>>,
}

impl Model for Hears {
    fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
        let told = ask.messages[0]["content"].as_str().unwrap_or_default();
        let mut answer = RECORD;
        if told.contains("This is what you wait for") {
            self.asked.lock().unwrap().push(told.to_owned());
            let mut yes = self.yes.lock().unwrap();
            let bang = told.contains("sudden_sound") && *yes > 0;
            *yes -= usize::from(bang);
            answer = match bang {
                true => "1: a bang, sudden_sound: yes",
                false => "1: a bang, nothing: not yet",
            };
        }
        let (tx, rx) = tokio::sync::mpsc::channel(4);
        tokio::spawn(async move {
            let _ = tx.send(Piece::Text(answer.to_owned())).await;
            let _ = tx.send(Piece::Done).await;
        });
        rx
    }
}

fn wish(nobody: bool) -> View {
    let people = if nobody {
        json!([])
    } else {
        json!([{"track": "t-1", "person": "p-ana"}])
    };
    View {
        once: vec![crate::once::Once {
            back: TakeBack::of(Some("p-ana"), 7),
            what:
                "what they asked you to do once, and now is when: \"when something bangs, tell me\""
                    .into(),
            waits: "\"when something bangs\". Asked by them, 45 min ago.".into(),
        }],
        nobody_here: nobody,
        world: json!({"people": people, "here": {"someone": !nobody}}),
        ..awake()
    }
}

/// What its voice is asked to say of it at `at_s` and just after.
async fn says(stream: &mut Stream, at_s: u64, view: &View, fresh: Fresh) -> Vec<String> {
    let (mut fresh, mut said) = (Some(fresh), Vec::new());
    for later in 0..20 {
        for out in stream.poll(
            at_s * 1_000_000 + later,
            view,
            fresh.take().unwrap_or_default(),
        ) {
            if let Out::Once(act) = out {
                said.push(act.id);
            }
        }
        tokio::time::sleep(Duration::from_millis(4)).await;
    }
    said
}

/// The bang comes while nobody is there. Told to the empty room it stays on the list and isn't said again for as long as nobody is there; as soon as somebody is, it is asked anew, with the bang
/// that lies some minutes back, and told them. A dream isn't there any more by then. And a deed is done, whoever saw it.
#[tokio::test]
async fn what_was_told_to_an_empty_room_is_told_to_them() {
    for (yes, deed) in [(9, false), (1, false), (9, true)] {
        let model = std::sync::Arc::new(Hears {
            yes: Mutex::new(yes),
            asked: Mutex::default(),
        });
        let mut stream = Stream::new(model.clone(), "opening".into())
            .marked("run")
            .only_for_what_it_waits_for();
        assert!(
            says(&mut stream, 10, &wish(false), Fresh::default())
                .await
                .is_empty()
        );
        assert!(
            says(&mut stream, 100, &wish(true), Fresh::default())
                .await
                .is_empty()
        );
        let bang = Fresh {
            events: vec!["sudden_sound".into()],
            begins: true,
            ..Fresh::default()
        };
        let first = says(&mut stream, 120, &wish(true), bang).await;
        assert_eq!(first.len(), 1, "{:?}", model.asked.lock().unwrap());
        let ended = |ask: &str| Fresh {
            ended: vec![(ask.to_owned(), true)],
            did_something: if deed {
                vec![ask.to_owned()]
            } else {
                Vec::new()
            },
            ..Fresh::default()
        };
        assert!(
            says(&mut stream, 125, &wish(true), ended(&first[0]))
                .await
                .is_empty()
        );
        let taken = Some(TakeBack::of(Some("p-ana"), 7));
        assert_eq!(
            stream.heard_once(&wish(true)),
            taken.clone().filter(|_| deed)
        );
        // Another bang, and still nobody.
        let bang = Fresh {
            events: vec!["sudden_sound".into()],
            begins: true,
            ..Fresh::default()
        };
        assert!(says(&mut stream, 200, &wish(true), bang).await.is_empty());
        let back = says(&mut stream, 400, &wish(false), Fresh::default()).await;
        assert_eq!(
            back.len(),
            usize::from(!deed && yes > 1),
            "{yes} {deed}: {:?}",
            model.asked.lock().unwrap().last()
        );
        if let Some(ask) = back.first() {
            assert!(
                says(&mut stream, 405, &wish(false), ended(ask))
                    .await
                    .is_empty()
            );
            assert_eq!(stream.heard_once(&wish(false)), taken);
        }
    }
}

/// A move goes with the words and is for whoever sees it. A light that was turned down stays so.
#[test]
fn a_nod_in_an_empty_room_is_no_deed() {
    let decision = |cause: &str, acts: serde_json::Value| -> pai_msgs::MindDecision {
        serde_json::from_value(
            json!({"id": "d-1", "cause": cause, "cause_id": "run-1", "acts": acts, "said": true}),
        )
        .unwrap()
    };
    let nod = json!({"actor": "body", "verb": "move", "setting": "nod"});
    let dim = json!({"actor": "light", "verb": "light", "setting": "dim"});
    for (cause, acts, deed) in [
        ("moment", json!([]), false),
        ("moment", json!([nod]), false),
        ("moment", json!([nod, dim]), true),
        ("line", json!([dim]), false),
    ] {
        assert_eq!(
            crate::stream::did_something(&decision(cause, acts.clone())),
            deed,
            "{cause}: {acts}"
        );
    }
}
