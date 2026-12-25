use super::*;

fn light(on: bool, colour: &str, level: u8) -> Light {
    Light {
        on,
        colour: colour.into(),
        level,
    }
}

/// A ring that shows what it is asked.
struct Fake {
    shown: Option<Light>,
    asked: Vec<Light>,
    /// A glow or a test drawn over the person's light.
    covered: bool,
}

impl Fake {
    fn showing(shown: Light) -> Self {
        Self {
            shown: Some(shown),
            asked: Vec::new(),
            covered: false,
        }
    }

    fn call(&mut self, to: &str) -> Outcome {
        match job(&json!({ "to": to }), self.shown.clone(), self.covered) {
            Job::Over(outcome) => outcome,
            Job::Ask { light, said } => {
                assert!(light.check().is_ok(), "{light:?}");
                self.shown = Some(light.clone());
                self.asked.push(light);
                Outcome::Done(said)
            }
        }
    }
}

fn on(lamp: &mut Fake) -> Outcome {
    lamp.call("on")
}
fn off(lamp: &mut Fake) -> Outcome {
    lamp.call("off")
}
fn colour(lamp: &mut Fake, colour: &str) -> Outcome {
    lamp.call(colour)
}
fn brighter(lamp: &mut Fake) -> Outcome {
    lamp.call("brighter")
}
fn dimmer(lamp: &mut Fake) -> Outcome {
    lamp.call("dimmer")
}
fn warmer(lamp: &mut Fake) -> Outcome {
    lamp.call("warmer")
}
fn cooler(lamp: &mut Fake) -> Outcome {
    lamp.call("cooler")
}

fn said(outcome: Outcome) -> String {
    match outcome {
        Outcome::Done(said) | Outcome::Already(said) => said,
        Outcome::Failed(said) => panic!("expected it done, was told: {said}"),
    }
}
/// Said, and nothing changed: an `Already`, never answered short (#1520).
fn already(outcome: Outcome) -> String {
    match outcome {
        Outcome::Already(said) => said,
        other => panic!("expected it already so, was told: {other:?}"),
    }
}

/// The reviewer on #993: with a skill's glow drawn over the person's
/// light, asking for the light that is theirs is still asked, so the
/// ring hears the person and the glow ends, and nothing is said to be
/// "already" so.
#[test]
fn a_glow_over_the_light_is_ended_by_asking_for_the_persons_own_light() {
    let covered = |shown: Light| Fake {
        covered: true,
        ..Fake::showing(shown)
    };
    let mut lamp = covered(light(true, "blue", 3));
    assert_eq!(said(colour(&mut lamp, "blue")), "My light is blue now.");
    assert_eq!(said(on(&mut lamp)), "My light is on, blue.");
    assert_eq!(lamp.asked, [light(true, "blue", 3), light(true, "blue", 3)]);
    let mut dark = covered(light(false, "warm", 1));
    assert_eq!(
        said(off(&mut dark)),
        "My light is off. The faint glow that is left shows I am still listening."
    );
    assert_eq!(dark.asked, [light(false, "warm", 1)]);
    assert_eq!(
        said(dimmer(&mut dark)),
        "My light is off. The faint glow that is left shows I am still listening."
    );
    let mut top = covered(light(true, "pink", 5));
    assert_eq!(said(brighter(&mut top)), "My light is at its brightest.");
    let mut bottom = covered(light(true, "pink", 1));
    assert_eq!(said(dimmer(&mut bottom)), "My light is at its dimmest.");
    assert_eq!((top.asked.len(), bottom.asked.len()), (1, 1));
    // At either end of the warmth too (the reviewer on #1316).
    let mut warmest = covered(light(true, "orange", 3));
    assert_eq!(
        said(warmer(&mut warmest)),
        "My light is on, as warm as it goes, orange."
    );
    let mut coolest = covered(light(true, "white", 3));
    assert_eq!(
        said(cooler(&mut coolest)),
        "My light is on, as cool as it goes, white."
    );
    assert_eq!((warmest.asked.len(), coolest.asked.len()), (1, 1));
}

/// The first builder, 17 Oct 14:16: "Can you make your light a little
/// warmer?" got "my light is a fixed color". Warmer and cooler step
/// along white, warm and orange at the light's level, stop at the ends,
/// bring another colour to warm or white, and switch a light on.
#[test]
fn warmer_and_cooler_step_along_white_warm_and_orange() {
    let mut lamp = Fake::showing(light(true, "white", 3));
    assert_eq!(
        said(warmer(&mut lamp)),
        "My light is a step warmer, from white to warm white."
    );
    assert_eq!(
        said(warmer(&mut lamp)),
        "My light is a step warmer, from warm white to orange."
    );
    assert_eq!(
        already(warmer(&mut lamp)),
        "My light is already as warm as it goes, orange."
    );
    // Cooler from orange is said with its way first and warm as a warm
    // white, never as "warm now" (#1367's scene: "warmed it up a step").
    assert_eq!(
        said(cooler(&mut lamp)),
        "My light is a step cooler, from orange to warm white."
    );
    assert_eq!(
        said(cooler(&mut lamp)),
        "My light is a step cooler, from warm white to white."
    );
    assert_eq!(
        already(cooler(&mut lamp)),
        "My light is already as cool as it goes, white."
    );
    assert_eq!(
        lamp.asked,
        [
            light(true, "warm", 3),
            light(true, "orange", 3),
            light(true, "warm", 3),
            light(true, "white", 3),
        ]
    );
    // Off the scale, no step: only what it is now.
    let mut blue = Fake::showing(light(true, "blue", 2));
    assert_eq!(said(warmer(&mut blue)), "My light is warm white now.");
    let mut green = Fake::showing(light(true, "green", 4));
    assert_eq!(said(cooler(&mut green)), "My light is white now.");
    let mut dark = Fake::showing(light(false, "white", 1));
    assert_eq!(
        said(warmer(&mut dark)),
        "My light is a step warmer, from white to warm white."
    );
    assert_eq!(dark.asked, [light(true, "warm", 1)]);
    let mut dark_end = Fake::showing(light(false, "orange", 2));
    assert_eq!(
        said(warmer(&mut dark_end)),
        "My light is on, as warm as it goes, orange."
    );
}

#[test]
fn on_and_off_keep_the_colour_and_the_level_and_neither_is_asked_twice() {
    let mut lamp = Fake::showing(light(false, "blue", 3));
    assert_eq!(said(on(&mut lamp)), "My light is on, blue.");
    assert_eq!(lamp.shown, Some(light(true, "blue", 3)));
    assert_eq!(already(on(&mut lamp)), "My light is already on.");
    // Nothing changed: an `Already`, never answered short (#1520).
    assert!(matches!(on(&mut lamp), Outcome::Already(_)));
    assert_eq!(
        said(off(&mut lamp)),
        "My light is off. The faint glow that is left shows I am still listening."
    );
    assert_eq!(lamp.shown, Some(light(false, "blue", 3)));
    assert_eq!(already(off(&mut lamp)), "My light is already off.");
    assert_eq!(
        lamp.asked,
        [light(true, "blue", 3), light(false, "blue", 3)]
    );
}

#[test]
fn a_colour_is_set_by_name_said_by_name_and_switches_the_light_on() {
    let mut lamp = Fake::showing(light(true, "warm", 2));
    assert_eq!(said(colour(&mut lamp, "blue")), "My light is blue now.");
    assert_eq!(lamp.shown, Some(light(true, "blue", 2)));
    assert_eq!(
        already(colour(&mut lamp, "blue")),
        "My light is already blue."
    );
    assert_eq!(lamp.asked.len(), 1);
    // Off and already that colour: asked for a colour, it comes on.
    let mut dark = Fake::showing(light(false, "blue", 4));
    assert_eq!(said(colour(&mut dark, "blue")), "My light is blue now.");
    assert_eq!(dark.shown, Some(light(true, "blue", 4)));
    // Warm is said as a warm white in every answer, as after a step (El
    // on #1476): one colour, one name.
    let mut warm = Fake::showing(light(false, "blue", 2));
    assert_eq!(
        said(colour(&mut warm, "warm")),
        "My light is warm white now."
    );
    assert_eq!(warm.shown, Some(light(true, "warm", 2)));
    assert_eq!(
        said(colour(&mut warm, "warm")),
        "My light is already warm white."
    );
    let mut off_warm = Fake::showing(light(false, "warm", 2));
    assert_eq!(said(on(&mut off_warm)), "My light is on, warm white.");
    // A word that is not one of the ten is refused before anything is
    // read or asked.
    let mut lamp = Fake::showing(light(true, "warm", 2));
    for odd in ["beige", "", "Blue", "#0000ff"] {
        assert_eq!(colour(&mut lamp, odd), Outcome::Failed(NO_SUCH.into()));
    }
    assert!(lamp.asked.is_empty());
}

#[test]
fn brighter_and_dimmer_are_one_level_keep_the_colour_and_stop_at_the_ends() {
    let mut lamp = Fake::showing(light(true, "pink", 3));
    assert_eq!(
        said(brighter(&mut lamp)),
        "My light is a step brighter, at level 4 of 5."
    );
    assert_eq!(
        said(brighter(&mut lamp)),
        "My light is a step brighter, at level 5 of 5."
    );
    assert_eq!(lamp.shown, Some(light(true, "pink", 5)));
    assert_eq!(
        already(brighter(&mut lamp)),
        "My light is already at its brightest."
    );
    for level in [4, 3, 2, 1] {
        assert_eq!(
            said(dimmer(&mut lamp)),
            format!("My light is a step dimmer, at level {level} of 5.")
        );
    }
    // The lowest level is not off, and dimmer does not switch it off.
    assert_eq!(
        already(dimmer(&mut lamp)),
        "My light is already at its dimmest. I can switch it off if you like."
    );
    assert_eq!(lamp.shown, Some(light(true, "pink", 1)));
    assert_eq!(lamp.asked.len(), 6);
    // Off: brighter brings it on as it was, and dimmer has nothing to do.
    let mut dark = Fake::showing(light(false, "green", 2));
    assert_eq!(already(dimmer(&mut dark)), "My light is already off.");
    assert_eq!(
        said(brighter(&mut dark)),
        "My light is on, at level 2 of 5."
    );
    assert_eq!(dark.shown, Some(light(true, "green", 2)));
}

/// A level by its number, said as a word or a number: on, in the colour it had.
#[test]
fn a_level_is_set_by_its_number_and_switches_the_light_on() {
    let mut lamp = Fake::showing(light(false, "pink", 2));
    assert_eq!(said(lamp.call("5")), "My light is at level 5 of 5 now.");
    assert_eq!(lamp.shown, Some(light(true, "pink", 5)));
    assert_eq!(
        already(lamp.call("5")),
        "My light is already at level 5 of 5."
    );
    let number = job(&json!({"to": 1}), lamp.shown.clone(), false);
    let wanted = light(true, "pink", 1);
    assert!(matches!(number, Job::Ask { light, .. } if light == wanted));
}

/// Nobody says what the ring shows: whatever is asked, it says so, and asks nothing.
#[test]
fn a_light_that_cannot_be_read_is_said_so() {
    for to in offered() {
        let unread = Job::Over(Outcome::Failed(UNREAD.into()));
        assert_eq!(job(&json!({ "to": to }), None, false), unread, "{to}");
    }
}

/// One word it knows, and nothing else.
#[test]
fn what_the_light_cannot_do_is_refused() {
    let refused = Job::Over(Outcome::Failed(NO_SUCH.into()));
    for args in [
        json!({"to": "blue", "rgb": [1, 2, 3]}),
        json!({"colour": "blue"}),
        json!({"to": "0"}),
        json!({"to": 6}),
        json!({"to": "blue", "seconds": 0}),
        json!({"to": "blue", "seconds": "ten"}),
        json!({"to": "blue", "pattern": "breathe"}),
        json!({"to": "blue", "seconds": 5, "pattern": "blink"}),
        json!({"to": null}),
        json!({}),
        Value::Null,
    ] {
        let shown = Some(light(true, "warm", 2));
        assert_eq!(job(&args, shown, false), refused, "{args}");
    }
}

/// What the model may name, as the tool says it.
fn offered() -> Vec<String> {
    let [tool] = catalog().try_into().unwrap();
    let to = tool.parameters.unwrap()["properties"]["to"]["enum"].clone();
    serde_json::from_value(to).unwrap()
}

/// One tool, which `pai-act` sends here, and every word it offers is one the light takes: six ways,
/// ten colours, five levels.
#[test]
fn the_one_tool_offers_what_the_light_takes() {
    use pai_msgs::ActionServer;
    assert_eq!(ActionServer::of_setting(LIGHT), Some(ActionServer::Light));
    let offered = offered();
    assert_eq!(offered.len(), 21);
    for to in offered {
        let stays = Asked {
            to: to.clone(),
            whole: None,
            seconds: None,
            pattern: None,
        };
        assert_eq!(asked(&json!({ "to": to })), Some(stays));
    }
}

/// Colour and level at once, as the app sets it: whole and alone, and what is no light is refused.
#[test]
fn a_whole_light_is_asked_for_as_it_is() {
    let warm = light(true, "warm", 2);
    let whole = |light: Value| json!({ "light": light });
    let pink = whole(json!(light(true, "pink", 1)));
    let asks = job(&pink, Some(warm.clone()), false);
    assert_eq!(asks, ask(light(true, "pink", 1), "My light is pink now."));
    assert_eq!(asked(&pink).unwrap().to, "pink");
    let same = job(&whole(json!(warm)), Some(warm.clone()), false);
    assert_eq!(same, super::already("My light is already like that."));
    let dark = whole(json!(light(false, "warm", 2)));
    assert_eq!(asked(&dark).unwrap().to, "off");
    let mud = whole(json!({"on": true, "colour": "mud", "level": 1}));
    assert_eq!(asked(&mud), None);
    assert_eq!(
        asked(&whole(json!({"on": true, "colour": "pink", "level": 9}))),
        None
    );
    let with_time = json!({"light": light(true, "pink", 1), "seconds": 10});
    assert_eq!(asked(&with_time), None, "it stays");
}

/// For a while: asked for though it is so already, said with its time, and moving only where that
/// can be seen.
#[test]
fn a_light_for_a_while_says_how_long_and_moves_only_where_it_is_seen() {
    let warm = light(true, "warm", 2);
    let again = job(
        &json!({"to": "warm", "seconds": 5}),
        Some(warm.clone()),
        false,
    );
    assert!(matches!(again, Job::Ask { light, .. } if light == warm));
    for (seconds, time) in [
        (1, "1 second"),
        (10, "10 seconds"),
        (60, "1 minute"),
        (600, "10 minutes"),
        (3600, "1 hour"),
    ] {
        let said = for_a_while_line(&warm, seconds);
        assert!(
            said.contains(&format!(" for {time}, and then as it was")),
            "{said}"
        );
    }
}

/// A light asked to move is seen to move: too low for it, it is raised to where it can be, and no
/// further. A light that is off is not one to move.
#[test]
fn a_pattern_brings_the_light_it_is_seen_in() {
    for (kind, had, has) in [
        (PatternKind::Breathe, 1, 2),
        (PatternKind::Pulse, 1, 2),
        (PatternKind::Candle, 1, 3),
        (PatternKind::Candle, 2, 3),
        (PatternKind::Candle, 5, 5),
        (PatternKind::Breathe, 4, 4),
    ] {
        let (moves, lit) = pattern(kind, light(true, "red", had)).unwrap();
        assert_eq!((moves.kind, lit), (kind, light(true, "red", has)), "{had}");
        assert!(pattern(kind, light(false, "red", had)).is_none());
    }
}

/// What the model reads of the function `name`.
fn told(name: &str) -> &'static str {
    let all = catalog();
    all.iter().find(|f| f.name == name).unwrap().description
}

#[test]
fn white_and_warm_are_named_as_colours_not_brightness() {
    // lamp-4ace, 17 Oct 15:26 (the first builder on #1316): "make your
    // light white" and "make it whiter" each went to light_brighter.
    for colour in Light::COLOURS {
        assert!(told("light_colour").contains(colour), "{colour}");
    }
    assert!(told("light_colour").contains("not brightness"));
    assert!(told("light_brighter").contains("Not for white or whiter"));
    assert!(told("light_cooler").contains("whiter, a cooler white"));
    assert!(told("light_warmer").contains("Only a bare \"make it warm\""));
}

/// lamp-52e6, build 12104 (#6456): "Hold on, hey Lamp, make the light a
/// little warmer" was heard as "...a little warm." and no tool was called,
/// since light_colour took "make it warm" and light_warmer sent every "warm"
/// to light_colour. A little, a bit, a touch or slightly warm(er) or cool(er)
/// is a step; only a bare "make it warm" or "warm light" is the colour.
#[test]
fn a_little_warm_is_a_step_not_the_colour() {
    for (step, way) in [("light_warmer", "warm"), ("light_cooler", "cool")] {
        let text = told(step);
        let little = format!("a little, a bit, a touch or slightly {way} or {way}er");
        assert!(text.contains(&little), "{step}");
        assert!(text.contains(&format!("\"make the light a little {way}\" is a step")));
        assert!(text.contains("Only a bare"), "{step}");
        assert!(!text.contains("included, use light_colour"), "{step}");
    }
    let colour = told("light_colour");
    assert!(colour.contains("a bare \"make it warm\" or \"warm light\" is warm"));
    assert!(colour.contains("a little, a bit, a touch or slightly warm(er) or cool(er)"));
    assert!(colour.contains("use light_warmer or light_cooler"));
    for function in catalog() {
        assert!(function.description.len() <= 1_024, "{}", function.name);
    }
}

/// "Softer" alone is the light's (18 Oct, #1367), and "turn yourself" up or
/// down is the voice's (19 Oct, #1712).
#[test]
fn softer_is_the_light_and_turning_yourself_down_is_the_voice() {
    let (dimmer, brighter) = (told("light_dimmer"), told("light_brighter"));
    assert!(dimmer.contains("a touch softer"));
    assert!(dimmer.contains("nothing said of your voice or sound is your light"));
    assert!(dimmer.contains("turn the light down"));
    assert!(dimmer.contains("Not for \"turn yourself down\": that is your voice (volume_down)"));
    assert!(brighter.contains("turn the light up"));
    assert!(brighter.contains("Not for \"turn yourself up\": that is your voice (volume_up)"));
}
