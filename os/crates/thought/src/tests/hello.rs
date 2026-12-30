//! Somebody comes, turns to it, is known and stays: it is told in time that they are there, and each later thought that it has said hello or is about to, so that
//! nobody is met twice and nobody not at all (#13196, 30 December: a thought begins only for something new, and the first hello hangs on two of them).
use super::*;

/// Who sits there, each by their visit and whether they are turned to it.
fn room(people: &[(&str, bool)]) -> View {
    let each = people.iter().enumerate().map(|(n, (visit, facing))| {
        json!({"track": format!("t-{n}"), "visit": {"id": visit}, "facing": facing, "face": {"n": n}})
    });
    let world = json!({"room": "quiet", "here": {"someone": !people.is_empty()}, "people_in_view": people.len(),
        "facing_lamp": people.iter().filter(|(_, facing)| *facing).count(), "people": each.collect::<Vec<_>>()});
    View {
        now: pai_mind::now::Now::of(&world),
        people: people.len() as u8,
        faced: people.iter().any(|(_, facing)| *facing),
        nobody_here: people.is_empty(),
        world,
        clock: Some((9 * 60, 2)),
        due: Vec::new(),
        ..awake()
    }
}

fn event(told: &str) -> Fresh {
    Fresh {
        events: vec![told.into()],
        begins: true,
        stirred: true,
        new: true,
        ..Fresh::default()
    }
}

struct Desk {
    model: std::sync::Arc<Scripted>,
    stream: Stream,
    at_s: u64,
    out: Vec<Out>,
}

impl Desk {
    /// An empty desk, thought about once; then the model says `turns`, and nothing more after them.
    async fn empty(turns: Vec<Turn>) -> Self {
        let mut all = vec![Turn::says(&[RECORD])];
        all.extend(turns);
        all.extend(vec![Turn::says(&[RECORD]); 60]);
        let model = Scripted::new(all);
        let stream = Stream::new(model.clone(), "opening".into())
            .marked("run")
            .only_for_what_it_waits_for();
        let mut desk = Self {
            model,
            stream,
            at_s: 10,
            out: Vec::new(),
        };
        assert_eq!(desk.goes_on(5, &room(&[]), Fresh::default()).await.len(), 1);
        desk
    }

    /// `long_s` seconds, once a second; `fresh` with the first look. What each thought that began was told.
    async fn goes_on(&mut self, long_s: u64, view: &View, mut fresh: Fresh) -> Vec<String> {
        let before = self.model.asked().len();
        for at_s in self.at_s..self.at_s + long_s {
            let at_us = at_s * 1_000_000;
            fresh.frames = vec![a_desk(at_us, at_s as usize % 4, false)];
            self.out
                .extend(self.stream.poll(at_us, view, std::mem::take(&mut fresh)));
            for later in 1..4 {
                tokio::time::sleep(Duration::from_millis(2)).await;
                self.out
                    .extend(self.stream.poll(at_us + later, view, Fresh::default()));
            }
        }
        self.at_s += long_s;
        self.model.asked()[before..]
            .iter()
            .map(|ask| ask.words.clone())
            .collect()
    }
}

/// `track` has turned to it, as the program feeds the world's word: told with the next thought, and by the facts themselves it begins one.
fn turns(track: &str) -> Fresh {
    Fresh {
        turned: true,
        own: vec![format!("facing ({track})")],
        of_faces: vec![(format!("facing ({track})"), track.into())],
        ..Fresh::default()
    }
}

/// Its voice has said `text`, asked for by its own hello.
fn spoken(at_s: u64, text: &str) -> Fresh {
    Fresh {
        said: vec![crate::stream::Said {
            answers: None,
            at_us: at_s * 1_000_000,
            text: text.into(),
            cut: false,
            heard: None,
            ask: Some("run-2-0".into()),
            own: true,
            due: false,
        }],
        ..Fresh::default()
    }
}

/// They come and turn to it four seconds later: one hello, and the thought that begins as they turn is told that it is on its way. Once it is said, each later one is told so.
#[tokio::test]
async fn who_comes_and_turns_is_met_once() {
    let mut desk = Desk::empty(vec![Turn::says(&[KEEPS_A_HELLO])]).await;
    let came = desk
        .goes_on(4, &room(&[("v-1", false)]), event("arrived (t-0)"))
        .await;
    assert_eq!(came.len(), 1);
    assert!(said(&desk.out).is_empty(), "kept until they turn");
    let turned = desk.goes_on(1, &room(&[("v-1", true)]), turns("t-0")).await;
    let hello = said(&desk.out);
    assert_eq!((turned.len(), hello.len()), (1, 1));
    assert_eq!(hello[0].action.what, "say hello");
    assert!(
        turned[0].contains("your talk: say hello (asked, not said yet)"),
        "{}",
        turned[0]
    );
    let it_said = spoken(desk.at_s, "Hello there!");
    assert!(
        desk.goes_on(20, &room(&[("v-1", true)]), it_said)
            .await
            .is_empty()
    );
    let known = desk
        .goes_on(10, &room(&[("v-1", true)]), event("known (t-0)"))
        .await;
    assert_eq!(known.len(), 1);
    assert!(
        known[0].contains("you said: \"Hello there!\""),
        "{}",
        known[0]
    );
    assert_eq!(said(&desk.out).len(), 1);
}

/// They turn to it while the thought about their coming is still being written: the hello goes out as that ends, and nobody has to turn a second time.
#[tokio::test]
async fn who_turns_before_the_first_thought_is_through_is_met_all_the_same() {
    let slow = Turn::says(&[KEEPS_A_HELLO]).every(Duration::from_millis(60));
    let mut desk = Desk::empty(vec![slow]).await;
    let came = desk
        .goes_on(2, &room(&[("v-1", false)]), event("arrived (t-0)"))
        .await;
    assert_eq!(came.len(), 1);
    assert!(said(&desk.out).is_empty());
    let turned = desk
        .goes_on(20, &room(&[("v-1", true)]), turns("t-0"))
        .await;
    assert_eq!(said(&desk.out).len(), 1, "{:?}", desk.out);
    assert_eq!(turned.len(), 1);
    assert!(
        turned[0].contains("your talk: say hello (asked, not said yet)"),
        "{}",
        turned[0]
    );
}

/// The model gives no answer as they come: it is asked again by itself, though nobody stirs.
#[tokio::test]
async fn who_comes_while_the_model_is_down_is_met_later() {
    let mut desk = Desk::empty(vec![
        Turn::says(&["x"]).ending(End::Failed),
        Turn::says(&[KEEPS_A_HELLO]),
    ])
    .await;
    let came = desk
        .goes_on(30, &room(&[("v-1", false)]), event("arrived (t-0)"))
        .await;
    assert_eq!(came.len(), 2);
    assert!(came[1].contains("arrived (t-0)"), "{}", came[1]);
    desk.goes_on(1, &room(&[("v-1", true)]), turns("t-0")).await;
    assert_eq!(said(&desk.out).len(), 1);
}

/// A second one sits down beside the first and turns to it a minute later: that begins a thought, and it is told that a face had come and which one turned.
#[tokio::test]
async fn a_second_one_who_turns_is_thought_about() {
    let mut desk = Desk::empty(vec![Turn::says(&[KEEPS_A_HELLO])]).await;
    desk.goes_on(4, &room(&[("v-1", false)]), event("arrived (t-0)"))
        .await;
    desk.goes_on(1, &room(&[("v-1", true)]), turns("t-0")).await;
    let it_said = spoken(desk.at_s, "Hello there!");
    desk.goes_on(5, &room(&[("v-1", true)]), it_said).await;
    let sits = Fresh {
        own: vec!["face_came (t-1)".into()],
        ..Fresh::default()
    };
    assert!(
        desk.goes_on(60, &room(&[("v-1", false), ("v-2", false)]), sits)
            .await
            .is_empty(),
        "nobody waited for them"
    );
    let turned = desk
        .goes_on(5, &room(&[("v-1", false), ("v-2", true)]), turns("t-1"))
        .await;
    assert_eq!(turned.len(), 1);
    for told in ["face_came (t-1)", "facing (t-1)"] {
        assert!(turned[0].contains(told), "{told}: {}", turned[0]);
    }
}

/// The first one's face is lost and found while they talk with it, and only then does the second one turn: still somebody new to it.
#[tokio::test]
async fn a_second_one_who_turns_after_the_first_ones_face_was_lost_is_thought_about() {
    let mut desk = Desk::empty(vec![Turn::says(&[KEEPS_A_HELLO])]).await;
    desk.goes_on(4, &room(&[("v-1", false)]), event("arrived (t-0)"))
        .await;
    desk.goes_on(1, &room(&[("v-1", true)]), turns("t-0")).await;
    let it_said = spoken(desk.at_s, "Hello there!");
    desk.goes_on(5, &room(&[("v-1", true)]), it_said).await;
    for visit in ["v-5", "v-6", "v-7"] {
        assert_eq!(
            desk.goes_on(20, &room(&[(visit, true)]), turns("t-0"))
                .await
                .len(),
            0,
            "{visit}: the same one"
        );
        desk.goes_on(5, &room(&[(visit, true)]), event("a bang"))
            .await;
    }
    let turned = desk
        .goes_on(5, &room(&[("v-7", false), ("v-2", true)]), turns("t-1"))
        .await;
    assert_eq!(turned.len(), 1);
}

/// Somebody else sat there in the morning, had turned to it and left. Who sits down beside the first one much later and turns to it is somebody new all the same.
#[tokio::test]
async fn a_visitor_who_left_takes_no_later_ones_place() {
    let mut desk = Desk::empty(vec![Turn::says(&[KEEPS_A_HELLO])]).await;
    desk.goes_on(4, &room(&[("v-1", false)]), event("arrived (t-0)"))
        .await;
    desk.goes_on(1, &room(&[("v-1", true)]), turns("t-0")).await;
    let it_said = spoken(desk.at_s, "Hello there!");
    desk.goes_on(5, &room(&[("v-1", true)]), it_said).await;
    let turned = desk
        .goes_on(5, &room(&[("v-1", false), ("v-2", true)]), turns("t-1"))
        .await;
    assert_eq!(turned.len(), 1, "the one of the morning");
    desk.goes_on(5, &room(&[("v-1", false)]), Fresh::default())
        .await;
    desk.at_s += 700;
    desk.goes_on(5, &room(&[("v-1", false)]), Fresh::default())
        .await;
    let turned = desk
        .goes_on(5, &room(&[("v-1", false), ("v-3", true)]), turns("t-1"))
        .await;
    assert_eq!(turned.len(), 1, "the one of the afternoon");
    assert!(turned[0].contains("facing (t-1)"), "{}", turned[0]);
}
