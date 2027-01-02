use super::*;
use pai_bus::Subscriber;
use serde_json::json;

use std::os::unix::fs::PermissionsExt;

/// A directory of this test's own, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("lmp-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        Self(dir)
    }

    fn pages(&self) -> Pages {
        // Seven hours east of UTC, as the main test lamp stands.
        Pages::open(&self.0, LocalTime::Offset(7 * 60), 30).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 2026-12-22 09:05 at UTC+7.
const MORNING: u64 = 1_797_905_100_000;
const DAY_MS: u64 = 86_400_000;

#[test]
fn the_pages_directory_is_never_a_person() {
    assert!(crate::Person::new(DIR).is_none());
}

#[test]
fn a_note_lands_on_todays_page_as_a_timed_line_under_its_day() {
    let scratch = Scratch::new("note");
    let pages = scratch.pages();
    assert!(
        pages
            .note(MORNING, "Mai said the interview is on Friday")
            .unwrap()
    );
    assert!(
        pages
            .note(MORNING + 60_000, "  she\nlooked tired  ")
            .unwrap()
    );
    assert!(!pages.note(MORNING, " \n\t").unwrap());
    let file = scratch.0.join("Pages/days/2026-12-22.md");
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "# 2026-12-22\n\n- 09:05 Mai said the interview is on Friday\n- 09:06 she looked tired\n"
    );
    for (path, mode) in [
        (scratch.0.join("Pages"), 0o700),
        (scratch.0.join("Pages/days"), 0o700),
        (scratch.0.join("Pages/people"), 0o700),
        (file, 0o600),
    ] {
        let found = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(found, mode, "{}", path.display());
    }
}

#[test]
fn the_opening_reads_yesterdays_page_and_today_is_kept_apart() {
    let scratch = Scratch::new("yesterday");
    let pages = scratch.pages();
    // Nothing yet: an empty answer, not an error.
    let none = pages.answer(&Page::Yesterday, MORNING).unwrap();
    assert_eq!((none.day, none.text.as_str()), (None, ""));
    pages
        .note(MORNING - DAY_MS, "the window was open all afternoon")
        .unwrap();
    pages.note(MORNING, "a note of today").unwrap();
    let yesterday = pages.answer(&Page::Yesterday, MORNING).unwrap();
    assert_eq!(yesterday.page, "yesterday");
    assert_eq!(yesterday.day.as_deref(), Some("2026-12-21"));
    assert_eq!(
        yesterday.text,
        "# 2026-12-21\n\n- 09:05 the window was open all afternoon\n"
    );
    let today = pages.answer(&Page::Today, MORNING).unwrap();
    assert_eq!(today.day.as_deref(), Some("2026-12-22"));
    assert!(today.text.ends_with("- 09:05 a note of today\n"));
    // After a day with no page, "yesterday" is the newest earlier day.
    let later = pages
        .answer(&Page::Yesterday, MORNING + 3 * DAY_MS)
        .unwrap();
    assert_eq!(later.day.as_deref(), Some("2026-12-22"));
}

#[test]
fn the_day_turns_at_local_midnight() {
    let scratch = Scratch::new("midnight");
    let pages = scratch.pages();
    // 2026-12-22 23:59 and 2026-12-23 00:01 at UTC+7.
    let before = MORNING + (14 * 60 + 54) * 60_000;
    pages.note(before, "late").unwrap();
    pages.note(before + 2 * 60_000, "early").unwrap();
    let days = scratch.0.join("Pages/days");
    assert!(
        fs::read_to_string(days.join("2026-12-22.md"))
            .unwrap()
            .ends_with("- 23:59 late\n")
    );
    assert!(
        fs::read_to_string(days.join("2026-12-23.md"))
            .unwrap()
            .ends_with("- 00:01 early\n")
    );
}

#[test]
fn the_place_self_and_person_pages_are_read_as_written_and_a_bad_name_is_refused() {
    let scratch = Scratch::new("others");
    let pages = scratch.pages();
    for page in [Page::Place, Page::Myself, Page::Person("owner".into())] {
        let answer = pages.answer(&page, MORNING).unwrap();
        assert_eq!((answer.day, answer.text.as_str()), (None, ""));
    }
    fs::write(scratch.0.join("Pages/place.md"), "A desk by the window.\n").unwrap();
    fs::write(
        scratch.0.join("Pages/people/owner.md"),
        "Mai. Tea, not coffee.\n",
    )
    .unwrap();
    assert_eq!(
        pages.answer(&Page::Place, MORNING).unwrap().text,
        "A desk by the window.\n"
    );
    let owner = pages
        .answer(&Page::Person("owner".into()), MORNING)
        .unwrap();
    assert_eq!(
        (owner.page.as_str(), owner.text.as_str()),
        ("person", "Mai. Tea, not coffee.\n")
    );
    assert!(
        pages
            .answer(&Page::Person("../place".into()), MORNING)
            .is_err()
    );
}

#[test]
fn a_page_is_never_read_or_written_through_a_link() {
    let scratch = Scratch::new("links");
    let pages = scratch.pages();
    let elsewhere = scratch.0.join("elsewhere.md");
    fs::write(&elsewhere, "not a page\n").unwrap();
    std::os::unix::fs::symlink(&elsewhere, scratch.0.join("Pages/days/2026-12-22.md")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, scratch.0.join("Pages/self.md")).unwrap();
    assert!(pages.note(MORNING, "through a link").is_err());
    assert!(pages.answer(&Page::Today, MORNING).is_err());
    assert!(pages.answer(&Page::Myself, MORNING).is_err());
    assert_eq!(fs::read_to_string(&elsewhere).unwrap(), "not a page\n");
}

/// In an empty room the same was noted up to twelve times a minute, and the morning was gone from what the talk is told (#13038).
#[test]
fn the_same_again_stays_one_line_that_says_from_when_to_when_and_how_often() {
    let scratch = Scratch::new("again");
    let pages = scratch.pages();
    let file = scratch.0.join("Pages/days/2026-12-22.md");
    let page = || fs::read_to_string(&file).unwrap();
    let head = "# 2026-12-22\n\n- 09:05 The first coffee\n";
    assert!(pages.note(MORNING, "The first coffee").unwrap());
    // Six hours of it, begun anew in between, and the morning is still told.
    for second in (2..6 * 3600).step_by(200) {
        let at = MORNING + 1000 * second;
        if second == 3602 {
            assert!(scratch.pages().note(at, "Nobody is  here").unwrap());
        } else {
            assert!(pages.note(at, "Nobody is here").unwrap());
        }
    }
    let quiet = "- 09:05 to 15:01, 108 times: Nobody is here\n";
    assert_eq!(page(), format!("{head}{quiet}"));
    assert_eq!(pages.answer(&Page::Today, MORNING).unwrap().text, page());
    // Something else between them: that is another time. Twice in one minute is twice.
    let later = MORNING + 6 * 3_600_000;
    for what in [
        "An egg hatched",
        "An egg hatched",
        "Nobody is here",
        "An egg hatched",
    ] {
        assert!(pages.note(later, what).unwrap());
    }
    let since =
        "- 15:05, 2 times: An egg hatched\n- 15:05 Nobody is here\n- 15:05 An egg hatched\n";
    assert_eq!(page(), format!("{head}{quiet}{since}"));
    // The next day begins its own page.
    assert!(pages.note(MORNING + DAY_MS, "An egg hatched").unwrap());
    let next = fs::read_to_string(scratch.0.join("Pages/days/2026-12-23.md")).unwrap();
    assert_eq!(next, "# 2026-12-23\n\n- 09:05 An egg hatched\n");
}

/// Words that look like what the page itself writes are only words, and a line that isn't whole is added to.
#[test]
fn only_a_line_that_says_just_that_is_counted_on() {
    let last = |page: &str, text: &str| {
        last_says(page, text).map(|(_, since, times)| (since.to_owned(), times))
    };
    let once = |times| Some(("09:05".to_owned(), times));
    assert_eq!(last("- 09:05 tea\n", "tea"), once(1));
    assert_eq!(last("- 09:05, 3 times: tea\n", "tea"), once(3));
    assert_eq!(last("- 09:05 to 09:06, 3 times: tea\n", "tea"), once(3));
    for (page, text) in [
        ("", "tea"),
        ("tea\n", "tea"),
        ("- 09:05 tea", "tea"),
        ("- 09:05 green tea\n", "tea"),
        ("- 09:05 tea\n- 09:06 milk\n", "tea"),
        ("- 09:05 it rang 3 times: tea\n", "tea"),
        ("- 09:05 to him, 3 times: tea\n", "tea"),
        ("- é9:05 tea\n", "tea"),
    ] {
        assert_eq!(last(page, text), None, "{page:?}");
    }
    let itself = "09:06, 3 times: tea";
    assert_eq!(last(&format!("- 09:05 {itself}\n"), itself), once(1));
}

/// What was forgotten isn't counted on, and nothing of it is written back.
#[test]
fn a_note_beside_a_forget_never_brings_it_back() {
    let scratch = Scratch::new("again-forget");
    let pages = scratch.pages();
    let subject = [vec!["interview".to_owned()]];
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for second in 0..300 {
                pages
                    .note(MORNING + 1000 * second, "Nobody is here")
                    .unwrap();
            }
        });
        for _ in 0..60 {
            pages.note(MORNING, "The interview is on Friday").unwrap();
            pages.forget_about(&subject).unwrap();
            let today = pages.answer(&Page::Today, MORNING).unwrap().text;
            assert!(!today.contains("interview"), "{today}");
        }
    });
}

#[test]
fn a_full_day_takes_no_more_notes() {
    let scratch = Scratch::new("full");
    let pages = scratch.pages();
    let file = scratch.0.join("Pages/days/2026-12-22.md");
    fs::write(&file, "x".repeat(MOST_DAY_BYTES as usize)).unwrap();
    assert!(!pages.note(MORNING, "one more").unwrap());
    assert_eq!(fs::metadata(&file).unwrap().len(), MOST_DAY_BYTES);
}

#[test]
fn a_forget_of_one_person_takes_their_page_and_every_days_page() {
    let scratch = Scratch::new("forget-one");
    let pages = scratch.pages();
    pages
        .note(MORNING - DAY_MS, "Lan called about the trip")
        .unwrap();
    pages.note(MORNING, "Lan will come on Friday").unwrap();
    fs::write(
        scratch.0.join("Pages/people/p-0123456789abcdef.md"),
        "Lan.\n",
    )
    .unwrap();
    fs::write(scratch.0.join("Pages/people/owner.md"), "Mai.\n").unwrap();
    fs::write(scratch.0.join("Pages/place.md"), "A desk.\n").unwrap();
    pages.forget_person("p-0123456789abcdef").unwrap();
    for page in [
        Page::Today,
        Page::Yesterday,
        Page::Person("p-0123456789abcdef".into()),
    ] {
        assert_eq!(pages.answer(&page, MORNING).unwrap().text, "", "{page:?}");
    }
    // Another person's page and the place's stay.
    assert_eq!(
        pages
            .answer(&Page::Person("owner".into()), MORNING)
            .unwrap()
            .text,
        "Mai.\n"
    );
    assert_eq!(
        pages.answer(&Page::Place, MORNING).unwrap().text,
        "A desk.\n"
    );
}

#[test]
fn a_forget_of_everything_takes_every_page() {
    let scratch = Scratch::new("forget");
    let pages = scratch.pages();
    pages.note(MORNING, "a note").unwrap();
    fs::write(scratch.0.join("Pages/place.md"), "x\n").unwrap();
    fs::write(scratch.0.join("Pages/people/owner.md"), "x\n").unwrap();
    pages.forget_all().unwrap();
    for page in [Page::Today, Page::Place, Page::Person("owner".into())] {
        assert_eq!(pages.answer(&page, MORNING).unwrap().text, "");
    }
}

#[test]
fn the_owners_name_is_never_written_on_a_page() {
    assert_eq!(
        without("Mai likes tea; Mai's mug is blue", "Mai"),
        "the person likes tea; the person's mug is blue"
    );
    // Only as a whole word, as typed or with a capital first letter, and in
    // capitals only past two letters: "AN" may be the article.
    assert_eq!(
        without("an apple, An said, Anna came, AN", "An"),
        "an apple, the person said, Anna came, AN"
    );
    assert_eq!(
        without("MAI waved at Mai", "Mai"),
        "the person waved at the person"
    );
    // A name's parts too, of two letters or more; the whole name is one.
    assert_eq!(
        without("Thảo Nguyen called", "Thảo Nguyen"),
        "the person called"
    );
    assert_eq!(
        without(
            "Thảo likes tea; NGUYEN on the door; Le came",
            "Thảo Nguyen Le"
        ),
        "the person likes tea; the person on the door; the person came"
    );
    assert_eq!(without("a cat", "Thảo A"), "a cat");
    let scratch = Scratch::new("name");
    let file = scratch.0.join("owner");
    fs::write(&file, "Mai\n").unwrap();
    let pages = scratch.pages().owner_file(Some(file.clone()));
    pages
        .note(MORNING, "Mai said the interview is Friday")
        .unwrap();
    pages
        .note_about("owner", MORNING, "Mai drinks tea")
        .unwrap();
    let day = pages.answer(&Page::Today, MORNING).unwrap().text;
    let owner = pages
        .answer(&Page::Person("owner".into()), MORNING)
        .unwrap()
        .text;
    assert!(
        day.ends_with("- 09:05 the person said the interview is Friday\n"),
        "{day}"
    );
    assert!(
        owner.ends_with("- 2026-12-22 the person drinks tea\n"),
        "{owner}"
    );
    assert!(!day.contains("Mai") && !owner.contains("Mai"));
    // The name is read at each note: a name set later is kept off too, and none takes nothing out.
    fs::write(&file, "Lan").unwrap();
    pages.note(MORNING, "Lan and Mai met").unwrap();
    assert!(
        pages
            .answer(&Page::Today, MORNING)
            .unwrap()
            .text
            .ends_with("- 09:05 the person and Mai met\n")
    );
    fs::remove_file(&file).unwrap();
    pages.note(MORNING, "Lan left").unwrap();
    assert!(
        pages
            .answer(&Page::Today, MORNING)
            .unwrap()
            .text
            .ends_with("- 09:05 Lan left\n")
    );
}

#[test]
fn a_line_loses_its_breaks_controls_and_direction_marks() {
    assert_eq!(
        one_line("a\u{202e}b\r\nc\u{7}d\u{2028}e").as_deref(),
        Some("ab c d e")
    );
    assert_eq!(one_line("\u{200f}\n"), None);
}

#[test]
fn a_days_page_is_kept_as_long_as_memorys_days_and_no_longer() {
    let scratch = Scratch::new("keep");
    let pages = scratch.pages();
    let days = scratch.0.join("Pages/days");
    pages.note(MORNING - 40 * DAY_MS, "long ago").unwrap();
    pages
        .note(MORNING - 29 * DAY_MS, "within the month")
        .unwrap();
    // The first note of a later day prunes once: keep 30 days, today among them.
    let fresh = Pages::open(&scratch.0, LocalTime::Offset(7 * 60), 30).unwrap();
    fresh.note(MORNING, "today").unwrap();
    let mut names: Vec<String> = fs::read_dir(&days)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["2026-11-23.md", "2026-12-22.md"]);
    // A page put back the same day stays until the next day's prune.
    fs::write(days.join("2026-11-01.md"), "x\n").unwrap();
    assert!(!fresh.prune(MORNING).unwrap());
    assert!(days.join("2026-11-01.md").exists());
    assert!(fresh.prune(MORNING + DAY_MS).unwrap());
    assert!(!days.join("2026-11-01.md").exists());
}

#[test]
fn no_note_is_written_before_the_clock_is_set() {
    let scratch = Scratch::new("clock");
    let pages = scratch.pages();
    assert!(!pages.note(5_000, "a note at boot").unwrap());
    assert_eq!(
        fs::read_dir(scratch.0.join("Pages/days")).unwrap().count(),
        0
    );
}

#[test]
fn learned_progress_and_words_share_the_same_replacement_and_forget() {
    let scratch = Scratch::new("learned-progress");
    let id = "p-0123456789abcdef";
    let pages = scratch.pages();
    let who = Some(id);
    pages.learned(who, &["Before upgrade".into()]).unwrap();
    assert_eq!(pages.learned_page(id).unwrap().1, None);
    pages
        .learned_through(who, &["First".into()], Some(5))
        .unwrap();
    // Failure before the rename must leave the old pair intact.
    let file = pages.learned_file(who).unwrap();
    let blocked = file.with_file_name(format!(".{id}.md.new"));
    fs::create_dir(&blocked).unwrap();
    assert!(
        pages
            .learned_through(who, &["Second".into()], Some(17))
            .is_err()
    );
    fs::remove_dir(&blocked).unwrap();
    let pages = scratch.pages();
    let (answer, through) = pages.learned_page(id).unwrap();
    assert_eq!(through, Some(5));
    assert_eq!(answer.text, "# What the lamp has learned\n\n- First\n");
    let visible = pages.answer(&Page::LearnedOf(id.into()), MORNING).unwrap();
    assert_eq!(visible.text, answer.text);
    pages.forget_person(id).unwrap();
    assert_eq!(pages.learned_page(id).unwrap().1, None);
    pages.learned_through(who, &[], Some(21)).unwrap();
    let (answer, through) = scratch.pages().learned_page(id).unwrap();
    assert_eq!(through, Some(21));
    assert!(answer.text.is_empty());
    pages.forget_list(None).unwrap();
    assert_eq!(pages.learned_page(id).unwrap().1, None);
}

/// "Forget what I said about the interview": what was learned before that was said stays, and the talk is read again from
/// its beginning. An entry has the number of the newest line it can have anything of: one melted out of two, or changed
/// while the talk is read again, never a lower one than either had.
#[test]
fn a_forget_leaves_what_was_learned_before_the_forgotten_line() {
    const SAM: &str = "p-0123456789abcdef";
    const ANA: &str = "p-fedcba9876543210";
    let scratch = Scratch::new("learned-numbers");
    let pages = scratch.pages();
    let learn = |who: &str, list: &[&str], through: u64| {
        let list: Vec<String> = list.iter().map(|entry| (*entry).to_owned()).collect();
        pages
            .learned_through(Some(who), &list, Some(through))
            .unwrap();
    };
    let has = |who: &str| {
        let (answer, through) = scratch.pages().learned_page(who).unwrap();
        let entries = answer.text.lines().skip(2).map(|line| line[2..].to_owned());
        (entries.collect::<Vec<_>>(), through)
    };
    let mark = pages.list_mark();
    learn(SAM, &["Eats no meat.", "Lives in Hue."], 5);
    learn(
        SAM,
        &["Eats no meat.", "Lives in Hue.", "Has an interview."],
        12,
    );
    learn(ANA, &["Plays chess."], 9);
    assert_eq!(pages.list_mark(), mark, "writing moves nothing");
    pages.forget_list(Some(12)).unwrap();
    assert_ne!(pages.list_mark(), mark, "a list on its way is refused");
    assert_eq!(
        has(SAM),
        (vec!["Eats no meat.".into(), "Lives in Hue.".into()], None)
    );
    assert_eq!(
        has(ANA),
        (vec!["Plays chess.".into()], Some(9)),
        "read less far"
    );
    // Read again from its beginning: two that stayed are melted into one, and it is of both.
    learn(SAM, &["Eats no meat.", "Lives in Hue."], 3);
    learn(SAM, &["Eats no meat and lives in Hue."], 4);
    pages.forget_list(Some(5)).unwrap();
    assert_eq!(has(SAM), (vec![], None));
    // A second forget in the middle of that reaches what stayed at the first.
    learn(SAM, &["Eats no meat."], 5);
    learn(SAM, &["Eats no meat.", "Has a dog."], 20);
    pages.forget_list(Some(20)).unwrap();
    learn(SAM, &["Eats no meat.", "Has a cat."], 2);
    pages.forget_list(Some(5)).unwrap();
    assert_eq!(has(SAM), (vec![], None));
    // An older line that changed nothing one can see may have taken an entry's place: the talk is read again for it.
    learn(SAM, &["Eats no meat."], 5);
    learn(SAM, &["Eats no meat."], 20);
    pages.forget_list(Some(8)).unwrap();
    assert_eq!(has(SAM), (vec!["Eats no meat.".into()], None));
    // By its words an entry goes whatever its number is, and only that one.
    learn(ANA, &["Plays chess."], 9);
    learn(SAM, &["Eats no meat.", "Has an interview."], 20);
    let interview = [vec!["interview".to_owned()]];
    assert_eq!(pages.forget_about(&interview).unwrap(), 1);
    assert_eq!(has(SAM), (vec!["Eats no meat.".into()], None));
    assert_eq!(has(ANA).1, Some(9));
}

/// A list from before its entries had numbers goes whole, also once it was written anew over what it had.
#[test]
fn a_list_without_numbers_goes_whole() {
    let scratch = Scratch::new("learned-no-numbers");
    let id = "p-0123456789abcdef";
    let pages = scratch.pages();
    let file = pages.learned_file(Some(id)).unwrap();
    let old = "<!-- learned-through: 5 -->\n# What the lamp has learned\n\n- Eats no meat.\n";
    fs::write(&file, old).unwrap();
    assert_eq!(pages.learned_page(id).unwrap().1, Some(5));
    let list = ["Eats no meat.".to_owned(), "Has a dog.".to_owned()];
    pages.learned_through(Some(id), &list, Some(9)).unwrap();
    pages.forget_list(Some(9)).unwrap();
    assert!(pages.learned_page(id).unwrap().0.text.is_empty());
}

/// Each known person's list is a page of its own. A forget of one person takes theirs and the
/// room's, which may tell of them, and leaves another's; one of a thing takes the entries about it.
#[test]
fn each_persons_list_is_their_own_and_goes_with_them() {
    const SAM: &str = "p-0123456789abcdef";
    const ANA: &str = "p-fedcba9876543210";
    let scratch = Scratch::new("learned-each");
    let pages = scratch.pages();
    let write = || {
        for (who, entry) in [
            (None, "Has a cat."),
            (Some(SAM), "Has a dog."),
            (Some(ANA), "Plays chess."),
        ] {
            assert_eq!(pages.learned(who, &[entry.to_owned()]).unwrap(), 1);
        }
    };
    let has = || {
        [
            Page::Learned,
            Page::LearnedOf(SAM.to_owned()),
            Page::LearnedOf(ANA.to_owned()),
        ]
        .map(|page| {
            let answer = pages.answer(&page, MORNING).unwrap();
            assert_eq!(answer.page, "learned");
            answer.text.lines().skip(2).collect::<String>()
        })
    };
    write();
    assert_eq!(has(), ["- Has a cat.", "- Has a dog.", "- Plays chess."]);
    let mark = pages.list_mark();
    pages.forget_person(SAM).unwrap();
    assert_eq!(has(), ["", "", "- Plays chess."]);
    assert_ne!(pages.list_mark(), mark);
    write();
    let chess = [vec!["chess".to_owned()]];
    assert_eq!(pages.forget_about(&chess).unwrap(), 1);
    assert_eq!(has(), ["", "- Has a dog.", ""]);
    write();
    pages.forget_list(None).unwrap();
    assert_eq!(has(), ["", "", ""]);
    write();
    pages.forget_all().unwrap();
    assert_eq!(has(), ["", "", ""]);
    assert!(pages.learned(Some("../a"), &[]).is_err());
}

/// `pai-learn`'s list (contract 0.100) is the whole `learned` page, replaced each time, read
/// back as written, and gone with a forget of everything or of one person.
#[test]
fn the_learned_list_replaces_its_page_and_goes_with_a_forget() {
    let scratch = Scratch::new("learned");
    let pages = scratch.pages();
    assert_eq!(pages.answer(&Page::Learned, MORNING).unwrap().text, "");
    let list = vec![
        "The person is called Sam.".to_owned(),
        "  ".to_owned(),
        "Has a dog called\nBiscuit.".to_owned(),
    ];
    assert_eq!(pages.learned(None, &list).unwrap(), 2);
    let file = scratch.0.join(DIR).join(LEARNED_FILE);
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let answer = pages.answer(&Page::Learned, MORNING).unwrap();
    assert_eq!(answer.page, "learned");
    assert_eq!(answer.day, None);
    assert_eq!(
        answer.text,
        "# What the lamp has learned\n\n- The person is called Sam.\n- Has a dog called Biscuit.\n"
    );
    // A new list replaces the old one whole, at most its bounds.
    let long: Vec<String> = (0..MOST_LEARNED_ENTRIES + 2)
        .map(|n| format!("{n} {}", "z".repeat(300)))
        .collect();
    assert_eq!(pages.learned(None, &long).unwrap(), MOST_LEARNED_ENTRIES);
    let text = pages.answer(&Page::Learned, MORNING).unwrap().text;
    assert!(!text.contains("Sam"));
    assert!(
        text.lines()
            .skip(2)
            .all(|line| line.chars().count() == 2 + MOST_LEARNED_ENTRY_CHARS)
    );
    // An empty list removes the page; so does either forget.
    assert_eq!(pages.learned(None, &[]).unwrap(), 0);
    assert!(!file.exists());
    pages.learned(None, &list).unwrap();
    pages.forget_person("p-0123456789abcdef").unwrap();
    assert!(!file.exists());
    pages.learned(None, &list).unwrap();
    pages.forget_all().unwrap();
    assert!(!file.exists());
}

fn moment(at_unix_ms: u64, text: &str) -> Moment {
    serde_json::from_value(
        json!({"op": "moment", "at_unix_ms": at_unix_ms, "feeling": "happy",
        "text": text}),
    )
    .unwrap()
}

/// A moment is kept with its picture past the days' expiry, told as one line, and goes with a
/// forget about it, of a person, or of everything (contract 0.103).
#[test]
fn a_moment_is_kept_for_good_until_it_is_forgotten() {
    const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];
    let scratch = Scratch::new("moments");
    let pages = scratch.pages();
    let dir = scratch.0.join(DIR).join(MOMENTS);
    let kept = || fs::read_dir(&dir).unwrap().count();
    pages
        .moment(
            &moment(MORNING, "Mai's birthday\nA cake with\u{202e} candles."),
            JPEG,
        )
        .unwrap();
    pages
        .moment(&moment(MORNING + DAY_MS, "The new job"), JPEG)
        .unwrap();
    assert_eq!(kept(), 4);
    let picture = dir.join(format!("{MORNING}.jpg"));
    assert_eq!(fs::read(&picture).unwrap(), JPEG);
    assert_eq!(
        fs::metadata(&picture).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::read_to_string(dir.join(format!("{MORNING}.md"))).unwrap(),
        "# 2026-12-22 09:05\n\nFelt: happy\n\nMai's birthday\nA cake with candles.\n"
    );
    let told = || pages.answer(&Page::Moments, MORNING).unwrap().text;
    assert_eq!(
        told(),
        "- 2026-12-22 09:05 Mai's birthday (felt happy)\n\
         - 2026-12-23 09:05 The new job (felt happy)\n"
    );
    // The same moment again is one moment; a year on, both are still there.
    pages
        .moment(&moment(MORNING + DAY_MS, "The new job"), JPEG)
        .unwrap();
    pages.prune(MORNING + 400 * DAY_MS).unwrap();
    assert_eq!(kept(), 4);
    // Not a picture, none, no clock, no words: refused, and nothing is left behind.
    for (at, text, jpeg, why) in [
        (MORNING + 1, "x", &b"GIF89a"[..], "bad_picture"),
        (MORNING + 1, "x", &[][..], "bad_picture"),
        (1_000, "x", JPEG, "bad_moment"),
        (MORNING + 1, " ", JPEG, "bad_moment"),
    ] {
        assert_eq!(pages.moment(&moment(at, text), jpeg), Err(why));
    }
    assert_eq!(kept(), 4);
    // About it: the picture and the page of that one.
    assert_eq!(pages.forget_about(&[vec!["cake".into()]]).unwrap(), 1);
    assert_eq!(told(), "- 2026-12-23 09:05 The new job (felt happy)\n");
    assert!(!picture.exists());
    pages.forget_person("p-0123456789abcdef").unwrap();
    assert_eq!(kept(), 0);
    // One from before the last forget was on its way here then: refused. One from after is kept.
    assert_eq!(pages.moment(&moment(MORNING, "x"), JPEG), Err("forgotten"));
    assert_eq!(kept(), 0);
    let after = now_unix_ms() + 60_000;
    pages.moment(&moment(after, "x"), JPEG).unwrap();
    assert_eq!(kept(), 2);
    pages.forget_all().unwrap();
    assert_eq!(kept(), 0);
}

/// Each kind of forget refuses a picture taken before it, one that found nothing too.
#[test]
fn each_forget_refuses_a_moment_from_before_it() {
    const JPEG: &[u8] = &[0xff, 0xd8, 0xff];
    let forgets: [fn(&Pages); 3] = [
        |pages| assert_eq!(pages.forget_about(&[vec!["party".into()]]).unwrap(), 0),
        |pages| pages.forget_person("p-0123456789abcdef").unwrap(),
        |pages| pages.forget_all().unwrap(),
    ];
    for (n, forget) in forgets.into_iter().enumerate() {
        let scratch = Scratch::new(&format!("moment-late{n}"));
        let pages = scratch.pages();
        let taken = now_unix_ms();
        forget(&pages);
        assert_eq!(pages.moment(&moment(taken, "x"), JPEG), Err("forgotten"));
        pages.moment(&moment(taken + 60_000, "x"), JPEG).unwrap();
    }
}

/// The list alone holds the owner's own name (the PM's 02:14, 24 Dec): it is where a wrong name
/// is corrected. A day's page still says "the person".
#[test]
fn the_learned_list_keeps_the_owners_name() {
    let scratch = Scratch::new("named");
    let name = scratch.0.join("name");
    fs::write(&name, "Sam\n").unwrap();
    let pages = scratch.pages().owner_file(Some(name));
    assert_eq!(pages.without_name("Sam is in"), "the person is in");
    let said = "The person is called Sam, not Dan.";
    pages.learned(None, &[said.to_owned()]).unwrap();
    let text = pages.answer(&Page::Learned, MORNING).unwrap().text;
    assert!(text.ends_with(&format!("- {said}\n")), "{text}");
}

/// A person's routines are their page's one section, written whole, under the title, in the one
/// form: the notes before and after stay, a name in a routine is taken out, and none removes it.
#[test]
fn a_persons_routines_are_one_section_under_the_title_written_whole() {
    let scratch = Scratch::new("routines");
    let pages = scratch.pages();
    let at = CLOCK_SET_UNIX_MS + 86_400_000;
    assert!(pages.note_about("owner", at, "likes tea black").unwrap());
    let coffee = routines::Routine::parse("- 09:30 mon-fri: coffee").unwrap();
    let walk = routines::Routine::parse("- 18:00 sat-sun: a walk outside").unwrap();
    assert!(
        pages
            .set_routines("owner", &[coffee.clone(), walk])
            .unwrap()
    );
    assert!(pages.note_about("owner", at, "back from a trip").unwrap());
    let file = scratch.0.join(DIR).join("people").join("owner.md");
    let page = fs::read_to_string(&file).unwrap();
    assert!(
        page.starts_with(
            "# owner\n\n## Routines\n- 09:30 mon-fri: coffee\n- 18:00 sat-sun: a walk outside\n\n"
        ),
        "{page}"
    );
    assert!(
        page.contains("likes tea black") && page.ends_with("back from a trip\n"),
        "{page}"
    );
    let read: Vec<String> = routines::of_page(&page)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        read,
        ["- 09:30 mon-fri: coffee", "- 18:00 sat-sun: a walk outside"]
    );
    // Written whole again: the old section goes, the notes stay, in their order.
    assert!(pages.set_routines("owner", &[coffee]).unwrap());
    let page = fs::read_to_string(&file).unwrap();
    assert_eq!(routines::of_page(&page).len(), 1);
    assert_eq!(page.matches(routines::HEADING).count(), 1);
    assert!(page.find("likes tea black") < page.find("back from a trip"));
    // None removes it.
    assert!(pages.set_routines("owner", &[]).unwrap());
    let page = fs::read_to_string(&file).unwrap();
    assert!(
        !page.contains(routines::HEADING) && page.contains("likes tea black"),
        "{page}"
    );
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    // A page of no fit person isn't written.
    assert!(!pages.set_routines("The Owner", &[]).unwrap());
}

#[test]
fn the_routines_section_moves_under_the_title_and_keeps_every_other_line() {
    let page = "# owner\n\n- Tue likes tea\n## Routines\n- 07:00 daily: stretch\n\n- Wed a note\n";
    let new = with_routines(page, &["- 09:30 mon-fri: coffee".to_owned()]);
    assert_eq!(
        new,
        "# owner\n\n## Routines\n- 09:30 mon-fri: coffee\n\n- Tue likes tea\n\n- Wed a note\n"
    );
}

/// Notes written while the routines are rewritten are all kept: the page's lock keeps a note's
/// append and the routines' rename apart (Reviewers 1 and 4 on #12584).
#[test]
fn no_note_is_lost_while_the_routines_are_rewritten() {
    let scratch = Scratch::new("routines-race");
    let pages = std::sync::Arc::new(scratch.pages());
    let at = CLOCK_SET_UNIX_MS + 86_400_000;
    let coffee = routines::Routine::parse("- 09:30 mon-fri: coffee").unwrap();
    let notes = {
        let pages = pages.clone();
        std::thread::spawn(move || {
            for n in 0..60 {
                assert!(
                    pages
                        .note_about("owner", at, &format!("note number {n}"))
                        .unwrap()
                );
            }
        })
    };
    for n in 0..60 {
        let list = if n % 2 == 0 {
            vec![coffee.clone()]
        } else {
            Vec::new()
        };
        assert!(pages.set_routines("owner", &list).unwrap());
    }
    notes.join().unwrap();
    let page = fs::read_to_string(scratch.0.join(DIR).join("people").join("owner.md")).unwrap();
    for n in 0..60 {
        assert!(
            page.contains(&format!("note number {n}\n")),
            "note {n} lost:\n{page}"
        );
    }
}

/// A forget of everyone while the routines are rewritten brings back no note: the rewrite takes
/// the same lock as the forget, so a page read before the forget is never renamed back after it
/// (Reviewer 1 on #12584).
#[test]
fn a_forget_of_everyone_is_not_undone_by_a_routines_rewrite() {
    let scratch = Scratch::new("routines-forget");
    let pages = std::sync::Arc::new(scratch.pages());
    let at = CLOCK_SET_UNIX_MS + 86_400_000;
    let coffee = routines::Routine::parse("- 09:30 mon-fri: coffee").unwrap();
    for _ in 0..20 {
        for n in 0..20 {
            assert!(
                pages
                    .note_about("owner", at, &format!("old note {n}"))
                    .unwrap()
            );
        }
        let rewriting = {
            let pages = pages.clone();
            let coffee = coffee.clone();
            std::thread::spawn(move || {
                for _ in 0..30 {
                    pages
                        .set_routines("owner", std::slice::from_ref(&coffee))
                        .unwrap();
                }
            })
        };
        pages.forget_all().unwrap();
        rewriting.join().unwrap();
        let file = scratch.0.join(DIR).join("people").join("owner.md");
        if let Ok(page) = fs::read_to_string(&file) {
            // A rewrite after the forget may write the routines again, never the notes.
            assert!(
                !page.contains("old note"),
                "a forgotten note came back:\n{page}"
            );
        }
        pages.forget_all().unwrap();
    }
}

/// The night's tidy reads the person's page and their last days' pages, oldest first, each cut
/// to its newest whole lines, and only days with a page; no person id is no read.
#[test]
fn the_tidy_reads_the_persons_page_and_their_last_days() {
    let scratch = Scratch::new("tidy-read");
    let pages = scratch.pages();
    let day = 86_400_000;
    let now = CLOCK_SET_UNIX_MS + 20 * day;
    assert!(pages.note_about("owner", now, "likes coffee").unwrap());
    assert!(pages.note(now - 2 * day, "coffee at 9:30").unwrap());
    assert!(pages.note(now - day, "coffee at 9:35").unwrap());
    assert!(pages.note(now - 20 * day, "long ago").unwrap());
    for n in 0..20 {
        assert!(
            pages
                .note(now, &format!("today's note {n} {}", "x".repeat(180)))
                .unwrap()
        );
    }
    let read = pages.tidy_read("owner", 14, now).unwrap();
    assert!(read.person.contains("likes coffee"), "{}", read.person);
    let days: Vec<&str> = read.days.iter().map(|day| day.day.as_str()).collect();
    assert_eq!(
        days,
        [
            pages.day_name(now - 2 * day),
            pages.day_name(now - day),
            pages.day_name(now)
        ]
    );
    assert!(read.days[0].text.contains("coffee at 9:30"));
    assert!(
        read.days
            .iter()
            .all(|day| day.text.len() <= routines::READ_DAY_BYTES)
    );
    assert!(
        read.days[2].text.contains("today's note 19"),
        "the newest lines are kept"
    );
    assert!(
        !read.days[2].text.contains("today's note 0 "),
        "the oldest are cut"
    );
    assert!(pages.tidy_read("../x", 14, now).is_err());
}

/// A forget of the person or of everyone between the tidy's read and its write refuses the
/// write, and the forgotten page is not made again; with no forget the write goes (Reviewer 1
/// on #12638).
#[test]
fn a_forget_between_the_tidys_read_and_write_refuses_the_write() {
    let scratch = Scratch::new("tidy-forget");
    let pages = scratch.pages();
    let now = CLOCK_SET_UNIX_MS + 86_400_000;
    let coffee = routines::Routine::parse("- 09:30 mon-fri: coffee").unwrap();
    let page = scratch.0.join(DIR).join("people").join("owner.md");
    for forget in [
        Pages::forget_person as fn(&Pages, &str) -> io::Result<()>,
        |pages: &Pages, _: &str| pages.forget_all(),
        |pages: &Pages, _: &str| {
            let gone = pages.forget_about(&[vec!["coffee".to_owned()]])?;
            assert_eq!(gone, 1);
            fs::remove_file(pages.root.join("people").join("owner.md"))
        },
    ] {
        assert!(pages.note_about("owner", now, "likes coffee").unwrap());
        let read = pages.tidy_read("owner", 14, now).unwrap();
        forget(&pages, "owner").unwrap();
        assert_eq!(
            pages
                .set_routines_unless_forgotten("owner", std::slice::from_ref(&coffee), read.forgets)
                .unwrap(),
            None
        );
        assert!(!page.exists(), "the forgotten page came back");
    }
    let read = pages.tidy_read("owner", 14, now).unwrap();
    assert_eq!(
        pages
            .set_routines_unless_forgotten("owner", std::slice::from_ref(&coffee), read.forgets)
            .unwrap(),
        Some(true)
    );
}

/// Contract 0.115: each write of a page moves its own count, a forget moves them all, and a read or
/// a refused write moves none.
#[test]
fn a_count_moves_with_each_write_of_its_page_and_never_with_a_read() {
    let dir = Scratch::new("counts");
    let pages = Pages::open(&dir.0, LocalTime::zone("UTC").unwrap(), 30).unwrap();
    let at = CLOCK_SET_UNIX_MS + 86_400_000;
    pages.prune(at).unwrap();
    let start = pages.counts();
    assert!(pages.note(at, "The rain began.").unwrap());
    assert_eq!(pages.counts().today, start.today + 1);
    assert_eq!(pages.counts().person, start.person);
    assert!(pages.note_about("owner", at, "Likes tea.").unwrap());
    assert_eq!(pages.counts().person, start.person + 1);
    pages.learned(None, &["Has a dog.".to_owned()]).unwrap();
    assert_eq!(pages.counts().learned, start.learned + 1);
    let before = pages.counts();
    pages.answer(&Page::Today, at).unwrap();
    pages.answer(&Page::Learned, at).unwrap();
    assert!(!pages.note(at, "  ").unwrap());
    assert_eq!(pages.counts(), before);
    pages.forget_all().unwrap();
    let after = pages.counts();
    assert!(after.person > before.person && after.today > before.today);
    assert!(after.learned > before.learned && after.place > before.place);
}

/// The teller wakes at the change itself: with an hour to wait, only a change ends it.
#[test]
fn a_change_ends_the_wait_for_one() {
    let dir = Scratch::new("wakes");
    let pages = Arc::new(Pages::open(&dir.0, LocalTime::zone("UTC").unwrap(), 30).unwrap());
    let told = pages.counts();
    let writer = Arc::clone(&pages);
    let writes = thread::spawn(move || writer.learned(None, &["Has a dog.".to_owned()]).unwrap());
    let now = pages.counts_after(&told, Duration::from_secs(3_600));
    assert_eq!(now.learned, told.learned + 1);
    writes.join().unwrap();
}

/// Each way to forget gives another mark, a page written doesn't, and a restart keeps it: a program
/// that was down compares it with the one it kept.
#[test]
fn each_forget_has_its_own_mark_and_a_restart_keeps_it() {
    let dir = Scratch::new("mark");
    let open = || Pages::open(&dir.0, LocalTime::zone("UTC").unwrap(), 30).unwrap();
    let pages = open();
    let mut last = pages.forgot();
    pages.learned(None, &["Has a dog.".to_owned()]).unwrap();
    assert_eq!(pages.forgot(), last, "nothing was forgotten");
    let forgets: [&dyn Fn(&Pages); 4] = [
        &|p| p.forget_list(None).unwrap(),
        &|p| p.forget_person("anyone").unwrap(),
        &|p| {
            p.forget_about(&[vec!["dog".to_owned()]]).unwrap();
        },
        &|p| p.forget_all().unwrap(),
    ];
    for (which, forget) in forgets.iter().enumerate() {
        forget(&pages);
        let now = pages.forgot();
        assert_ne!(now, last, "forget {which}");
        assert_eq!(open().forgot(), now, "after a restart, forget {which}");
        last = now;
    }
    // One that can't be read is never taken for the last.
    std::fs::write(dir.0.join(DIR).join("forgot"), "").unwrap();
    assert_ne!(open().forgot(), last);
}

/// A mark that can't be written is an error the asker hears, and every page goes all the same.
#[test]
fn a_forget_goes_on_when_its_mark_cannot_be_written() {
    let dir = Scratch::new("no-mark");
    let pages = Pages::open(&dir.0, LocalTime::zone("UTC").unwrap(), 30).unwrap();
    let at = CLOCK_SET_UNIX_MS + 86_400_000;
    let root = dir.0.join(DIR);
    let page = root.join("people").join("owner.md");
    // A directory where the new mark is written first: it can't be made.
    fs::create_dir(root.join(".forgot.new")).unwrap();
    let all = |p: &Pages| p.forget_all().is_err();
    let tea = |p: &Pages| p.forget_about(&[vec!["tea".to_owned()]]).is_err();
    for forget in [&all as &dyn Fn(&Pages) -> bool, &tea] {
        assert!(pages.note_about("owner", at, "Likes tea.").unwrap());
        assert!(forget(&pages));
        assert!(
            !fs::read_to_string(&page)
                .unwrap_or_default()
                .contains("tea")
        );
    }
}

/// A change is said on the bus, and again each second for a reader that came late.
#[test]
fn a_changed_page_is_told_on_the_bus() {
    let dir = Scratch::new("told");
    let root = Scratch::new("told-bus");
    let pages = Arc::new(Pages::open(&dir.0, LocalTime::zone("UTC").unwrap(), 30).unwrap());
    let bus = Bus::new(&root.0).unwrap();
    let mut heard = bus
        .subscribe_typed(MemoryPages::TOPIC, "test", MemoryPages::TYPE)
        .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let telling = tell(&bus, Arc::clone(&pages), Arc::clone(&stop), |_| {}).unwrap();
    let next = |heard: &mut Subscriber| -> MemoryPages {
        heard
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("said each second")
            .parse()
            .unwrap()
    };
    let first = next(&mut heard);
    pages.learned(None, &["Has a dog.".to_owned()]).unwrap();
    let told = loop {
        let told = next(&mut heard);
        if told != first {
            break told;
        }
    };
    assert_eq!(told.pages.learned, first.pages.learned + 1);
    assert_eq!(told.run, first.run);
    assert_eq!(told.forgot, first.forgot, "nothing was forgotten");
    assert_eq!(next(&mut heard), told, "said again, unchanged");
    pages.forget_list(None).unwrap();
    let mark = pages.forgot();
    assert_ne!(mark, first.forgot);
    while next(&mut heard).forgot != mark {}
    stop.store(true, Ordering::Relaxed);
    telling.join().unwrap();
}

/// A record with no distinctive word just after midnight: the day's pages lose the lines from ten minutes
/// before it to five after, on the day before too, and keep every other line.
#[test]
fn a_wordless_record_after_midnight_takes_the_lines_of_its_time_on_both_days() {
    let scratch = Scratch::new("wordless-midnight");
    let pages = scratch.pages();
    // 2026-12-23 00:02 at UTC+7.
    let at = MORNING + (14 * 60 + 55 + 2) * 60_000;
    for (minutes_after, text) in [
        (-22, "late tea"),
        (-7, "a word at night"),
        (1, "just past"),
        (6, "later"),
    ] {
        pages
            .note(at.checked_add_signed(minutes_after * 60_000).unwrap(), text)
            .unwrap();
    }
    let gone = Gone {
        person: "p-0123456789abcdef".into(),
        at_unix_ms: at,
        words: Vec::new(),
        near: Vec::new(),
        numbers: Vec::new(),
    };
    pages.forget_records(Some(&[gone])).unwrap();
    let day =
        |name: &str| fs::read_to_string(scratch.0.join(format!("Pages/days/{name}.md"))).unwrap();
    assert_eq!(day("2026-12-22"), "# 2026-12-22\n\n- 23:40 late tea\n");
    assert_eq!(day("2026-12-23"), "# 2026-12-23\n\n- 00:08 later\n");
}

/// A record with no distinctive word just before midnight: its time reaches the next day, on the day's pages
/// and on its person's page (whose notes have only a day); the day after stays.
#[test]
fn a_wordless_record_before_midnight_reaches_the_next_days_pages() {
    let scratch = Scratch::new("wordless-next");
    let pages = scratch.pages();
    let who = "p-0123456789abcdef";
    // 2026-12-22 23:57 at UTC+7.
    let at = MORNING + (14 * 60 + 52) * 60_000;
    pages.note(at + 4 * 60_000, "just past").unwrap();
    pages.note(at + 9 * 60_000, "later").unwrap();
    pages
        .note_about(who, at + 4 * 60_000, "a night note")
        .unwrap();
    pages
        .note_about(who, at + 2 * DAY_MS, "a note of the day after")
        .unwrap();
    let gone = Gone {
        person: who.into(),
        at_unix_ms: at,
        words: Vec::new(),
        near: Vec::new(),
        numbers: Vec::new(),
    };
    pages.forget_records(Some(&[gone])).unwrap();
    let day = fs::read_to_string(scratch.0.join("Pages/days/2026-12-23.md")).unwrap();
    assert_eq!(day, "# 2026-12-23\n\n- 00:06 later\n");
    let person = fs::read_to_string(scratch.0.join(format!("Pages/people/{who}.md"))).unwrap();
    assert!(
        !person.contains("a night note") && person.contains("a note of the day after"),
        "{person}"
    );
}

/// Where the clock goes back an hour (America/New_York, 2026-11-01, 02:00 EDT is 01:00 EST), a record at
/// 01:02 EST reads its time minute by minute: 01:52 to 01:59 EDT, then 01:00 to 01:07 EST. The lines of
/// either go; those before and after stay.
#[test]
fn a_wordless_record_reads_its_time_across_a_clock_put_back() {
    let scratch = Scratch::new("wordless-dst");
    let pages = Pages::open(&scratch.0, LocalTime::zone("America/New_York").unwrap(), 30).unwrap();
    // 2026-11-01 06:02 UTC, 01:02 EST.
    let at: u64 = 1_793_512_920_000;
    for (minutes_after, text) in [
        (-82, "early"),
        (-9, "before the change"),
        (-1, "after the change"),
        (88, "later"),
    ] {
        pages
            .note(at.checked_add_signed(minutes_after * 60_000).unwrap(), text)
            .unwrap();
    }
    let page = || fs::read_to_string(scratch.0.join("Pages/days/2026-11-01.md")).unwrap();
    assert_eq!(
        page(),
        "# 2026-11-01\n\n- 00:40 early\n- 01:53 before the change\n- 01:01 after the change\n- 02:30 later\n"
    );
    let gone = Gone {
        person: "p-0123456789abcdef".into(),
        at_unix_ms: at,
        words: Vec::new(),
        near: Vec::new(),
        numbers: Vec::new(),
    };
    pages.forget_records(Some(&[gone])).unwrap();
    assert_eq!(page(), "# 2026-11-01\n\n- 00:40 early\n- 02:30 later\n");
}

/// A record's number goes by its digits alone: "10" takes a line that says 10, never one only timed 10:00.
#[test]
fn a_forgotten_number_is_read_past_a_lines_time() {
    let scratch = Scratch::new("number-time");
    let pages = scratch.pages();
    pages.note(MORNING + 55 * 60_000, "Orla said no").unwrap();
    pages
        .note(MORNING + 115 * 60_000, "ten 10 cups of tea")
        .unwrap();
    let gone = Gone {
        person: "p-0123456789abcdef".into(),
        at_unix_ms: MORNING,
        words: Vec::new(),
        near: Vec::new(),
        numbers: vec!["10".into()],
    };
    pages.forget_records(Some(&[gone])).unwrap();
    assert_eq!(
        fs::read_to_string(scratch.0.join("Pages/days/2026-12-22.md")).unwrap(),
        "# 2026-12-22\n\n- 10:00 Orla said no\n"
    );
}

/// A line whose last time is before its first (a clock put back between them, "- 22:00 to 01:00") runs to
/// the day's end: a record with no word at 23:00 takes it.
#[test]
fn a_line_whose_clock_went_back_runs_to_the_days_end() {
    let scratch = Scratch::new("went-back");
    let pages = scratch.pages();
    // 2026-12-22 23:00 at UTC+7.
    let at = MORNING + (13 * 60 + 55) * 60_000;
    pages.note(at - 120 * 60_000, "other").unwrap();
    let file = scratch.0.join("Pages/days/2026-12-22.md");
    fs::write(
        &file,
        "# 2026-12-22\n\n- 21:00 other\n- 22:00 to 01:00, 2 times: the fan ran\n",
    )
    .unwrap();
    let gone = Gone {
        person: "p-0123456789abcdef".into(),
        at_unix_ms: at,
        words: Vec::new(),
        near: Vec::new(),
        numbers: Vec::new(),
    };
    pages.forget_records(Some(&[gone])).unwrap();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "# 2026-12-22\n\n- 21:00 other\n"
    );
}

/// A short number the person said just before midnight reaches the next day's page, one of its time's days;
/// the day after stays.
#[test]
fn a_short_number_before_midnight_reaches_the_next_days_page() {
    let scratch = Scratch::new("number-next");
    let pages = scratch.pages();
    // 2026-12-22 23:57 at UTC+7.
    let at = MORNING + (14 * 60 + 52) * 60_000;
    pages
        .note(at + 60 * 60_000, "Locker 42 was opened")
        .unwrap();
    pages.note(at + 2 * DAY_MS, "Locker 42 again").unwrap();
    let gone = Gone {
        person: "p-0123456789abcdef".into(),
        at_unix_ms: at,
        words: Vec::new(),
        near: Vec::new(),
        numbers: vec!["42".into()],
    };
    pages.forget_records(Some(&[gone])).unwrap();
    let days = scratch.0.join("Pages/days");
    assert!(!days.join("2026-12-23.md").exists());
    assert!(
        fs::read_to_string(days.join("2026-12-24.md"))
            .unwrap()
            .contains("Locker 42 again")
    );
}

/// A short number the person said just after midnight reaches a note of the day before, dated from ten
/// minutes before it: "Locker code 42" at 23:58 on the person's page goes with 00:02's "42".
#[test]
fn a_short_number_after_midnight_reaches_the_persons_note_of_the_day_before() {
    let scratch = Scratch::new("number-before");
    let pages = scratch.pages();
    let who = "p-0123456789abcdef";
    // 2026-12-23 00:02 at UTC+7.
    let at = MORNING + (14 * 60 + 57) * 60_000;
    pages
        .note_about(who, at - 4 * 60_000, "Locker code 42")
        .unwrap();
    pages
        .note_about(who, at - 2 * DAY_MS, "drinks green tea")
        .unwrap();
    let gone = Gone {
        person: who.into(),
        at_unix_ms: at,
        words: Vec::new(),
        near: Vec::new(),
        numbers: vec!["42".into()],
    };
    pages.forget_records(Some(&[gone])).unwrap();
    let person = fs::read_to_string(scratch.0.join(format!("Pages/people/{who}.md"))).unwrap();
    assert!(
        !person.contains("Locker code 42") && person.contains("drinks green tea"),
        "{person}"
    );
}
