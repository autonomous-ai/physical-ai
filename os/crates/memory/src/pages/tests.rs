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
    assert_eq!(pages.learned(&list).unwrap(), 2);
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
    assert_eq!(pages.learned(&long).unwrap(), MOST_LEARNED_ENTRIES);
    let text = pages.answer(&Page::Learned, MORNING).unwrap().text;
    assert!(!text.contains("Sam"));
    assert!(
        text.lines()
            .skip(2)
            .all(|line| line.chars().count() == 2 + MOST_LEARNED_ENTRY_CHARS)
    );
    // An empty list removes the page; so does either forget.
    assert_eq!(pages.learned(&[]).unwrap(), 0);
    assert!(!file.exists());
    pages.learned(&list).unwrap();
    pages.forget_person("p-0123456789abcdef").unwrap();
    assert!(!file.exists());
    pages.learned(&list).unwrap();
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
    pages.learned(&[said.to_owned()]).unwrap();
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

/// The tidy reads when someone came and left before the day's notes, in the lamp's local time, also
/// on a day without notes. The opening's pages never show it, a forget takes it and what is from
/// before it, and it goes with the old days.
#[test]
fn the_tidy_reads_when_someone_came_and_left() {
    let scratch = Scratch::new("stays");
    let pages = scratch.pages();
    let (minute, day) = (60_000, 86_400_000);
    // 10:00 local, days from now: nothing from before the pages were made is kept.
    let now = now_unix_ms();
    let today = now - (now + 7 * 60 * minute) % day + 10 * 60 * minute + 4 * day;
    let first = today - 2 * day;
    assert!(pages.note(first, "coffee").unwrap());
    assert!(pages.stay(first, true).unwrap());
    assert!(!pages.stay(first, true).unwrap(), "read twice, kept once");
    assert!(pages.stay(first + 90 * minute, false).unwrap());
    assert!(pages.stay(first + day, true).unwrap());
    let texts = |pages: &Pages| -> Vec<String> {
        let read = pages.tidy_read("owner", 14, today).unwrap();
        read.days.into_iter().map(|day| day.text).collect()
    };
    let read = texts(&pages);
    assert_eq!(read.len(), 2, "{read:?}");
    let stays = |lines: &str| format!("{}\n{lines}\n", routines::STAYS_HEADING);
    let came_and_left = stays("- 10:00 someone came\n- 11:30 nobody there\n");
    let notes = format!("# {}\n\n- 10:00 coffee\n", pages.day_name(first));
    assert_eq!(read[0], format!("{came_and_left}{notes}"));
    assert_eq!(read[1], stays("- 10:00 someone came\n"));
    let opening = pages.answer(&Page::Yesterday, first + day).unwrap();
    assert!(opening.text.contains("coffee") && !opening.text.contains("someone"));
    // Older than the days kept.
    assert!(!pages.stay(1, true).unwrap(), "no clock yet");
    fs::write(pages.stays_file("2025-01-02"), "- 10:00 someone came\n").unwrap();
    pages.pruned.store(i64::MIN, Ordering::Relaxed);
    pages.prune(today).unwrap();
    assert!(!pages.stays_file("2025-01-02").exists());
    assert_eq!(texts(&pages).len(), 2);
    for forget in [
        Pages::forget_person as fn(&Pages, &str) -> io::Result<()>,
        |pages: &Pages, _: &str| pages.forget_all(),
    ] {
        pages.stay(now_unix_ms() + minute, true).unwrap();
        forget(&pages, "owner").unwrap();
        assert_eq!(fs::read_dir(pages.root.join(STAYS)).unwrap().count(), 0);
        assert!(
            !scratch.pages().stay(now, false).unwrap(),
            "from before the forget, also after a restart"
        );
    }
}

/// The tidy is told on how many days someone was there at each set time and on how many nobody was,
/// by the day of the week. A time the lamp didn't look is in neither, the day's own text never shows
/// the looks, and a forget takes them.
#[test]
fn the_tidy_is_told_the_days_someone_was_there_and_the_days_nobody_was() {
    let scratch = Scratch::new("looks");
    let pages = scratch.pages();
    let (minute, day) = (60_000, 86_400_000);
    // 10:00 local, days from now: nothing from before the pages were made is kept.
    let now = now_unix_ms();
    let today = now - (now + 7 * 60 * minute) % day + 10 * 60 * minute + 9 * day;
    assert_eq!(
        pages.look_time(today) + 1,
        pages.look_time(today + 30 * minute)
    );
    assert_eq!(pages.look_time(today), pages.look_time(today + 29 * minute));
    // The same weekday twice, once with someone, and the day before today.
    assert!(pages.looked(today - 7 * day, true).unwrap());
    assert!(!pages.looked(today - 7 * day, true).unwrap(), "kept once");
    assert!(pages.looked(today, false).unwrap());
    assert!(pages.looked(today - day, true).unwrap());
    assert!(pages.looked(today - day + 30 * minute, false).unwrap());
    assert!(pages.stay(today - day, true).unwrap());
    let read = pages.tidy_read("owner", 14, today).unwrap();
    let weekday = usize::try_from((pages.local.day(today) + 3).rem_euclid(7)).unwrap();
    let before = (weekday + 6) % 7;
    let mut at_ten = routines::There {
        minute: 600,
        someone: [0; 7],
        looked: [0; 7],
    };
    let mut half_past = at_ten;
    half_past.minute = 630;
    at_ten.looked[weekday] = 2;
    at_ten.someone[weekday] = 1;
    at_ten.looked[before] = 1;
    at_ten.someone[before] = 1;
    half_past.looked[before] = 1;
    assert_eq!(read.there, [at_ten, half_past]);
    assert_eq!(read.days.len(), 1, "a day only looked at has no page");
    assert_eq!(usize::from(read.days[0].weekday), before);
    let came = format!("{}\n- 10:00 someone came\n\n", routines::STAYS_HEADING);
    assert_eq!(read.days[0].text.trim_end(), came.trim_end());
    pages.forget_all().unwrap();
    let read = pages.tidy_read("owner", 14, today).unwrap();
    assert!(read.there.is_empty() && read.days.is_empty());
}

/// 2026-12-25 is a Friday: the days of the week begin at Monday.
#[test]
fn a_days_weekday_is_the_calendars() {
    let scratch = Scratch::new("weekday");
    let pages = scratch.pages();
    let christmas = pai_local_time::unix_of("2026-12-25T12:00:00+07:00").unwrap() as u64 * 1_000;
    pages.note(christmas, "snow").unwrap();
    let read = pages.tidy_read("owner", 1, christmas).unwrap();
    assert_eq!(read.days[0].day, "2026-12-25");
    assert_eq!(
        routines::DAY_NAMES[usize::from(read.days[0].weekday)],
        "fri"
    );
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
    pages.learned(&["Has a dog.".to_owned()]).unwrap();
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
    let writes = thread::spawn(move || writer.learned(&["Has a dog.".to_owned()]).unwrap());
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
    pages.learned(&["Has a dog.".to_owned()]).unwrap();
    assert_eq!(pages.forgot(), last, "nothing was forgotten");
    let forgets: [&dyn Fn(&Pages); 4] = [
        &|p| p.forget_list().unwrap(),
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
    pages.learned(&["Has a dog.".to_owned()]).unwrap();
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
    pages.forget_list().unwrap();
    let mark = pages.forgot();
    assert_ne!(mark, first.forgot);
    while next(&mut heard).forgot != mark {}
    stop.store(true, Ordering::Relaxed);
    telling.join().unwrap();
}
