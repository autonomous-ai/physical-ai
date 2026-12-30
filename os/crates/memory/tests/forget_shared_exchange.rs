//! #3113 (the third reviewer's probe on #3127): with forget-all's
//! sources, a kept thing remembered in a conversation carries that
//! conversation's exchanges, and an observation the tidy pass took from the
//! same exchange cites it as evidence. Forgetting one of them takes the
//! shared exchange, never the other, in either direction; what is named and
//! what follows from it are all gone, and "forget everything" still leaves
//! nothing of the person's.
use pai_memory::{
    Options, Person,
    days::Days,
    tidy::{Category, Output, Proposal},
};
use std::{
    fs::{self, DirBuilder},
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
};

const NOW: u64 = 1_791_892_800_000;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("lamp-forget-shared-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        DirBuilder::new().mode(0o700).create(&root).unwrap();
        Self(root)
    }

    fn open(&self) -> Days {
        Days::open(
            Options {
                dir: self.0.clone(),
                keep_days: 30,
                local: pai_memory::store::LocalTime::Offset(0),
            },
            NOW,
        )
        .unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Twelve's conversation: the colour said, the wedding remembered with the
/// conversation's exchange as `remember_from` gives it under
/// forget-all, then the colour noticed from that exchange.
/// The ids of the exchange, the wedding and the colour.
fn conversation(store: &mut Days, mai: &Person) -> (u64, u64, u64) {
    let said = store
        .append(
            mai,
            NOW,
            "My favourite colour is violet, and my sister's wedding is on Saturday",
            "Lovely",
            &[],
        )
        .unwrap();
    let wedding = store
        .remember_from(mai, NOW + 1, "Sister's wedding is on Saturday.", &[said])
        .unwrap();
    let job = store.conversation_end(mai, "c", &[said]).unwrap();
    let colour = store
        .tidy_apply(
            mai,
            &job.job,
            &Output {
                observations: vec![Proposal {
                    text: "Favourite colour is violet.".into(),
                    category: Category::Preference,
                    source_ids: vec![said],
                    supersedes: None,
                    replaces: None,
                    on: None,
                }],
            },
        )
        .unwrap()[0];
    assert_eq!(
        store.record(mai, wedding).unwrap().unwrap().source_ids,
        [said]
    );
    assert_eq!(
        store.record(mai, colour).unwrap().unwrap().source_ids,
        [said]
    );
    (said, wedding, colour)
}

fn kept_texts(store: &Days, mai: &Person) -> Vec<String> {
    store
        .kept_with(mai, 16_384, true)
        .unwrap()
        .into_iter()
        .map(|kept| kept.text)
        .collect()
}

#[test]
fn forgetting_a_noticed_thing_leaves_a_kept_thing_from_the_same_exchange() {
    let scratch = Scratch::new("colour");
    let mut store = scratch.open();
    let mai = Person::new("p-0123456789abcdef").unwrap();
    let (said, wedding, colour) = conversation(&mut store, &mai);
    // A later exchange that used the colour: it follows from it.
    let echo = store
        .append(&mai, NOW + 2, "What's my colour?", "Violet", &[colour])
        .unwrap();
    assert_eq!(
        kept_texts(&store, &mai),
        [
            "Sister's wedding is on Saturday.",
            "Favourite colour is violet."
        ]
    );
    assert_eq!(store.forget(&mai, colour).unwrap(), 3);
    for id in [colour, said, echo] {
        assert!(store.record(&mai, id).unwrap().is_none(), "{id} is gone");
    }
    let kept = store
        .record(&mai, wedding)
        .unwrap()
        .expect("the wedding stays");
    assert!(kept.source_ids.is_empty(), "{:?}", kept.source_ids);
    assert_eq!(
        kept_texts(&store, &mai),
        ["Sister's wedding is on Saturday."]
    );
    // Reopened, the same.
    drop(store);
    let store = scratch.open();
    assert_eq!(
        kept_texts(&store, &mai),
        ["Sister's wedding is on Saturday."]
    );
}

#[test]
fn forgetting_a_kept_thing_leaves_a_noticed_thing_from_the_same_exchange() {
    let scratch = Scratch::new("wedding");
    let mut store = scratch.open();
    let mai = Person::new("p-0123456789abcdef").unwrap();
    let (said, wedding, colour) = conversation(&mut store, &mai);
    assert_eq!(store.forget(&mai, wedding).unwrap(), 2);
    for id in [wedding, said] {
        assert!(store.record(&mai, id).unwrap().is_none(), "{id} is gone");
    }
    assert_eq!(kept_texts(&store, &mai), ["Favourite colour is violet."]);
    assert!(store.record(&mai, colour).unwrap().is_some());
}

#[test]
fn forgetting_everything_still_leaves_nothing_of_the_persons() {
    let scratch = Scratch::new("everything");
    let mut store = scratch.open();
    let mai = Person::new("p-0123456789abcdef").unwrap();
    let an = Person::new("p-fedcba9876543210").unwrap();
    let (said, wedding, colour) = conversation(&mut store, &mai);
    let theirs = store.remember(&an, NOW, "Tea, no sugar.").unwrap();
    assert_eq!(store.forget_all(Some(&mai)).unwrap(), 3);
    for id in [said, wedding, colour] {
        assert!(store.record(&mai, id).unwrap().is_none(), "{id} is gone");
    }
    assert!(kept_texts(&store, &mai).is_empty());
    assert!(store.record(&an, theirs).unwrap().is_some());
}

/// #13092 finding 3: a forget that starts from the exchange itself (by its
/// id, as `forget_last` with `kind: exchange` sends it) takes the
/// observation noticed from it and the kept thing remembered only from it:
/// nothing made of it is left, reopened too. (Eighth's P3 on #3127 kept the
/// kept thing; the MEMORY row's bar is that nothing of it is left.)
#[test]
fn forgetting_an_exchange_takes_the_kept_thing_made_only_from_it() {
    let scratch = Scratch::new("exchange");
    let mut store = scratch.open();
    let mai = Person::new("p-0123456789abcdef").unwrap();
    let (said, wedding, colour) = conversation(&mut store, &mai);
    assert_eq!(store.forget(&mai, said).unwrap(), 3);
    for id in [said, colour, wedding] {
        assert!(store.record(&mai, id).unwrap().is_none(), "{id} is gone");
    }
    assert!(kept_texts(&store, &mai).is_empty());
    drop(store);
    let store = scratch.open();
    assert!(kept_texts(&store, &mai).is_empty());
    assert!(store.record(&mai, wedding).unwrap().is_none());
}

/// #13092 finding 3, by words in the person's own scope
/// (`exchanges_forget`, the voice's forget about a thing): the matching
/// exchange goes, and so does the kept thing made only from it.
#[test]
fn forgetting_exchanges_by_words_takes_the_kept_thing_made_only_from_them() {
    let scratch = Scratch::new("words");
    let mut store = scratch.open();
    let mai = Person::new("p-0123456789abcdef").unwrap();
    let (said, wedding, colour) = conversation(&mut store, &mai);
    let other = store
        .append(&mai, NOW + 2, "The bike is the blue one", "Noted", &[])
        .unwrap();
    assert_eq!(
        store
            .exchanges_forget(&mai, &[vec!["wedding".to_owned()]])
            .unwrap(),
        (1, 0, Vec::new())
    );
    for id in [said, colour, wedding] {
        assert!(store.record(&mai, id).unwrap().is_none(), "{id} is gone");
    }
    assert!(store.record(&mai, other).unwrap().is_some());
    assert!(kept_texts(&store, &mai).is_empty());
    drop(store);
    let store = scratch.open();
    assert!(kept_texts(&store, &mai).is_empty());
}

/// #3113's intent, kept under #13092: a kept thing with another live source
/// (here its own request line, which is not forgotten) stays, by id and by
/// words, with only the forgotten link gone.
#[test]
fn a_kept_thing_with_another_live_source_stays() {
    let scratch = Scratch::new("second-source");
    let mut store = scratch.open();
    let mai = Person::new("p-0123456789abcdef").unwrap();
    let chat = store
        .append(
            &mai,
            NOW,
            "My sister's wedding is on Saturday, I love violet",
            "Lovely",
            &[],
        )
        .unwrap();
    let asked = store
        .append(
            &mai,
            NOW + 1,
            "Please remember the wedding is on Saturday",
            "I will",
            &[],
        )
        .unwrap();
    let wedding = store
        .remember_from(
            &mai,
            NOW + 2,
            "Sister's wedding is on Saturday.",
            &[chat, asked],
        )
        .unwrap();
    assert_eq!(store.forget(&mai, chat).unwrap(), 1);
    let kept = store
        .record(&mai, wedding)
        .unwrap()
        .expect("the wedding stays");
    assert_eq!(kept.source_ids, [asked]);
    // By words too: an exchange about violet only, the wedding linked to it
    // and to its own request line.
    let violet = store
        .append(&mai, NOW + 3, "Violet is my favourite", "Noted", &[])
        .unwrap();
    let scarf = store
        .remember_from(
            &mai,
            NOW + 4,
            "A violet scarf for the wedding.",
            &[violet, asked],
        )
        .unwrap();
    assert_eq!(
        store
            .exchanges_forget(&mai, &[vec!["favourite".to_owned()]])
            .unwrap(),
        (1, 0, Vec::new())
    );
    assert!(store.record(&mai, violet).unwrap().is_none());
    assert_eq!(
        store.record(&mai, scarf).unwrap().unwrap().source_ids,
        [asked]
    );
    drop(store);
    let store = scratch.open();
    assert_eq!(
        kept_texts(&store, &mai),
        [
            "Sister's wedding is on Saturday.",
            "A violet scarf for the wedding."
        ]
    );
}
