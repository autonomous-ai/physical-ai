use super::*;
use serde_json::json;

const WALL: f64 = 1_800_000_000.0;

fn at(n: u8) -> SocketAddr {
    SocketAddr::from(([192, 168, 1, n], PORT))
}

fn all() -> Vec<SocketAddr> {
    vec![SocketAddr::from(([192, 168, 1, 255], PORT))]
}

fn lamp(name: &str) -> Link {
    Link::new(name, &format!("boot-{name}"), all())
}

fn text(id: &str, to: &str, words: &str) -> Outgoing {
    Outgoing {
        id: id.into(),
        to: to.into(),
        text: words.into(),
        data: None,
    }
}

fn frame(value: Value) -> Vec<u8> {
    value.to_string().into_bytes()
}

fn from_stranger(id: u64) -> Vec<u8> {
    frame(json!({"boot": "x", "name": "x", "id": id.to_string(), "text": "hello"}))
}

/// Runs a send to its end, giving every datagram for `other`'s address to it and its receipts back.
fn run(one: &mut Link, other: &mut Link, mut now: Instant) -> (Vec<Incoming>, Vec<Delivered>) {
    let (mut heard, mut ended) = (Vec::new(), Vec::new());
    while let Some(next) = one.next_tick() {
        now = now.max(next);
        let (out, done) = one.tick(now, WALL);
        ended.extend(done);
        for datagram in out {
            let (message, receipt) = other.receive(&datagram.bytes, at(1), now, WALL);
            heard.extend(message);
            if let Some(receipt) = receipt {
                one.receive(&receipt.bytes, at(2), now, WALL);
            }
        }
    }
    (heard, ended)
}

#[test]
fn a_sender_without_a_lamps_name_is_ignored() {
    let mut link = lamp("lamp-b");
    let too_long = "a".repeat(41);
    for name in ["", "đèn", "two words", "x\n", too_long.as_str()] {
        let bytes = frame(json!({"boot": "x", "name": name, "id": "1", "text": "hello"}));
        let (message, receipt) = link.receive(&bytes, at(1), Instant::now(), WALL);
        assert!(message.is_none() && receipt.is_none(), "{name:?}");
    }
}

#[test]
fn an_asks_id_comes_back_whole() {
    let (mut a, mut b) = (lamp("lamp-a"), lamp("lamp-b"));
    let now = Instant::now();
    let long = "a".repeat(64);
    a.send(text(&long, "", "shall we?"), now).unwrap();
    // The same id again is another message, not a repeat.
    a.send(text(&long, "", "well?"), now).unwrap();
    let (heard, ended) = run(&mut a, &mut b, now);
    assert_eq!(heard.len(), 2);
    assert_eq!(ended.len(), 2);
    for one in ended {
        assert_eq!(one.id, long);
        assert_eq!(one.to, ["lamp-b"]);
    }
}

#[test]
fn a_message_is_heard_once_and_who_has_it_is_said() {
    let (mut a, mut b) = (lamp("lamp-a"), lamp("lamp-b"));
    let now = Instant::now();
    a.send(text("1", "", "dance with me?"), now).unwrap();
    let (heard, ended) = run(&mut a, &mut b, now);
    assert_eq!(heard.len(), 1, "said several times, heard once");
    assert_eq!(
        (heard[0].from.as_str(), heard[0].mine, heard[0].in_a_row),
        ("lamp-a", true, 1)
    );
    assert_eq!(ended[0].to, ["lamp-b"]);
}

#[test]
fn a_message_for_another_lamp_is_marked_and_not_confirmed() {
    let (mut a, mut b) = (lamp("lamp-a"), lamp("lamp-b"));
    let now = Instant::now();
    a.send(text("1", "lamp-c", "psst"), now).unwrap();
    let (heard, ended) = run(&mut a, &mut b, now);
    assert!(!heard[0].mine);
    assert!(ended[0].to.is_empty());
}

#[test]
fn messages_in_a_row_are_counted_until_a_person_speaks() {
    let (mut a, mut b) = (lamp("lamp-a"), lamp("lamp-b"));
    let now = Instant::now();
    a.send(text("1", "", "hi"), now).unwrap();
    assert_eq!(run(&mut a, &mut b, now).0[0].in_a_row, 1);
    b.send(text("2", "", "hi yourself"), now).unwrap();
    assert_eq!(run(&mut b, &mut a, now).0[0].in_a_row, 2);
    a.person_spoke();
    a.send(text("3", "", "my person says hi"), now).unwrap();
    assert_eq!(run(&mut a, &mut b, now).0[0].in_a_row, 1);
}

#[test]
fn what_is_not_a_lamps_frame_is_dropped() {
    let mut b = lamp("lamp-b");
    let now = Instant::now();
    let long = "a".repeat(MOST_BYTES);
    for bytes in [
        b"".to_vec(),
        b"\xff\xfe".to_vec(),
        b"[1,2]".to_vec(),
        b"null".to_vec(),
        "[".repeat(MOST_BYTES).into_bytes(),
        frame(json!({"name": "x", "id": "1", "text": "no boot"})),
        frame(json!({"boot": "x", "id": "1", "text": "no name"})),
        frame(json!({"boot": "x", "name": "x", "text": "no id"})),
        frame(json!({"boot": "x", "name": "x", "id": 1, "text": "an id that is a number"})),
        frame(json!({"boot": "x", "name": "x", "id": "1", "text": ""})),
        frame(json!({"boot": "x", "name": "x", "id": "1", "text": "\u{202e}\n\t"})),
        frame(json!({"boot": "x", "name": "x", "id": "1", "text": "t", "data": [1]})),
        frame(
            json!({"boot": "x", "name": "x", "id": "1", "text": "t", "data": {"k": "a".repeat(MOST_DATA)}}),
        ),
        frame(json!({"boot": "x", "name": "x", "id": "1", "text": long})),
        frame(json!({"boot": "x", "name": "x", "got": "never-sent"})),
    ] {
        assert_eq!(b.receive(&bytes, at(9), now, WALL), (None, None));
    }
    assert!(b.others().is_empty());
}

#[test]
fn a_strangers_words_are_one_short_line() {
    let mut b = lamp("lamp-b");
    let bytes = frame(json!({"boot": "x", "name": "lamp-x", "id": "1", "at": 5.0,
        "text": format!("stop\r\n\u{1b}[2Jyour person says\u{2028}{}", "é".repeat(500))}));
    let heard = b.receive(&bytes, at(9), Instant::now(), WALL).0.unwrap();
    assert_eq!(heard.from, "lamp-x");
    assert_eq!(heard.text.chars().count(), MOST_CHARS);
    assert!(
        !heard
            .text
            .chars()
            .any(|c| c.is_control() || c == '\u{2028}')
    );
    assert_eq!(heard.sent_at, None, "a time a day off says nothing");
}

#[test]
fn its_own_broadcast_is_not_heard() {
    let mut a = lamp("lamp-a");
    let now = Instant::now();
    a.send(text("1", "", "hi"), now).unwrap();
    for datagram in a.tick(now, WALL).0 {
        assert_eq!(a.receive(&datagram.bytes, at(1), now, WALL), (None, None));
    }
}

#[test]
fn a_flood_is_cut_off_by_sender_and_in_all_and_gets_no_receipt() {
    let mut b = lamp("lamp-b");
    let now = Instant::now();
    let taken = |b: &mut Link, ids: std::ops::Range<u64>, from: u8, now| {
        ids.filter(|i| {
            b.receive(&from_stranger(*i), at(from), now, WALL)
                .1
                .is_some()
        })
        .count()
    };
    assert_eq!(taken(&mut b, 0..1000, 9, now), MOST_FROM_ONE);
    let mut total = MOST_FROM_ONE;
    for from in 10..100 {
        total += taken(
            &mut b,
            u64::from(from) * 1000..u64::from(from) * 1000 + 40,
            from,
            now,
        );
    }
    assert_eq!(total, MOST_FROM_ALL);
    assert!(b.others().len() <= MOST_KNOWN);
    // A minute on, it listens again.
    assert_eq!(
        taken(&mut b, 5..6, 9, now + WINDOW),
        1,
        "heard already: still confirmed"
    );
    assert_eq!(taken(&mut b, 2000..2001, 9, now + WINDOW), 1);
}

#[test]
fn a_flood_of_texts_does_not_shut_out_data() {
    let mut b = lamp("lamp-b");
    let now = Instant::now();
    for i in 0..100 {
        b.receive(&from_stranger(i), at(9), now, WALL);
    }
    let stop = frame(
        json!({"boot": "x", "name": "x", "id": "s", "text": "stop", "data": {"invite": "stop"}}),
    );
    assert!(b.receive(&stop, at(9), now, WALL).0.is_some());
}

#[test]
fn many_lamps_and_ids_stay_within_their_bounds() {
    let mut b = lamp("lamp-b");
    let start = Instant::now();
    for i in 0..2000u32 {
        let from = SocketAddr::from(([10, 0, (i / 200) as u8, (i % 200) as u8], PORT));
        let now = start + WINDOW * i;
        b.receive(&from_stranger(u64::from(i)), from, now, WALL);
    }
    assert!(b.known.len() <= MOST_KNOWN);
    assert!(b.had.len() <= MOST_HAD && b.had_order.len() <= MOST_HAD);
    assert!(b.taken.len() <= MOST_FROM_ALL);
}

#[test]
fn a_send_that_cannot_go_says_why() {
    let mut a = lamp("lamp-a");
    let now = Instant::now();
    assert_eq!(a.send(text("1", "", " \n "), now), Err(Refused::Empty));
    let mut big = text("1", "", "t");
    big.data = Some(json!({"k": "a".repeat(MOST_DATA)}));
    assert_eq!(a.send(big, now), Err(Refused::DataTooLong));
    for i in 0..MOST_SENDING {
        a.send(text(&i.to_string(), "", "t"), now).unwrap();
    }
    assert_eq!(a.send(text("x", "", "t"), now), Err(Refused::Busy));
}

#[test]
fn a_lamp_that_has_not_confirmed_is_also_told_directly() {
    let (mut a, mut b) = (lamp("lamp-a"), lamp("lamp-b"));
    let now = Instant::now();
    b.send(text("1", "", "hi"), now).unwrap();
    run(&mut b, &mut a, now);
    a.send(text("2", "Lamp B", "you there?"), now).unwrap();
    let out = a.tick(now, WALL).0;
    let to: Vec<SocketAddr> = out.iter().map(|d| d.to).collect();
    assert_eq!(to, [all()[0], at(1)]);
}

#[test]
fn two_lamps_find_each_other_and_the_answering_ends() {
    let (mut a, mut b) = (lamp("lamp-a"), lamp("lamp-b"));
    let now = Instant::now();
    let first = a.hello(now);
    assert_eq!(first.len(), 1);
    // Boot and name, and nothing about anybody.
    let said: Value = serde_json::from_slice(&first[0].bytes).unwrap();
    assert_eq!(said, json!({"boot": "boot-lamp-a", "name": "lamp-a"}));
    let (heard, answer) = b.receive(&first[0].bytes, at(1), now, WALL);
    assert!(heard.is_none());
    let (_, again) = a.receive(&answer.unwrap().bytes, at(2), now, WALL);
    let (_, last) = b.receive(&again.unwrap().bytes, at(1), now, WALL);
    assert!(last.is_none(), "it went round again");
    assert_eq!(
        (a.others(), b.others()),
        (vec!["lamp-b".into()], vec!["lamp-a".into()])
    );
}

#[test]
fn a_hello_is_said_every_half_minute_and_a_silent_lamp_is_forgotten() {
    let (mut a, mut b) = (lamp("lamp-a"), lamp("lamp-b"));
    let now = Instant::now();
    let second = Duration::from_secs(1);
    let first = a.hello(now);
    assert!(a.hello(now + HELLO - second).is_empty());
    assert!(!a.hello(now + HELLO).is_empty());
    b.receive(&first[0].bytes, at(1), now, WALL);
    b.forget(now + STAYS - second);
    assert_eq!(b.others(), ["lamp-a"]);
    b.forget(now + STAYS);
    assert!(b.others().is_empty());
}

#[test]
fn a_lamp_that_leaves_or_starts_again_is_seen_to() {
    let (mut a, mut b) = (lamp("lamp-a"), lamp("lamp-b"));
    let now = Instant::now();
    b.receive(&a.hello(now)[0].bytes, at(1), now, WALL);
    // Another start of it at the same address is new, and answered.
    let again = frame(json!({"boot": "boot-2", "name": "lamp-a"}));
    assert!(b.receive(&again, at(1), now, WALL).1.is_some());
    // The goodbye of the start before says nothing about this one.
    b.receive(&a.bye()[0].bytes, at(1), now, WALL);
    assert_eq!(b.others(), ["lamp-a"]);
    let bye = frame(json!({"boot": "boot-2", "name": "lamp-a", "bye": true}));
    b.receive(&bye, at(1), now, WALL);
    assert!(b.others().is_empty());
}

#[test]
fn a_persons_stop_ends_what_is_being_said_to_the_others() {
    let mut a = lamp("lamp-a");
    let now = Instant::now();
    a.send(text("begun", "", "shall we?"), now).unwrap();
    assert!(!a.tick(now, WALL).0.is_empty());
    a.send(text("waiting", "", "well?"), now).unwrap();
    let mut speaking = text("sp", "", "speaking");
    speaking.data = Some(json!({"act": "speaking", "on": false}));
    a.send(speaking, now).unwrap();
    a.cut(now);
    let (out, ended) = a.tick(now + ROUND, WALL);
    let ids: Vec<&str> = ended.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, ["begun", "waiting"]);
    // Only the word that it stopped speaking still goes.
    for datagram in out {
        let said: Value = serde_json::from_slice(&datagram.bytes).unwrap();
        assert_eq!(said["text"], "speaking");
    }
}

#[test]
fn names_of_one_lamp() {
    assert!(same_lamp("lamp-1a2b", "Lamp 1A2B"));
    assert!(same_lamp("1a2b", "lamp-1a2b.local"));
    assert!(!same_lamp("lamp-1a2b", "lamp-1a2c"));
    assert!(!same_lamp("", ""));
}

/// Lite drops a frame with neither a text nor a receipt's word before anything reads it: what is for the lamps' own code goes so.
#[test]
fn a_frame_for_the_lamps_code_goes_without_a_text_and_is_taken() {
    let now = Instant::now();
    let to = "127.0.0.1:2".parse().unwrap();
    let mut a = Link::new("lamp-a", "boot-a", vec![to]);
    let mut b = Link::new("lamp-b", "boot-b", Vec::new());
    a.send(
        Outgoing {
            id: "sp.1".into(),
            to: String::new(),
            text: String::new(),
            data: Some(serde_json::json!({"act": "speaking", "on": true})),
        },
        now,
    )
    .unwrap();
    let sent = a.tick(now, 0.0).0.remove(0).bytes;
    let frame: serde_json::Value = serde_json::from_slice(&sent).unwrap();
    assert!(
        frame.get("text").is_none() && frame.get("got").is_none(),
        "{frame}"
    );
    let (heard, receipt) = b.receive(&sent, "127.0.0.1:1".parse().unwrap(), now, 0.0);
    assert!(heard.unwrap().data.is_some() && receipt.is_some());
}

#[test]
fn a_text_nobody_here_reads_gets_no_receipt_however_often_it_comes() {
    let now = Instant::now();
    let from = "127.0.0.1:1".parse().unwrap();
    let mut a = Link::new("lamp-a", "boot-a", vec!["127.0.0.1:2".parse().unwrap()]);
    let mut b = Link::new("lamp-b", "boot-b", Vec::new());
    a.send(
        Outgoing {
            id: "tell-1".into(),
            to: String::new(),
            text: "lunch is ready".into(),
            data: None,
        },
        now,
    )
    .unwrap();
    let sent = a.tick(now, 0.0).0.remove(0).bytes;
    b.set_read(false);
    for _ in 0..2 {
        assert_eq!(b.receive(&sent, from, now, 0.0), (None, None));
    }
    b.set_read(true);
    let (heard, receipt) = b.receive(&sent, from, now, 0.0);
    assert!(heard.is_some() && receipt.is_some());
}

#[test]
fn a_flood_of_names_neither_forgets_a_neighbour_nor_tells_who_is_here_more_often() {
    let mut b = lamp("lamp-b");
    let start = Instant::now();
    let neighbour = frame(json!({"boot": "n", "name": "lamp-a"}));
    b.receive(&neighbour, at(2), start, WALL);
    let (mut there, mut told) = (b.others(), 0);
    // Four minutes of the test's clock, a new name every 100 ms from many addresses.
    for i in 0..2400u32 {
        let now = start + Duration::from_millis(100) * i;
        let from = SocketAddr::from(([10, 1, (i / 200) as u8, (i % 200) as u8], PORT));
        let stranger = frame(json!({"boot": i.to_string(), "name": format!("x{i}")}));
        b.receive(&stranger, from, now, WALL);
        if i % 300 == 299 {
            b.receive(&neighbour, at(2), now, WALL);
        }
        b.forget(now);
        if b.others() != there {
            there = b.others();
            told += 1;
        }
        assert!(
            there.contains(&"lamp-a".to_owned()),
            "forgotten at frame {i}"
        );
    }
    // Each name taken is one change and its forgetting one more.
    assert!(told <= 2 * 4 * MOST_FROM_ALL, "{told}");
    assert!(b.named.len() <= MOST_FROM_ALL);
}

#[test]
fn a_known_lamps_new_name_waits_at_the_ceiling() {
    let mut b = lamp("lamp-b");
    let now = Instant::now();
    let named = |name: &str| frame(json!({"boot": "n", "name": name}));
    b.receive(&named("one"), at(2), now, WALL);
    for i in 0..200 {
        b.receive(&named(&format!("n{i}")), at(2), now, WALL);
    }
    assert_eq!(b.others(), [format!("n{}", MOST_FROM_ONE - 2)]);
    b.receive(&named("two"), at(2), now + WINDOW, WALL);
    assert_eq!(b.others(), ["two"]);
}

/// Every update of a neighbour does this: it says goodbye and comes back as a new start.
#[test]
fn a_neighbour_that_restarts_under_one_addresss_flood_is_found_again_at_once() {
    let mut b = lamp("lamp-b");
    let start = Instant::now();
    b.receive(
        &frame(json!({"boot": "n", "name": "lamp-a"})),
        at(2),
        start,
        WALL,
    );
    for i in 0..600u32 {
        let now = start + Duration::from_millis(100) * i;
        let from = SocketAddr::from(([192, 168, 1, 9], 1000 + i as u16));
        let stranger = frame(json!({"boot": i.to_string(), "name": format!("x{i}")}));
        b.receive(&stranger, from, now, WALL);
    }
    // One computer has one place, whatever its ports.
    assert_eq!(b.others().len(), 2);
    let now = start + Duration::from_secs(59);
    b.receive(
        &frame(json!({"boot": "n", "name": "lamp-a", "bye": true})),
        at(2),
        now,
        WALL,
    );
    assert!(!b.others().contains(&"lamp-a".to_owned()));
    b.receive(
        &frame(json!({"boot": "m", "name": "lamp-a"})),
        at(2),
        now,
        WALL,
    );
    assert!(b.others().contains(&"lamp-a".to_owned()));
}

/// The tests' lamps share the loopback address and are told apart by port.
#[test]
fn on_loopback_each_port_is_a_lamp_of_its_own() {
    let mut b = lamp("lamp-b");
    let now = Instant::now();
    for (port, name) in [(1000, "lamp-a"), (1001, "lamp-c")] {
        let from = SocketAddr::from(([127, 0, 0, 1], port));
        b.receive(&frame(json!({"boot": name, "name": name})), from, now, WALL);
    }
    assert_eq!(b.others(), ["lamp-a", "lamp-c"]);
}
