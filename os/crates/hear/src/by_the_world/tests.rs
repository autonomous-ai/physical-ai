use super::*;
use pai_bus::{
    Publisher,
    service::{Caller, Server, Writer},
};
use serde_json::{Value, json};
use std::sync::Mutex;

/// A `pai-world` that says `world/state` and, if it is asked, its part.
struct World {
    bus: Bus,
    state: Publisher,
    part: Publisher,
    now: Arc<Mutex<WorldPart>>,
}

impl World {
    fn new(root: &std::path::Path) -> Self {
        let bus = Bus::new(root).unwrap();
        let state = WorldState::declaration();
        let topic = WorldPart::topic(WorldMe::PART).unwrap();
        let now = Arc::new(Mutex::new(me(1, 1, json!({}))));
        let caller = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-hear.service".into()),
        };
        // As root here: a Mac has no user of the lamp's.
        let allowed = &[Writer::new("pai-hear.service", "root")];
        let (name, stem) = (WorldAsk::NAME, WorldAsk::STEM);
        let mut asked =
            Server::bind_private_for_test(&bus, name, stem, "world", allowed, caller).unwrap();
        let has = now.clone();
        thread::spawn(move || {
            while let Ok(request) = asked.recv(Duration::from_secs(20)) {
                let Some(request) = request else { return };
                let of = serde_json::from_value(request.body.clone()).unwrap();
                let has = has.lock().unwrap().clone();
                let answer = WorldAnswer::to(&of, |_| Some(&has));
                asked
                    .reply(request, Ok(serde_json::to_value(answer).unwrap()))
                    .unwrap();
                asked.forget_kept();
            }
        });
        Self {
            state: bus
                .publisher_declared(WorldState::TOPIC, &state, "world")
                .unwrap(),
            part: bus
                .publisher_declared(&topic, &WorldPart::declaration(), "world")
                .unwrap(),
            now,
            bus,
        }
    }

    /// It is so from now on; said on its topic only if `aloud`.
    fn is(&mut self, part: WorldPart, aloud: bool) {
        if aloud {
            self.part.publish_json(monotonic_us(), &part).unwrap();
        }
        *self.now.lock().unwrap() = part;
    }

    fn says(&mut self) {
        let part = self.now.lock().unwrap().clone();
        let parts = json!({"run_us": part.run_us, "n": {"me": part.n}});
        self.state
            .publish_json(monotonic_us(), &json!({ "parts": parts }))
            .unwrap();
    }
}

fn me(run_us: u64, n: u64, body: Value) -> WorldPart {
    WorldPart {
        name: WorldMe::PART.into(),
        run_us,
        n,
        forgot_us: None,
        body,
    }
}

fn speaks(language: Option<&str>) -> Value {
    json!({"language": {"language": language}})
}

/// Looks until the world has said another language than `before`, for as long as a crowded Mac may take.
fn next(by: &mut ByTheWorld, before: Option<&SetupLanguage>) -> SetupLanguage {
    for _ in 0..1_000 {
        by.look();
        if by.world.as_ref() != before {
            return by.world.clone().unwrap();
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the world's word never came");
}

#[test]
fn the_world_says_the_language_too_and_not_known_leaves_the_one_that_was_known() {
    let root = tempfile::Builder::new()
        .prefix("htw")
        .tempdir_in("/tmp")
        .unwrap();
    let mut world = World::new(root.path());
    // Said before the ear was there: it has to ask.
    world.is(me(1, 1, speaks(Some("vi"))), true);
    let mut by = ByTheWorld::begin(&world.bus).unwrap();
    assert_eq!(by.stands(), "not said by the world");
    by.set(&SetupLanguage::of_text(Some("vi")));
    world.says();
    let vi = next(&mut by, None);
    assert_eq!((name(&vi), by.stands()), ("vi", "the same by both"));

    // Begun anew, with no word yet of the language; and a world of before its parts.
    world.is(me(2, 1, json!({})), true);
    world.says();
    world
        .state
        .publish_json(monotonic_us(), &json!({}))
        .unwrap();
    thread::sleep(Duration::from_millis(300));
    by.look();
    assert_eq!(
        (name(by.world.as_ref().unwrap()), by.stands()),
        ("vi", "the same by both")
    );

    // Its owner chooses another: said on its topic, and the setting's own word isn't there yet.
    world.is(me(2, 2, speaks(Some("ja"))), true);
    world.says();
    let ja = next(&mut by, Some(&vi));
    assert_eq!((name(&ja), by.stands()), ("ja", "another by the setting"));
    by.set(&SetupLanguage::of_text(Some("ja")));
    assert_eq!(by.stands(), "the same by both");

    // None chosen is a word too. This one's message was missed.
    world.is(me(2, 3, speaks(None)), false);
    world.says();
    let none = next(&mut by, Some(&ja));
    assert_eq!(
        (name(&none), by.stands()),
        ("none chosen", "another by the setting")
    );
}
