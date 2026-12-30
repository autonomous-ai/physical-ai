//! A lamp that was put to sleep, muted or shut by its slide, and one that has just woken: its eyes and ears are shut on purpose, so nothing is noticed that could be
//! thought about, and what was in between is one thing (the page on #13196, 30 December, 4, 6, 10 and 16).
use super::*;

/// The desk with somebody at it, as `world/state` says it while the lamp sleeps, or awake.
fn desk(asleep: bool, visit: &str, facing: bool) -> View {
    let mut world = json!({"room": "quiet", "here": {"someone": true}, "air": {"feel": "fresh"}, "muted": asleep,
        "seen": {"light": {"dark": false}}, "people": [{"track": "t-1", "visit": {"id": visit}, "facing": facing}]});
    if asleep {
        world["people"] = json!([]);
        world["here"] = json!({});
    }
    View {
        now: pai_mind::now::Now::of(&world),
        world,
        clock: Some((22 * 60, 2)),
        closed: asleep,
        sent_to_sleep: asleep,
        ..awake()
    }
}

struct Lamp {
    model: std::sync::Arc<Scripted>,
    stream: Stream,
    at_s: u64,
}

impl Lamp {
    /// Awake, and it has thought once, saying `waits` of what it waits for.
    async fn awake(waits: &str) -> Self {
        let first = RECORD.replace("actions:", &format!("waits for: {waits}\nactions:"));
        let mut turns = vec![Turn::says(&[&first])];
        turns.extend(vec![Turn::says(&[RECORD]); 400]);
        let model = Scripted::new(turns);
        let stream = Stream::new(model.clone(), "opening".into())
            .marked("run")
            .only_for_what_it_waits_for();
        let mut lamp = Self {
            model,
            stream,
            at_s: 10,
        };
        assert_eq!(lamp.for_s(5, 1, &desk(false, "v-1", false), &[]).await, 1);
        lamp
    }

    /// `long_s` seconds, looked at every `step_s`; `events` come with the first look. How many thoughts begin.
    async fn for_s(
        &mut self,
        long_s: u64,
        step_s: u64,
        view: &View,
        events: &[(&str, bool)],
    ) -> usize {
        let before = self.model.asked().len();
        let mut fresh = Fresh {
            events: events
                .iter()
                .filter(|(_, begins)| *begins)
                .map(|(told, _)| (*told).into())
                .collect(),
            own: events
                .iter()
                .filter(|(_, begins)| !*begins)
                .map(|(told, _)| (*told).into())
                .collect(),
            begins: events.iter().any(|(_, begins)| *begins),
            stirred: events.iter().any(|(_, begins)| *begins),
            ..Fresh::default()
        };
        for at_s in (self.at_s..self.at_s + long_s).step_by(step_s as usize) {
            let at_us = at_s * 1_000_000;
            if !view.closed {
                fresh.frames = vec![a_desk(at_us, at_s as usize % 4, false)];
            }
            self.stream.poll(at_us, view, std::mem::take(&mut fresh));
            for later in 1..4 {
                tokio::time::sleep(Duration::from_millis(1)).await;
                self.stream.poll(at_us + later, view, Fresh::default());
            }
        }
        self.at_s += long_s;
        self.model.asked().len() - before
    }

    async fn sleeps(&mut self, long_s: u64) -> usize {
        self.stream.eyes_closed();
        self.for_s(long_s, 5, &desk(true, "v-1", false), &[("muted", false)])
            .await
    }
}

/// An hour asleep, and it asks nobody anything, though it had said that it would look up again in ten minutes.
#[tokio::test]
async fn asleep_it_asks_nobody() {
    let mut lamp = Lamp::awake("another person; look up in 10 minutes").await;
    assert_eq!(lamp.sleeps(3600).await, 0);
}

/// It wakes, and all is as it was: one thought, and none for each spot that it has nothing to hold against.
#[tokio::test]
async fn awake_again_it_thinks_once() {
    let mut lamp = Lamp::awake("another person").await;
    assert_eq!(lamp.sleeps(3600).await, 0);
    let view = desk(false, "v-1", false);
    assert_eq!(lamp.for_s(300, 1, &view, &[("unmuted", true)]).await, 1);
    // And it is told that it doesn't know, and nothing of that hour as if it had listened.
    let told = &lamp.model.asked()[1].words;
    let shut = "for 1 h your eyes and ears were shut, as somebody wanted it: you don't know what was in between";
    assert_eq!(told.matches(shut).count(), 1, "{told}");
    assert!(!told.contains("Nothing has been said for"), "{told}");
}

/// Five minutes later it has listened for five, and says so; and it isn't told of the sleep a second time.
#[tokio::test]
async fn a_quiet_after_the_sleep_is_counted_from_its_end() {
    let mut lamp = Lamp::awake("another person").await;
    lamp.sleeps(3600).await;
    let view = desk(false, "v-1", false);
    lamp.for_s(300, 1, &view, &[("unmuted", true)]).await;
    assert_eq!(lamp.for_s(5, 1, &view, &[("arrived (t-2)", true)]).await, 1);
    let told = &lamp.model.asked()[2].words;
    assert!(told.contains("Nothing has been said for 5 min"), "{told}");
    assert!(!told.contains("your eyes and ears were shut"), "{told}");
}

/// Asleep, what was promised for an hour is thought about when that has come, and the air that is felt meanwhile is told with it or the next.
#[tokio::test]
async fn asleep_an_hour_it_named_still_comes() {
    let mut lamp = Lamp::awake("at 22:10 whether they are asleep").await;
    lamp.stream.eyes_closed();
    let mut view = desk(true, "v-1", false);
    assert_eq!(lamp.for_s(300, 5, &view, &[("muted", false)]).await, 0);
    view.clock = Some((22 * 60 + 10, 2));
    assert_eq!(lamp.for_s(600, 5, &view, &[]).await, 1);
    assert_eq!(lamp.for_s(600, 5, &view, &[("air", false)]).await, 0);
}

/// Somebody else sits there, and turns to it a while later.
#[tokio::test]
async fn somebody_new_after_the_sleep_is_met_once() {
    let mut lamp = Lamp::awake("another person").await;
    assert_eq!(lamp.sleeps(3600).await, 0);
    let woke = lamp
        .for_s(20, 1, &desk(false, "v-2", false), &[("unmuted", true)])
        .await;
    let turned = lamp.for_s(280, 1, &desk(false, "v-2", true), &[]).await;
    assert_eq!((woke, turned), (1, 1));
}

/// The slide shut and open again within a second, three times.
#[tokio::test]
async fn a_slide_that_flips_is_no_room_full_of_news() {
    let mut lamp = Lamp::awake("nothing").await;
    let mut thoughts = 0;
    for _ in 0..3 {
        let shut = View {
            sent_to_sleep: false,
            ..desk(true, "v-1", false)
        };
        lamp.stream.eyes_closed();
        thoughts += lamp.for_s(1, 1, &shut, &[("slide_shut", false)]).await;
        thoughts += lamp
            .for_s(1, 1, &desk(false, "v-1", false), &[("slide_open", true)])
            .await;
    }
    thoughts += lamp.for_s(300, 1, &desk(false, "v-1", false), &[]).await;
    assert!(thoughts <= 3, "{thoughts}");
}
