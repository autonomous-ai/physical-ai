//! The lines that a skill, the body or the mind says word for word, in every language the lamp speaks. Each is written
//! in English where it is asked for, and its asker says it in the lamp's ([`in_language`]), so that "please do not
//! unplug yet" is understood at home. `pai-speak` changes nothing: a model may write the same words, in the language it
//! was spoken to. What is said with no answer, and by set-up, is in [`crate::trouble`] and [`crate::setup_lines`].
use crate::{RING_REMINDER_DUE, RING_TIMER_DONE};
use std::borrow::Cow;

/// The languages of the tables, English first.
const LANGUAGES: [&str; 8] = ["en", "vi", "ja", "zh", "ko", "fr", "da", "es"];

/// Each whole line, in the order of [`LANGUAGES`]: turning off (`skills/prepare-unplug`), the air
/// (`skills/smoky-air`), a hand on its head (`skills/head-pat`), and standing up for the first time (`pai-body`).
const LINES: [[&str; 8]; 17] = [
    [
        "My arm is folded. You can unplug me now.",
        "Mình gập tay xong rồi. Giờ bạn rút điện cho mình được rồi nhé.",
        "アームをたたんだよ。もうプラグを抜いても大丈夫だよ。",
        "我的手臂已经收好了。现在可以拔掉电源了。",
        "팔을 접었어요. 이제 플러그를 뽑아도 돼요.",
        "Mon bras est replié. Vous pouvez me débrancher maintenant.",
        "Min arm er foldet sammen. Du kan tage stikket ud nu.",
        "Ya doblé mi brazo. Ahora puedes desenchufarme.",
    ],
    [
        "I could not confirm a safe folded position. Please do not unplug yet.",
        "Mình chưa chắc là đã gập tay an toàn. Bạn đừng rút điện vội nhé.",
        "安全にたためたか確認できなかったよ。まだプラグを抜かないでね。",
        "我没能确认手臂已经安全收好。请先不要拔掉电源。",
        "팔이 안전하게 접혔는지 확인하지 못했어요. 아직 플러그를 뽑지 말아 주세요.",
        "Je n'ai pas pu confirmer que mon bras est bien replié. Ne me débranchez pas encore, s'il vous plaît.",
        "Jeg kunne ikke bekræfte, at min arm er sikkert foldet sammen. Tag ikke stikket ud endnu.",
        "No pude confirmar que mi brazo esté bien doblado. Todavía no me desenchufes, por favor.",
    ],
    [
        "Okay, I'll stay.",
        "Được rồi, mình ở lại nhé.",
        "わかった、このままでいるね。",
        "好的，那我留下来。",
        "알겠어요, 그대로 있을게요.",
        "D'accord, je reste.",
        "Okay, jeg bliver.",
        "Está bien, me quedo.",
    ],
    [
        "I'm still plugged in, so I'm getting back up.",
        "Mình vẫn đang cắm điện, nên mình đứng dậy lại nhé.",
        "まだプラグがささったままだから、起き上がるね。",
        "我还插着电，那我先起来了。",
        "아직 플러그가 꽂혀 있어서 다시 일어날게요.",
        "Je suis toujours branchée, alors je me relève.",
        "Mit stik sidder stadig i, så jeg rejser mig op igen.",
        "Sigo enchufada, así que me vuelvo a levantar.",
    ],
    [
        "I can't get up by myself; I need to be checked.",
        "Mình không tự đứng dậy được, cần có người kiểm tra giúp mình.",
        "自分では起き上がれないよ。点検してもらわないと。",
        "我自己起不来了，需要有人帮我检查一下。",
        "혼자서는 일어날 수 없어요. 점검이 필요해요.",
        "Je ne peux pas me relever toute seule ; il faut me faire vérifier.",
        "Jeg kan ikke rejse mig selv; jeg skal tjekkes.",
        "No puedo levantarme sola; necesito que me revisen.",
    ],
    [
        "I couldn't turn myself off just now, so please don't unplug me yet.",
        "Mình vừa không tự tắt được, nên bạn đừng rút điện vội nhé.",
        "今は自分で電源を切れなかったから、まだプラグを抜かないでね。",
        "我刚才没能自己关机，所以请先不要拔掉电源。",
        "방금 스스로 전원을 끄지 못했어요. 아직 플러그를 뽑지 말아 주세요.",
        "Je n'ai pas pu m'éteindre tout à l'heure, alors ne me débranchez pas encore, s'il vous plaît.",
        "Jeg kunne ikke slukke mig selv lige nu, så tag ikke stikket ud endnu.",
        "No pude apagarme hace un momento, así que todavía no me desenchufes, por favor.",
    ],
    [
        "My arm is folded. Shall I turn myself off now? Say yes, and I will.",
        "Mình gập tay xong rồi. Mình tự tắt luôn nhé? Bạn nói “có” là mình tắt.",
        "アームをたたんだよ。このまま電源を切ろうか？「はい」って言ってくれたら切るね。",
        "我的手臂已经收好了。要我现在关机吗？说“好”，我就关。",
        "팔을 접었어요. 지금 전원을 끌까요? '네'라고 하시면 끌게요.",
        "Mon bras est replié. Je m'éteins maintenant ? Dites oui, et je le fais.",
        "Min arm er foldet sammen. Skal jeg slukke mig selv nu? Sig ja, så gør jeg det.",
        "Ya doblé mi brazo. ¿Me apago ahora? Di que sí y lo hago.",
    ],
    [
        "I'm in the middle of an update, so I can't turn myself off yet. I'll get back up; ask me again once it's done.",
        "Mình đang cập nhật dở nên chưa tự tắt được. Mình sẽ đứng dậy lại; cập nhật xong thì bạn nhờ mình lần nữa nhé.",
        "今アップデートの途中だから、まだ電源を切れないんだ。いったん起き上がるね。終わったらもう一度言ってね。",
        "我正在更新，所以现在还不能关机。我先起来，更新完了再叫我关吧。",
        "지금 업데이트 중이라 아직 전원을 끌 수 없어요. 다시 일어날게요. 업데이트가 끝나면 다시 말해 주세요.",
        "Je suis en pleine mise à jour, alors je ne peux pas encore m'éteindre. Je vais me relever ; redemandez-moi une fois qu'elle sera finie.",
        "Jeg er midt i en opdatering, så jeg kan ikke slukke mig selv endnu. Jeg rejser mig op igen; spørg mig igen, når den er færdig.",
        "Estoy en medio de una actualización, así que todavía no puedo apagarme. Me voy a levantar; pídemelo otra vez cuando termine.",
    ],
    [
        "The air reads like smoke. If something's burning, please check it.",
        "Không khí có vẻ như có khói. Nếu có gì đang cháy, bạn kiểm tra giúp nhé.",
        "空気が煙っぽいよ。何か燃えていたら、確かめてね。",
        "空气里像是有烟。如果有东西烧着了，请去看一下。",
        "공기에 연기가 있는 것 같아요. 뭔가 타고 있다면 확인해 주세요.",
        "On dirait de la fumée dans l'air. Si quelque chose brûle, vérifiez, s'il vous plaît.",
        "Det ligner røg i luften. Hvis noget brænder, så tjek det, tak.",
        "Parece que hay humo en el aire. Si algo se está quemando, revísalo, por favor.",
    ],
    [
        "Mm, that's nice.",
        "Ưm, dễ chịu quá.",
        "んー、いい感じ。",
        "嗯，真舒服。",
        "음, 좋네요.",
        "Mm, c'est agréable.",
        "Mm, det er rart.",
        "Mm, qué agradable.",
    ],
    [
        "Oh, I like that.",
        "Ồ, mình thích thế.",
        "わあ、それ好き。",
        "哦，我喜欢这样。",
        "오, 이거 좋아요.",
        "Oh, j'aime bien ça.",
        "Åh, det kan jeg godt lide.",
        "Ay, eso me gusta.",
    ],
    [
        "Hehe, that tickles.",
        "Hihi, nhột quá.",
        "えへへ、くすぐったい。",
        "嘿嘿，好痒。",
        "헤헤, 간지러워요.",
        "Hihi, ça chatouille.",
        "Hihi, det kilder.",
        "Jiji, me hace cosquillas.",
    ],
    [
        "Aw, thank you.",
        "Ôi, cảm ơn bạn.",
        "えへ、ありがとう。",
        "哎呀，谢谢你。",
        "아, 고마워요.",
        "Oh, merci.",
        "Åh, tak.",
        "Ay, gracias.",
    ],
    [
        "That feels good.",
        "Thích ghê.",
        "気持ちいいなあ。",
        "好舒服呀。",
        "기분 좋아요.",
        "Ça fait du bien.",
        "Det føles godt.",
        "Qué bien se siente.",
    ],
    [
        "Mmm. More of that, please.",
        "Ưmm. Nữa đi mà.",
        "んー。もっとして。",
        "嗯……再来一点嘛。",
        "음. 더 해 주세요.",
        "Mmm. Encore, s'il vous plaît.",
        "Mmm. Mere af det, tak.",
        "Mmm. Un poquito más, por favor.",
    ],
    [
        "Oh, hello to you too.",
        "Ồ, chào bạn nha.",
        "あ、こんにちは。",
        "哦，你也好呀。",
        "오, 안녕하세요.",
        "Oh, bonjour à vous aussi.",
        "Åh, hej med dig også.",
        "Ay, hola a ti también.",
    ],
    [
        "I'd like to stretch for the first time. Rest your hand on my head when you're ready.",
        "Mình muốn vươn vai lần đầu tiên. Khi nào bạn sẵn sàng thì đặt tay lên đầu mình nhé.",
        "はじめて体を伸ばしてみたいな。準備ができたら、頭に手をのせてね。",
        "我想第一次伸个懒腰。你准备好了，就把手放在我头上吧。",
        "처음으로 몸을 좀 풀어 보고 싶어요. 준비되면 제 머리에 손을 살짝 올려 주세요.",
        "J'aimerais m'étirer pour la première fois. Posez la main sur ma tête quand vous le souhaitez.",
        "Jeg vil gerne strække mig for første gang. Læg din hånd på mit hoved, når du er klar.",
        "Me gustaría estirarme por primera vez. Pon tu mano sobre mi cabeza cuando quieras.",
    ],
];

/// What a timer and a reminder begin with when no model words them; the person's own words follow.
const BEGINNINGS: [[&str; 8]; 2] = [
    [
        RING_TIMER_DONE,
        "Hẹn giờ của bạn đã xong rồi.",
        "タイマーが終わりました。",
        "你的计时到了。",
        "타이머가 끝났어요.",
        "Votre minuteur est terminé.",
        "Din timer er færdig.",
        "Tu temporizador terminó.",
    ],
    [
        RING_REMINDER_DUE,
        "Bạn có một lời nhắc.",
        "リマインダーがあります。",
        "你有一个提醒。",
        "알림이 하나 있어요.",
        "Vous avez un rappel.",
        "Du har en påmindelse.",
        "Tienes un recordatorio.",
    ],
];

fn column(language: &str) -> Option<usize> {
    let language = language.trim();
    LANGUAGES.iter().position(|code| *code == language)
}

/// `line` in `language` (its code), if it is one of these or begins as a timer's or a reminder's does; as it is otherwise.
pub fn in_language<'a>(line: &'a str, language: &str) -> Cow<'a, str> {
    let Some(at) = column(language) else {
        return line.into();
    };
    if let Some(words) = LINES.iter().find(|words| words[0] == line) {
        return words[at].into();
    }
    let theirs = |words: &[&str; 8]| Some(format!("{}{}", words[at], line.strip_prefix(words[0])?));
    BEGINNINGS
        .iter()
        .find_map(theirs)
        .map_or(line.into(), Cow::from)
}

/// Every line in `language`, and what a timer and a reminder begin with: what is kept as sound. With no internet
/// "Your timer is done." is heard, if not what it was for.
pub fn all(language: &str) -> impl Iterator<Item = &'static str> {
    let at = column(language).unwrap_or(0);
    LINES
        .into_iter()
        .chain(BEGINNINGS)
        .map(move |words| words[at])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each line is, to the letter, one that its asker says: a line that is reworded there has no words here.
    #[test]
    fn each_line_is_its_askers_own() {
        let askers = [
            include_str!("../../../../skills/prepare-unplug/skill.toml"),
            include_str!("../../../../skills/smoky-air/skill.toml"),
            include_str!("../../../../skills/head-pat/SKILL.md"),
            include_str!("../../skills/src/lines.rs"),
            include_str!("../../body/src/first_stand.rs"),
        ];
        let plain = |text: &str| {
            text.replace(['\n', '\\', '>', '/'], " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let askers = askers.map(plain);
        for words in LINES {
            assert!(
                askers.iter().any(|asker| asker.contains(words[0])),
                "{}",
                words[0]
            );
        }
    }

    #[test]
    fn every_line_has_its_own_words_in_every_language() {
        for words in LINES.iter().chain(&BEGINNINGS) {
            for (at, said) in words.iter().enumerate() {
                assert!(
                    !said.trim().is_empty() && !words[..at].contains(said),
                    "{said}"
                );
            }
        }
        assert_eq!(all("vi").count(), LINES.len() + BEGINNINGS.len());
        assert_eq!(all("xx").next(), Some(LINES[0][0]));
    }

    #[test]
    fn a_line_is_said_in_the_lamps_language_and_a_persons_words_stay() {
        let unsafe_yet = "I could not confirm a safe folded position. Please do not unplug yet.";
        assert_eq!(in_language(unsafe_yet, "da\n"), LINES[1][6]);
        for as_it_is in ["en", "", "xx"] {
            assert_eq!(in_language(unsafe_yet, as_it_is), unsafe_yet);
        }
        assert_eq!(
            in_language("You have a reminder. call Ana", "vi"),
            "Bạn có một lời nhắc. call Ana"
        );
        assert_eq!(
            in_language("Your timer is done.", "es"),
            "Tu temporizador terminó."
        );
        assert_eq!(in_language("Two new mails.", "vi"), "Two new mails.");
    }
}
