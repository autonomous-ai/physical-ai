//! The light's seven functions `actions/call` has served since before the lamp's light became one
//! tool (`light {to}`): released programs call them by name, so on a lamp whose `pai-actions` no
//! longer does them each is asked of `act/ask` as `light`, as an app's own ask, and answered in the
//! shape `pai-actions` gave. Their names, arguments and words are as they were there.
//!
//! And the lasting light a program publishes on `light/command` ([`Lasting`]): asked there too, as
//! `light {light}`, where `pai-light` says which light the ring shows.
use crate::services::{LINE_WITHIN, Sockets, actions_has};
use pai_bus::Bus;
use pai_ipc::act_ask::{self, NotDone};
use pai_msgs::{ActFrom, Light, LightShow};
use serde_json::{Value, json};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// The bridge's name as it asks for the light.
const SOURCE: &str = "bridge";
/// The one tool the seven are asked as.
const TOOL: &str = "light";
const COLOUR: &str = "light_colour";

/// Each function by name, and what it is listed as.
const FUNCTIONS: [(&str, &str); 7] = [
    (
        "light_on",
        "Switch your own light on, when someone asks for light and names no colour.",
    ),
    ("light_off", "Switch your own light off."),
    (
        "light_colour",
        "Your light can change colour: set your own light to one of its colours by name: white, warm (a warm white), orange, yellow, red, pink, purple (violet), blue, cyan or green. White and warm are colours here, not brightness: \"make your light white\" is white, and a bare \"make it warm\" or \"warm light\" is warm. For a step from where it is, \"warmer\", \"cooler\", or a little, a bit, a touch or slightly warm(er) or cool(er), use light_warmer or light_cooler.",
    ),
    (
        "light_brighter",
        "Make your own light a step brighter, keeping its colour, when someone asks for more light or to turn the light up. Not for white or whiter: white is a colour (light_colour, or light_cooler for a step). Not for \"turn yourself up\": that is your voice (volume_up).",
    ),
    (
        "light_dimmer",
        "Make your own light a step dimmer, keeping its colour, when someone says it is too bright or harsh, or asks for it softer, a touch softer, gentler or lower, or to turn the light down. \"Softer\" with nothing said of your voice or sound is your light. Not for \"turn yourself down\": that is your voice (volume_down).",
    ),
    (
        "light_warmer",
        "Make your own light a step warmer in tone (white, then warm, then orange), keeping its brightness, when someone asks for it warmer, cosier or more golden, or a little, a bit, a touch or slightly warm or warmer (\"make the light a little warm\" is a step). Only a bare \"make it warm\" or \"warm light\", or another colour by name, is light_colour.",
    ),
    (
        "light_cooler",
        "Make your own light a step cooler in tone (orange, then warm, then white), keeping its brightness, when someone asks for it cooler, whiter, a cooler white, crisper or more like daylight, or a little, a bit, a touch or slightly cool or cooler (\"make the light a little cool\" is a step). Only a bare \"make it white\" or \"white light\", or another colour by name, is light_colour.",
    ),
];

const NOT_A_COLOUR: &str = "That is not a colour my light can show.";

/// What `args` ask of `light` under the name `name`, or what `pai-actions` answered when they ask
/// nothing it could do: the six others take nothing, `light_colour` one of the ten colours.
fn to(name: &str, args: &Value) -> Result<String, &'static str> {
    if name == COLOUR {
        return args
            .as_object()
            .filter(|args| args.len() == 1)
            .and_then(|args| args.get("colour"))
            .and_then(Value::as_str)
            .filter(|colour| Light::is_colour(colour))
            .map(str::to_owned)
            .ok_or(NOT_A_COLOUR);
    }
    let nothing = args.is_null() || args.as_object().is_some_and(serde_json::Map::is_empty);
    let word = name.strip_prefix("light_").filter(|_| nothing);
    word.map(str::to_owned).ok_or("I can't do that.")
}

/// Whether the lamp has a light to ask for: its ring's owner has said what it shows.
fn there(root: &Path) -> bool {
    pai_bus::Bus::new(root)
        .and_then(|bus| bus.latest(Light::TOPICS[1]))
        .is_ok_and(|said| said.is_some())
}

/// The answer to one of the seven; `None` for any other name, where `pai-actions` still does it
/// (an older lamp), and where there is no light.
pub(crate) async fn call(
    root: &Path,
    sockets: &Sockets,
    name: &str,
    args: &Value,
) -> Result<Option<Value>, String> {
    if FUNCTIONS.iter().all(|(known, _)| *known != name)
        || actions_has(&sockets.actions, name).await
        || !there(root)
    {
        return Ok(None);
    }
    let to = match to(name, args) {
        Ok(to) => to,
        Err(why) => return Ok(Some(json!({"ok": false, "error": why}))),
    };
    let root = root.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let args = json!({"to": to});
        match act_ask::call(
            &root,
            SOURCE,
            ActFrom::App,
            None,
            (TOOL, &args),
            LINE_WITHIN,
        ) {
            Ok(result) => Ok(Some(json!({"ok": true, "result": result}))),
            Err(NotDone::Said(why)) => Ok(Some(json!({"ok": false, "error": why}))),
            Err(NotDone::NotAsked(why)) => Ok(Some(json!({
                "ok": false, "code": why, "error": "the lamp can't change its light now"
            }))),
            Err(NotDone::Unknown) => Err("the lamp did not say whether its light changed".into()),
        }
    })
    .await
    .map_err(|_| "the ask for the light was lost".to_owned())?
}

/// The seven as `actions/tools` lists them, where there is a light; `actions/tools` adds those
/// `pai-actions` doesn't.
pub(crate) fn listed(root: &Path) -> Vec<Value> {
    if !there(root) {
        return Vec::new();
    }
    let one = |(name, description): &(&str, &str)| {
        let mut function = json!({"name": name, "description": description});
        if *name == COLOUR {
            function["parameters"] = json!({
                "type": "object",
                "properties": {"colour": {"type": "string", "enum": Light::COLOURS}},
                "required": ["colour"]
            });
        }
        function
    };
    FUNCTIONS.iter().map(one).collect()
}

/// The longest an ask for the lasting light is waited for: the ring shows it within 0.6 s, or the
/// light says that it could not confirm it.
const LASTING_WITHIN: Duration = Duration::from_secs(2);

/// How a program hears that its light was not taken, and why.
pub(crate) type Tell = Box<dyn FnOnce(&str) + Send>;

/// The lasting light programs ask for on `light/command`, on its way to `pai-act`. The lamp has one,
/// so all connections share this: one ask at a time, and of what comes meanwhile only the newest
/// waits, as the topic keeps only the newest. A program that asks faster than the ring shows it
/// loses steps, never order. What waits as its connection ends is still asked: a program gives the
/// light back as it goes.
#[derive(Clone, Default)]
pub(crate) struct Lasting(Arc<Mutex<Waiting>>);

#[derive(Default)]
struct Waiting {
    newest: Option<(Light, Tell)>,
    asking: bool,
}

impl Lasting {
    fn locked(&self) -> MutexGuard<'_, Waiting> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes one message of `light/command`, for the lamp on the bus at `root`; `tell` hears a no.
    /// False on an older lamp, whose ring reads the topic itself: it goes on the bus as it came.
    pub(crate) fn take(&self, root: &Path, value: &Value, tell: Tell) -> Result<bool, String> {
        if settles(root).is_none() {
            return Ok(false);
        }
        let light: Light = serde_json::from_value(value.clone()).map_err(|why| why.to_string())?;
        light.check().map_err(|why| why.0)?;
        let mut waiting = self.locked();
        waiting.newest = Some((light, tell));
        if !std::mem::replace(&mut waiting.asking, true) {
            tokio::spawn(self.clone().asking(root.to_path_buf()));
        }
        Ok(true)
    }

    async fn asking(self, root: PathBuf) {
        loop {
            let (light, tell) = {
                let mut waiting = self.locked();
                let Some(next) = waiting.newest.take() else {
                    waiting.asking = false;
                    return;
                };
                next
            };
            let at = root.clone();
            let no = tokio::task::spawn_blocking(move || lasting(&at, &light).err())
                .await
                .unwrap_or_else(|_| Some("the ask was lost".to_owned()));
            if let Some(why) = no {
                eprintln!("pai-bridge: a program's {}: {why}", Light::TOPICS[0]);
                tell(&why);
            }
        }
    }
}

/// Whether `pai-light` has said on the bus at `root` which light the ring shows, and if so whether
/// it still does. An older lamp has none.
fn settles(root: &Path) -> Option<bool> {
    let bus = Bus::new(root).ok()?;
    let said = bus.latest(LightShow::TOPIC).ok()??;
    Some(!said.header.expired_by(&bus.now()))
}

/// `light` asked of `pai-act` as the person's own light, whole; why not, in words.
fn lasting(root: &Path, light: &Light) -> Result<(), String> {
    let args = json!({"light": light});
    let asked = act_ask::call(
        root,
        SOURCE,
        ActFrom::App,
        None,
        (TOOL, &args),
        LASTING_WITHIN,
    );
    match asked {
        Ok(_) => Ok(()),
        // A `pai-act` from before it took this ask, or neither of the two there: an older version
        // put back on a lamp that has not started anew, where the topic holds the newer one's word.
        Err(NotDone::NotAsked(why))
            if why == "not_allowed" || why == "not_there" && settles(root) != Some(true) =>
        {
            on_the_bus(root, light).map_err(|why| format!("refused: {why}"))
        }
        // The light's own words: a no, or that it could not confirm it.
        Err(NotDone::Said(why)) => Err(why),
        Err(NotDone::NotAsked(why)) => Err(format!("refused: {why}")),
        Err(NotDone::Unknown) => Err("the lamp did not say whether its light changed".to_owned()),
    }
}

fn on_the_bus(root: &Path, light: &Light) -> io::Result<()> {
    Bus::new(root)?
        .publisher_declared(Light::TOPICS[0], &Light::declaration(), crate::feeds::NAME)?
        .publish_json(pai_bus::monotonic_us(), light)
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_ipc::private_call::fake_server;

    /// A root with a light said, and the sockets of a lamp whose `pai-actions` lists `tools`.
    fn lamp(tools: &str, lit: bool) -> (std::path::PathBuf, Sockets) {
        let root = pai_ipc::eyes_who::test_root();
        std::fs::create_dir(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        if lit {
            let mut state = bus
                .publisher_declared(Light::TOPICS[1], &Light::declaration(), "test")
                .unwrap();
            state
                .publish_json(1, &Light::new(true, "warm", 3).unwrap())
                .unwrap();
        }
        let sockets = Sockets::under(&root.join("run"));
        std::fs::create_dir_all(&sockets.actions).unwrap();
        std::fs::write(sockets.actions.join("tools.json"), tools).unwrap();
        (root, sockets)
    }

    fn run<T>(future: impl Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(future)
    }

    /// Each of the seven is asked of `act/ask` as `light {to}`, an app's own ask, and the
    /// action layer's answer comes back under `result`. The stand-in lets `light` through.
    #[test]
    fn the_seven_are_asked_as_light() {
        let (root, sockets) = lamp(r#"{"tools":[]}"#, true);
        let said = json!({"result": "Done.", "say": "Done."});
        let answer = json!({"turn": "given", "result": said});
        let act = fake_server(
            &root,
            (pai_msgs::ActAskReply::SERVICE, pai_msgs::ActAskReply::STEM),
            "pai-act.service",
            7,
            move |_| Some(answer.clone()),
        );
        let words = [
            ("light_on", "on"),
            ("light_off", "off"),
            ("light_colour", "blue"),
            ("light_brighter", "brighter"),
            ("light_dimmer", "dimmer"),
            ("light_warmer", "warmer"),
            ("light_cooler", "cooler"),
        ];
        for (name, to) in words {
            let args = if name == COLOUR {
                json!({"colour": to})
            } else {
                json!({})
            };
            assert_eq!(
                run(call(&root, &sockets, name, &args)),
                Ok(Some(json!({"ok": true, "result": said}))),
                "{name}"
            );
        }
        let asked = act.join().unwrap();
        for (asked, (name, to)) in asked.iter().zip(words) {
            assert_eq!(asked["from"], "app", "{name}");
            assert_eq!(asked["asked_by"], asked["id"], "{name}");
            assert_eq!(asked["action"]["what"], "light", "{name}");
            assert_eq!(asked["action"]["args"], json!({"to": to}), "{name}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    /// What `pai-actions` could not do is refused in its words, and nothing is asked.
    #[test]
    fn what_the_light_has_no_word_for_is_refused() {
        let (root, sockets) = lamp(r#"{"tools":[]}"#, true);
        let refused = |name, args: Value| {
            run(call(&root, &sockets, name, &args)).unwrap().unwrap()["error"].clone()
        };
        for args in [
            json!({}),
            json!({"colour": "beige"}),
            json!({"colour": "blue", "rgb": [1, 2, 3]}),
        ] {
            assert_eq!(refused(COLOUR, args), NOT_A_COLOUR);
        }
        assert_eq!(refused("light_on", json!({"level": 5})), "I can't do that.");
        let _ = std::fs::remove_dir_all(root);
    }

    /// A lamp whose `pai-actions` still lists a function keeps it, a lamp with no light lists
    /// none, and no other name is the light's.
    #[test]
    fn an_older_lamp_and_a_lamp_with_no_light_are_left_to_pai_actions() {
        let (root, sockets) = lamp(r#"{"tools":[{"name":"light_on"}]}"#, true);
        for name in ["light_on", "light", "light_up", "volume_up"] {
            assert_eq!(run(call(&root, &sockets, name, &json!({}))), Ok(None));
        }
        assert_eq!(listed(&root).len(), 7);
        let _ = std::fs::remove_dir_all(root);
        let (root, sockets) = lamp(r#"{"tools":[]}"#, false);
        assert_eq!(run(call(&root, &sockets, "light_on", &json!({}))), Ok(None));
        assert!(listed(&root).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    /// `pai-light`'s word of what the ring shows, on the bus at `root`, good for `lasts`.
    fn light_shows(root: &Path, lasts: Duration) {
        let bus = Bus::new(root).unwrap();
        let mut show = bus
            .publisher_declared(LightShow::TOPIC, &LightShow::declaration(), "light")
            .unwrap();
        show.expires_after(Some(lasts));
        show.publish_json(pai_bus::monotonic_us(), &json!({}))
            .unwrap();
    }

    /// What was asked, once `lights` are published in a row and all that waits is asked; and what
    /// the program was told. The stand-in answers with `answers`, each after a tenth of a second.
    fn publish(lights: &[Value], answers: Vec<Value>) -> (Vec<Value>, Vec<String>) {
        let (root, _) = lamp("{}", false);
        light_shows(&root, Duration::from_secs(3));
        let count = answers.len();
        let mut answers = answers.into_iter();
        let act = fake_server(
            &root,
            (pai_msgs::ActAskReply::SERVICE, pai_msgs::ActAskReply::STEM),
            "pai-act.service",
            count,
            move |_| {
                std::thread::sleep(Duration::from_millis(100));
                answers.next()
            },
        );
        let told = Arc::new(Mutex::new(Vec::new()));
        run(async {
            let lasting = Lasting::default();
            for light in lights {
                let told = told.clone();
                let tell = Box::new(move |why: &str| told.lock().unwrap().push(why.to_owned()));
                assert_eq!(lasting.take(&root, light, tell), Ok(true));
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            while lasting.locked().asking {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        });
        let asked = act.join().unwrap();
        let on_bus = Bus::new(&root).unwrap().latest(Light::TOPICS[0]).unwrap();
        assert!(on_bus.is_none(), "asked, not written past pai-act");
        std::fs::remove_dir_all(root).unwrap();
        (asked, Arc::into_inner(told).unwrap().into_inner().unwrap())
    }

    #[test]
    fn the_lasting_light_is_asked_whole_and_only_the_newest_waits() {
        let light = |level: u8| json!({"on": true, "colour": "blue", "level": level});
        let given = json!({"turn": "given", "result": {}});
        let lights = [light(1), light(2), light(3), light(4)];
        let (asked, told) = publish(&lights, vec![given.clone(), given]);
        let args: Vec<_> = asked.iter().map(|ask| &ask["action"]["args"]).collect();
        assert_eq!(
            args,
            [&json!({"light": light(1)}), &json!({"light": light(4)})]
        );
        for ask in &asked {
            assert_eq!(ask["action"]["what"], "light");
            assert_eq!(ask["from"], "app");
            assert_eq!(ask["asked_by"], ask["id"], "for nobody by name");
        }
        assert_eq!(told, [""; 0]);
    }

    #[test]
    fn a_no_is_told_with_its_why() {
        let light = json!({"on": false, "colour": "warm", "level": 2});
        for (answer, words) in [
            (
                json!({"turn": "refused", "why": "bad_request"}),
                "refused: bad_request",
            ),
            (
                json!({"turn": "refused", "why": "refused", "result": {"error": "I can't."}}),
                "I can't.",
            ),
            (
                json!({"turn": "refused", "why": "no_answer"}),
                "the lamp did not say whether its light changed",
            ),
        ] {
            let (asked, told) = publish(std::slice::from_ref(&light), vec![answer]);
            assert_eq!((asked.len(), told), (1, vec![words.to_owned()]));
        }
    }

    #[test]
    fn a_pai_act_that_does_not_take_it_yet_leaves_it_to_the_topic() {
        let (root, _) = lamp("{}", false);
        light_shows(&root, Duration::from_secs(3));
        let act = fake_server(
            &root,
            (pai_msgs::ActAskReply::SERVICE, pai_msgs::ActAskReply::STEM),
            "pai-act.service",
            1,
            |_| Some(json!({"turn": "refused", "why": "not_allowed"})),
        );
        let blue = Light::new(true, "blue", 3).unwrap();
        assert_eq!(lasting(&root, &blue), Ok(()));
        act.join().unwrap();
        let kept = Bus::new(&root).unwrap().latest(Light::TOPICS[0]).unwrap();
        assert_eq!(kept.unwrap().json().unwrap(), json!(blue));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// An older lamp has no `pai-light`; one with an older version put back has only its last word.
    #[test]
    fn on_an_older_lamp_the_light_is_the_topics() {
        let light = json!({"on": true, "colour": "blue", "level": 3});
        let (root, _) = lamp("{}", false);
        let unheard = || Box::new(|why: &str| assert_eq!(why, "")) as Tell;
        assert_eq!(Lasting::default().take(&root, &light, unheard()), Ok(false));
        light_shows(&root, Duration::from_millis(1));
        while settles(&root) == Some(true) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let blue = serde_json::from_value(light.clone()).unwrap();
        assert_eq!(lasting(&root, &blue), Ok(()));
        let bus = Bus::new(&root).unwrap();
        let kept = bus.latest(Light::TOPICS[0]).unwrap().unwrap();
        assert_eq!(kept.json().unwrap(), light);
        // With `pai-light` there and `pai-act` not, it is no older lamp: a no, in words.
        light_shows(&root, Duration::from_secs(3));
        assert_eq!(lasting(&root, &blue), Err("refused: not_there".into()));
        let no_light = json!({"on": true, "colour": "mauve", "level": 3});
        assert!(
            Lasting::default()
                .take(&root, &no_light, unheard())
                .is_err()
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
