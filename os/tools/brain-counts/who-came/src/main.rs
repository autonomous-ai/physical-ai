//! Looks on stdin, one a line: {"t":us,"faces":[[x,y,w,h,score,m0x,m0y..m4y]]} in a 320 by 240 picture.
//! Through the eyes' own numbering and message, and the world's own code. One line a look out.
use pai_bus::{Header, Kind, Message};
use pai_eyes::{away::{Away, face_counts}, bus_out::{Ids, message}, faces::Face, who::{NEAR_ENOUGH, note_printed}};
use pai_world::{World, read::{Clock, Counts, Input, feed}};
use serde_json::{Value, json};
use std::io::BufRead;

fn wrap(input: Input, at: u64, value: Value) -> Message {
    let (topic, type_name) = input.topic_and_type();
    Message {
        header: Header { topic: topic.into(), kind: Kind::Event, enc: pai_bus::JSON.into(), type_name: type_name.map(Into::into), source: "eyes".into(),
            boot: "0123456789abcdef".into(), seq: 1, at_us: at, at_unix_ms: 1_900_000_000_000, expires_ms: None, clock: None },
        payload: serde_json::to_vec(&value).unwrap(), gap: 0, publisher_restarted: false, expired: false,
    }
}

fn main() {
    let (mut ids, mut away, mut world, mut counts) = (Ids::default(), Away::default(), World::new(), Counts::default());
    ids.follows = true;
    // `near`: the nearest face's print alone, as the eyes read it now. `each`: one new near face's a look.
    let each = std::env::args().any(|a| a == "each");
    // `told`: who is somebody else is said, and the nearest is read again every two seconds, as the check does.
    let told = std::env::args().any(|a| a == "told");
    let again_us = pai_eyes::who::RECOGNISE_EVERY.as_micros() as u64; let mut checked = 0;
    let mut printed = std::collections::VecDeque::new();
    for line in std::io::stdin().lock().lines() {
        let look: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let t = look["t"].as_u64().unwrap();
        let found: Vec<Face> = look["faces"].as_array().unwrap().iter().map(|f| {
            let n = |i: usize| f[i].as_f64().unwrap() as f32;
            Face { x: n(0), y: n(1), width: n(2), height: n(3), score: n(4), marks: std::array::from_fn(|k| (n(5 + 2 * k), n(6 + 2 * k))) }
        }).collect();
        let said = message(&found, &[], (320, 240), &mut ids, t);
        let tallest = found.iter().filter(|f| face_counts(f.score, f.height / 240.0)).map(|f| f.height / 240.0).max_by(f32::total_cmp);
        away.looked(t, tallest);
        let mut take = |input: Input, value: Value| feed(&mut world, input, &wrap(input, t, value), Clock { now_us: t, now_unix_ms: 1_900_000_000_000 }, &mut counts);
        if let Some(presence) = away.say(t) {
            take(Input::Presence, serde_json::to_value(presence).unwrap());
        }
        let again: std::collections::BTreeMap<_, _> = said.faces.iter().filter_map(|f| Some((f.id.clone(), format!("f{}", ids.was(f.id[1..].parse().ok()?)?)))).collect();
        let mut value = serde_json::to_value(&said).unwrap();
        value["again"] = json!(again);
        if told {
            let unlike: std::collections::BTreeMap<_, _> = said.faces.iter().filter_map(|f| { let o = ids.unlike(f.id[1..].parse().ok()?); (!o.is_empty()).then(|| (f.id.clone(), o.iter().map(|o| format!("f{o}")).collect::<Vec<_>>())) }).collect();
            value["unlike"] = json!(unlike);
        }
        take(Input::Faces, value);
        // The print is read after the look is said, as in `main.rs`, and counts from the next one.
        let heights: Vec<f32> = found.iter().map(|f| f.height / 240.0).collect();
        let nearest = (0..found.len()).filter(|i| heights[*i] >= NEAR_ENOUGH).max_by(|a, b| heights[*a].total_cmp(&heights[*b]));
        // The recognition's print of the nearest when its id is new, and with `each` the product's own choice of the others.
        let new = nearest.filter(|i| !printed.contains(&format!("f{}", ids.id_at(*i).unwrap())) || t >= checked + again_us);
        if new.is_some() { checked = t; }
        let other = if each { ids.unprinted(&heights).filter(|i| Some(*i) != nearest) } else { None };
        for i in other.into_iter().chain(new) {
            let print: Vec<f32> = look["prints"][i].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
            ids.printed(ids.id_at(i).unwrap(), &print);
            if Some(i) == nearest { note_printed(&mut printed, &format!("f{}", ids.id_at(i).unwrap())); }
        }
        let view = world.view(t, false);
        let events: Vec<Value> = world.take_events().into_iter().map(|e| json!([e.kind, e.r#ref])).collect();
        println!("{}", json!({"t": t, "again": again, "ids": said.faces.iter().map(|f| f.id.clone()).collect::<Vec<_>>(),
            "people": view.people.iter().map(|p| json!([p.track, p.ids, p.here_s])).collect::<Vec<_>>(), "events": events}));
    }
}
