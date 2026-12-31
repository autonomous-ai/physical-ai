//! What the lamp says while a person calibrates its arm by hand, in every language it speaks. The app shows the same, but
//! both hands are on the lamp then.
use serde_json::Value;

/// The languages of each line, English first (`pai_msgs::setup_lines`).
const LANGUAGES: [&str; 8] = ["en", "vi", "ja", "zh", "ko", "fr", "da", "es"];

/// One line in the order of [`LANGUAGES`]. `{}` is where the joints go.
pub type Line = [&'static str; 8];

const LOOSE: Line = [
    "My arm is loose now. Hold my head all the time, and move every joint slowly to both ends, until I say that it's done.",
    "Cánh tay mình đang thả lỏng. Bạn giữ đầu mình suốt nhé, và xoay từng khớp thật chậm tới hết cả hai phía, đến khi mình báo xong.",
    "腕の力を抜いたよ。ずっと頭を支えたまま、関節をひとつずつ、両方の端までゆっくり動かしてね。終わったら教えるよ。",
    "我的手臂已经放松了。请一直扶住我的头，把每个关节慢慢转到两边的尽头，直到我说好了为止。",
    "이제 제 팔에 힘을 뺐어요. 제 머리를 계속 받친 채로, 관절을 하나씩 양쪽 끝까지 천천히 움직여 주세요. 다 되면 말할게요.",
    "Mon bras est relâché. Tenez toujours ma tête et bougez chaque articulation lentement jusqu'à ses deux butées, jusqu'à ce que je dise que c'est bon.",
    "Min arm er løs nu. Hold hele tiden mit hoved, og bevæg hvert led langsomt helt ud til begge sider, indtil jeg siger, at det er færdigt.",
    "Mi brazo está suelto. Sujeta mi cabeza todo el tiempo y mueve cada articulación despacio hasta sus dos topes, hasta que te diga que ya está.",
];
const DONE: Line = [
    "The {} is done.",
    "Xong {}.",
    "{}はできたよ。",
    "{}好了。",
    "{} 됐어요.",
    "C'est bon pour {}.",
    "Færdig med {}.",
    "Ya está {}.",
];
const LEFT: Line = [
    "Still to move: {}.",
    "Còn phải xoay: {}.",
    "あと動かすのは、{}だよ。",
    "还要转动：{}。",
    "남은 관절: {}.",
    "Il reste à bouger : {}.",
    "Mangler endnu: {}.",
    "Falta mover: {}.",
];
const NOT_YET: Line = [
    "Not yet.",
    "Chưa xong đâu.",
    "まだだよ。",
    "还没好。",
    "아직이에요.",
    "Pas encore.",
    "Ikke endnu.",
    "Todavía no.",
];
const ALL_DONE: Line = [
    "Every joint is done.",
    "Xong hết các khớp rồi.",
    "全部の関節ができたよ。",
    "所有关节都好了。",
    "모든 관절이 다 됐어요.",
    "Toutes les articulations sont faites.",
    "Alle led er færdige.",
    "Ya están todas las articulaciones.",
];
const FOLD: Line = [
    "Turn my base and my head straight, and lay my arm all the way down.",
    "Bạn xoay đế và đầu mình về thẳng, rồi hạ cánh tay mình xuống hết nhé.",
    "台座と頭をまっすぐに戻して、腕を一番下まで下ろしてね。",
    "请把我的底座和头转正，再把手臂完全放下。",
    "받침대와 머리를 똑바로 돌리고, 팔을 끝까지 내려 주세요.",
    "Remettez ma base et ma tête droites, et couchez mon bras tout en bas.",
    "Drej min fod og mit hoved lige, og læg min arm helt ned.",
    "Pon rectas mi base y mi cabeza, y baja mi brazo del todo.",
];
/// "Done" is the app's button, as it is written there.
const HANDS_OFF: Line = [
    "Then take your hands off, and tap Done in the app.",
    "Rồi bỏ tay ra và chạm Done trong ứng dụng.",
    "それから手を離して、アプリのDoneを押してね。",
    "然后松开手，在应用里点Done。",
    "그런 다음 손을 떼고 앱에서 Done을 눌러 주세요.",
    "Puis lâchez-moi et touchez Done dans l'application.",
    "Slip så, og tryk på Done i appen.",
    "Luego suéltame y toca Done en la app.",
];
const MOVING: Line = [
    "Something still moves.",
    "Vẫn còn gì đó đang động đậy.",
    "まだ何か動いているよ。",
    "还有东西在动。",
    "아직 움직이는 게 있어요.",
    "Quelque chose bouge encore.",
    "Noget bevæger sig stadig.",
    "Algo se mueve todavía.",
];
const NOT_DOWN: Line = [
    "Not all the way down yet: {}.",
    "Chưa hạ hết xuống: {}.",
    "まだ下まで降りていないよ。{}。",
    "还没有完全放下：{}。",
    "아직 끝까지 내려가지 않았어요: {}.",
    "Pas encore tout en bas : {}.",
    "Endnu ikke helt nede: {}.",
    "Aún no está abajo del todo: {}.",
];
/// Said before the arm starts.
pub const RIGHT: Line = [
    "My arm reads right again. Keep your hands away, I start it now.",
    "Cánh tay mình đã chuẩn lại rồi. Bạn đừng chạm vào nhé, mình khởi động nó đây.",
    "腕の位置が正しくなったよ。これから動かすから、手を離していてね。",
    "我的手臂位置又对了。请把手拿开，我现在启动它。",
    "제 팔이 다시 제자리를 찾았어요. 이제 움직일 테니 손을 떼 주세요.",
    "Mon bras est de nouveau bien réglé. Écartez vos mains, je le démarre.",
    "Min arm passer igen. Hold hænderne væk, jeg starter den nu.",
    "Mi brazo vuelve a estar bien. Aparta las manos, lo pongo en marcha.",
];
const NOTHING: Line = [
    "Every joint reads right already. Nothing was changed.",
    "Các khớp đều chuẩn sẵn rồi. Mình không đổi gì cả.",
    "関節は全部正しいままだったよ。何も変えていないよ。",
    "每个关节本来就是对的。什么都没有改。",
    "모든 관절이 이미 맞아요. 아무것도 바꾸지 않았어요.",
    "Toutes les articulations sont déjà bien réglées. Rien n'a été changé.",
    "Alle led passer allerede. Intet er ændret.",
    "Todas las articulaciones ya estaban bien. No he cambiado nada.",
];
const REFUSED: Line = [
    "Nothing was changed. Please look at the app.",
    "Chưa có gì thay đổi. Bạn xem trong ứng dụng nhé.",
    "何も変わっていないよ。アプリを見てね。",
    "什么都没有改。请看一下应用。",
    "아무것도 바뀌지 않았어요. 앱을 확인해 주세요.",
    "Rien n'a été changé. Regardez dans l'application.",
    "Intet er ændret. Se i appen.",
    "No se ha cambiado nada. Mira en la app.",
];
pub const UP: Line = [
    "Done. I can move my arm again.",
    "Xong rồi. Mình cử động tay được rồi.",
    "できた。また腕を動かせるよ。",
    "好了。我又能动手臂了。",
    "다 됐어요. 이제 다시 팔을 움직일 수 있어요.",
    "C'est fait. Je peux de nouveau bouger mon bras.",
    "Færdig. Jeg kan bevæge min arm igen.",
    "Listo. Ya puedo mover el brazo otra vez.",
];
pub const NOT_UP: Line = [
    "My arm did not start. Please look at the app.",
    "Cánh tay mình chưa khởi động được. Bạn xem trong ứng dụng nhé.",
    "腕が動き出さないよ。アプリを見てね。",
    "我的手臂没有启动。请看一下应用。",
    "제 팔이 시작되지 않았어요. 앱을 확인해 주세요.",
    "Mon bras n'a pas démarré. Regardez dans l'application.",
    "Min arm startede ikke. Se i appen.",
    "Mi brazo no ha arrancado. Mira en la app.",
];

/// Each joint by the name the body's tool gives it, English first.
const JOINTS: [Line; 5] = [
    [
        "base",
        "đế",
        "台座",
        "底座",
        "받침대",
        "la base",
        "foden",
        "la base",
    ],
    [
        "shoulder",
        "vai",
        "肩",
        "肩部",
        "어깨",
        "l'épaule",
        "skulderen",
        "el hombro",
    ],
    [
        "elbow",
        "khuỷu tay",
        "ひじ",
        "肘部",
        "팔꿈치",
        "le coude",
        "albuen",
        "el codo",
    ],
    [
        "wrist",
        "cổ tay",
        "手首",
        "手腕",
        "손목",
        "le poignet",
        "håndleddet",
        "la muñeca",
    ],
    [
        "head",
        "đầu",
        "頭",
        "头部",
        "머리",
        "la tête",
        "hovedet",
        "la cabeza",
    ],
];

/// Where `language` stands in [`LANGUAGES`]; English for any other.
fn at(language: &str) -> usize {
    LANGUAGES
        .iter()
        .position(|code| *code == language.trim())
        .unwrap_or(0)
}

/// `line` in `language`.
pub fn line(line: Line, language: &str) -> String {
    line[at(language)].to_owned()
}

/// The joints `value` names, one or several, as they are listed in `language`.
fn joints(value: &Value, language: &str) -> Option<String> {
    let names: Vec<&str> = match value {
        Value::String(name) => vec![name],
        Value::Array(names) => names.iter().filter_map(Value::as_str).collect(),
        _ => return None,
    };
    let at = at(language);
    let names: Vec<_> = (names.iter())
        .filter_map(|name| JOINTS.iter().find(|joint| joint[0] == *name))
        .map(|joint| joint[at])
        .collect();
    let between = if ["ja", "zh"].contains(&LANGUAGES[at]) {
        "、"
    } else {
        ", "
    };
    let and = [" and ", " và ", "と", "和", ", ", " et ", " og ", " y "][at];
    let (last, before) = names.split_last()?;
    Some(match before {
        [] => (*last).to_owned(),
        _ => format!("{}{and}{last}", before.join(between)),
    })
}

/// What the lamp says at the tool's `step`, in `language`; nothing where the next one says it.
pub fn of(step: &Value, language: &str) -> Option<String> {
    let say = |lines: &[Line]| lines.iter().map(|each| line(*each, language)).collect();
    let named = |with: Line, field: &str| {
        let names = joints(&step[field], language)?;
        Some(line(with, language).replace("{}", &names))
    };
    let left = || named(LEFT, "left");
    // Languages written without spaces have none between their sentences either.
    let space = if ["ja", "zh"].contains(&LANGUAGES[at(language)]) {
        ""
    } else {
        " "
    };
    let said: Vec<String> = match (step["event"].as_str()?, step["why"].as_str()) {
        ("loose", _) => say(&[LOOSE]),
        // The last joint's step is followed by `all_done`.
        ("done", _) => vec![named(DONE, "joint")?, left()?],
        ("waiting", _) => vec![left()?],
        ("all_done", _) => say(&[ALL_DONE, FOLD, HANDS_OFF]),
        ("again", Some("not_done")) => vec![line(NOT_YET, language), left()?],
        ("again", Some("moving")) => say(&[MOVING, HANDS_OFF]),
        ("again", Some("not_folded")) => {
            let mut said = vec![named(NOT_DOWN, "joint")?];
            said.extend::<Vec<_>>(say(&[FOLD, HANDS_OFF]));
            said
        }
        ("again", _) => say(&[FOLD, HANDS_OFF]),
        ("nothing_to_do", _) => say(&[NOTHING]),
        ("refused", _) => say(&[REFUSED]),
        _ => return None,
    };
    Some(said.join(space))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const EVERY: [Line; 13] = [
        LOOSE, DONE, LEFT, NOT_YET, ALL_DONE, FOLD, HANDS_OFF, MOVING, NOT_DOWN, RIGHT, NOTHING,
        REFUSED, UP,
    ];

    /// Each step in English as the app's page has it, and the last joint's without a list of none.
    #[test]
    fn each_step_has_its_words() {
        let says = |step| of(&step, "en").unwrap_or_default();
        assert!(says(json!({"event": "loose"})).starts_with("My arm is loose now."));
        assert_eq!(
            says(json!({"event": "done", "joint": "elbow", "left": ["base", "shoulder", "head"]})),
            "The elbow is done. Still to move: base, shoulder and head."
        );
        assert_eq!(
            says(json!({"event": "done", "joint": "head", "left": []})),
            ""
        );
        assert_eq!(
            says(json!({"event": "again", "why": "not_done", "left": ["wrist"]})),
            "Not yet. Still to move: wrist."
        );
        let down = json!({"event": "again", "why": "not_folded", "joint": ["shoulder", "elbow"]});
        assert!(says(down).starts_with("Not all the way down yet: shoulder and elbow. Turn my"));
        for step in ["set", "numbers", "something_new"] {
            assert_eq!(says(json!({"event": step})), "", "{step}");
        }
    }

    /// Every line is there in every language, short enough for one piece of talk, with its place for the joints kept.
    #[test]
    fn every_language_has_every_line() {
        for line in EVERY.into_iter().chain([NOT_UP]).chain(JOINTS) {
            let places = line.map(|words| words.matches("{}").count());
            assert!(places.iter().all(|count| *count == places[0]), "{line:?}");
            assert!(line.iter().all(|words| !words.is_empty()), "{line:?}");
        }
        let all = json!(["base", "shoulder", "elbow", "wrist", "head"]);
        for language in LANGUAGES {
            for step in [
                json!({"event": "loose"}),
                json!({"event": "done", "joint": "base", "left": all}),
                json!({"event": "all_done"}),
                json!({"event": "again", "why": "not_folded", "joint": all}),
            ] {
                let said = of(&step, language).unwrap();
                assert!(!said.contains("{}"), "{language}: {said}");
                assert!(
                    said.len() <= pai_msgs::TalkPiece::MOST_BYTES,
                    "{language}: {said}"
                );
            }
        }
        assert_eq!(
            of(&json!({"event": "again", "why": "moving"}), "xx\n").unwrap(),
            { "Something still moves. Then take your hands off, and tap Done in the app." }
        );
        let two = json!({"event": "waiting", "left": ["base", "head"]});
        assert_eq!(of(&two, "vi\n").unwrap(), "Còn phải xoay: đế và đầu.");
        assert_eq!(of(&two, "zh").unwrap(), "还要转动：底座和头部。");
    }
}
