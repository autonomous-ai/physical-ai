# Trạng thái thế giới (`pai-world`, `world/state`)

Bước 2 của vòng lặp lõi (#9152, #9154): các giác quan của đèn được gộp thành
một ảnh chụp duy nhất của khoảnh khắc hiện tại để các phần khác đọc, thay vì
mỗi phần tự ghép lại căn phòng. pai-world không quyết định gì và không làm
cử động gì. Unit sản phẩm khởi động nó sau khi thiết lập.

```
 humans/faces/tracked ─┐
 humans/familiar ──────┤
 room/presence ────────┤
 name/heard ───────────┤
 hearing/line, call/verdict, voice/state, voice/line, voice/said, voice/playout
 gate/muted, gate/senses ───► pai-world ──► world/state  (khi thay đổi, và mỗi giây một lần)
 tasks/status ─────────┤                         │
 schedule/due ─────────┤                         ├─► Policy (bước 3, công tắc riêng)
 humans/gestures ──────┤                         │
 ears/sudden ──────────┤                         │
 ears/classes ─────────┘                         └─► "điều tôi biết lúc này" của giọng nói (công tắc riêng)
```

## Nội dung

`world/state` là một `WorldState` (`crates/msgs/src/world.rs`), giữ làm giá
trị mới nhất của topic, được phát ngay khi khoảnh khắc thay đổi và mỗi giây
một lần, mỗi giá trị có hiệu lực 3 giây.

| Trường | Ý nghĩa | Nguồn |
|---|---|---|
| `people_in_view` | Số khuôn mặt đang trong tầm nhìn | `humans/faces/tracked`, mới trong 5 giây |
| `known_in_view` | Trong số đó, người mà mắt nhận ra, chỉ là số đếm: 0 hoặc 1, không bao giờ là ai, và không bao giờ nhiều hơn số khuôn mặt trong tầm nhìn. Một danh sách khuôn mặt không có ai sẽ xoá sự nhận ra đó: khuôn mặt tiếp theo chỉ được tính khi mắt nhận ra họ | `humans/familiar`, mới trong 5 giây |
| `facing_lamp` | Số khuôn mặt nhìn vào đèn: theo mắt của họ khi mắt đã được đọc, nếu không thì theo hướng đầu | trường `looking` của khuôn mặt, nếu không có thì `facing` |
| `someone_talking` | Một câu của người được nghe trong 2 giây gần nhất, hoặc điểm tiếng nói của tai từ 0,6 trở lên trong một khoảng nghe không có giọng của chính đèn | `hearing/line`, `ears/classes` |
| `talking_to` | `lamp` khi câu mới nhất có người nói thành tiếng là dành cho đèn; `each_other` khi câu đó không dành cho đèn và có từ hai người trong tầm nhìn; `unknown` trong các trường hợp còn lại, và 30 giây sau khi câu được phán quyết. Câu gõ và câu của máy tính không cho biết gì về căn phòng | `hearing/line`, và `call/verdict` đã chốt của nó |
| `voices_recent` | 0 khi không có câu nào được nói thành tiếng trong 60 giây, 1 khi có | `hearing/line` |
| `lamp_last_spoke_ms_ago` | Lời mới nhất của đèn kết thúc cách đây bao lâu; 0 khi giọng nói báo đang nói (trạng thái được phát trong 3 giây). Vắng mặt cho đến khi đèn đã nói | `voice/playout`, `voice/state` rời `speaking`, `voice/line` của một câu trả lời |
| `lamp_last_spoke_kind` | `answer` (trả lời một yêu cầu), `reminder` (một câu không có yêu cầu, trong 60 giây sau một lời nhắc đến hạn), `greeting` (không còn từ khi lời chào của giọng nói trên `voice/arrival` bị bỏ, #2825: không chương trình nào gửi `voice/arrival`, và pai-world không còn đọc nó, 21/12/2026), `other` | `voice/line`, `schedule/due` |
| `conversation_open` | Một lượt đang diễn ra (đang nghe, đang nghĩ hoặc đang nói, theo trạng thái giọng nói phát trong 3 giây), cửa sổ đang mở, hoặc một lời gọi được cho qua trong 15 giây mang theo của nó | `voice/state`, `name/heard` |
| `window_left_ms` | Phần còn lại của cửa sổ 20 giây của giọng nói sau lời mới nhất của đèn, đúng như pai-voice chạy nó với `PAI_SIMPLE_CALL`: sau câu trả lời và sau cả lời nhắc của chính đèn (chủ sản phẩm, #9133). 20.000 khi đèn đang nói, 0 khi đã đóng. Giọng nói mất đi hoặc khởi động lại thì cửa sổ của nó mất theo | như `lamp_last_spoke_ms_ago` |
| `tasks_running` | Số tác vụ agent đang làm, đang khởi động hoặc đang cài đặt | `tasks/status` |
| `privacy` | Nút trượt micro: `open`, `closed`, hoặc `unknown` khi không đọc được trong giây vừa qua hoặc đọc bị lỗi. Chỉ tính lần đọc mà chính bộ đọc của giọng nói chấp nhận (`MicrophonePrivacy::from_message` theo đồng hồ của lần khởi động này): một lease (thời hạn hiệu lực) không hợp lệ, của lần khởi động khác, hoặc có tin và lease không khớp nhau đều bị từ chối. Không bao giờ đoán là mở | `voice/privacy` |
| `muted` | Chế độ tắt tiếng của chính giọng nói, tách biệt với nút trượt, theo giá trị được phát trong 3 giây của nó; không được phát thì không tính là tắt tiếng | `voice/mute` |
| `quiet_hours` | Trong giờ yên lặng chủ đèn đặt trong app (mặc định tắt: không bao giờ), theo múi giờ của đèn | `pai_local_time::quiet_hours`, `--zone system` |
| `room` | `busy` khi 3 câu không dành cho đèn rơi trong 60 giây (2 câu nếu phòng đang được biết là yên), cho tới 60 giây sau câu cuối trong số đó, hoặc sau câu đầu tiên dành cho đèn kể từ đó. Rồi `quiet`, và cũng `quiet` sau 5 phút không có câu nào như vậy. Trước đó là `unknown`. Một câu nói chồng lên lời của đèn chỉ kéo dài cuộc nói chuyện của phòng đang bận, không tạo ra nó | hai topic trên |
| `at_ms`, `seq` | Thời điểm tạo ảnh chụp (đồng hồ đơn điệu của đèn, ms) và số thứ tự kể từ khi pai-world khởi động | |

## Khi một giác quan ngừng

Mỗi trạng thái chỉ đáng tin trong chừng mực topic của nó cam kết (#9161):

- `voice/state` được phát mỗi lần thay đổi và mỗi giây một lần: trạng thái
  không được phát lại trong 3 giây thì coi như không biết. Giọng nói được báo
  lần cuối là đang nói thì đã nói đến lúc đó, nên cửa sổ đếm ngược từ đó và
  `lamp_last_spoke_ms_ago` tăng dần.
- Khi bus báo nguồn phát `voice/state` đã mất (`SourceGone`), hoặc trạng thái
  đầu tiên của một nguồn phát mới cho thấy giọng nói đã khởi động lại, cửa sổ
  mất theo giọng nói: giọng nói khởi động lại không giữ cửa sổ nào, chỉ lời
  của chính nó mới mở cửa sổ.
- `room` do chính `pai-world` phán đoán (`talk.rs`) và không lưu vào file: sau khi khởi động
  nó là `unknown` cho tới khi có người nói chuyện với nhau, hoặc đã qua 5 phút không có chuyện đó.
- `room/presence` và `voice/mute` có hiệu lực 3 giây, khuôn mặt và sự nhận ra
  5 giây: cũ hơn thì coi như không biết.
- `tasks/status` giữ giá trị cuối cùng: nó được phát khi thay đổi.

## Những gì nó không bao giờ nói

`world/state` chỉ có số đếm và trạng thái, trừ `happened`, nơi có những gì đã được nói (Brain v3, bên dưới). Lời của một câu được nghe hoặc được nói chỉ được
đọc để lấy thời điểm và số yêu cầu rồi bỏ đi; không trường nào của
`WorldState` là văn bản, nên không thể có lời nói, tên, mã khuôn mặt hay hình
ảnh trong đó. Một bài kiểm tra đưa các từ canary qua mọi đầu vào và xác nhận
không từ nào đến được ảnh chụp (`crates/world/src/tests.rs`).

## Brain v3: phần thêm (chỉ trên first/brain-v3)

Trên nhánh Brain v3 (`docs/brain-v3-contract.md`), `world/state` thêm các trường sau, sau các trường ở trên. Trường nào chưa biết thì bị bỏ ra, nên chương trình đọc `WorldState` hiện nay vẫn đọc tin như cũ. Các kiểu là của `pai_msgs` (`WorldView`, `crates/msgs/src/brain_world.rs`).

| Trường | Ý nghĩa | Từ |
|---|---|---|
| `here` | `{someone, since_us, nobody_since_us}`: có người ở đèn hay không, và từ lúc nào. Được giữ thêm 60 s sau 20 s mà chính presence đã giữ (`STAY_US`): mất khuôn mặt khi người đó cúi xuống hoặc khi đầu đèn quay đi không phải là rời đi, và `since_us` vẫn là lúc họ đến. Một lần chạm, một bàn tay hoặc tiếng gọi tên đèn tính lại 60 s từ đầu. `nobody_since_us`, khi có người ở đó, là dấu hiệu cuối cùng của bất kỳ ai trước khi họ đến: của người đã rời đi, hoặc một bàn tay hay tiếng gọi tên sau đó (contract 0.271); vắng mặt khi không biết: chưa ai rời đi từ lúc `pai-world` chạy, hoặc mắt đã ngừng nhìn trong khoảng đó. Bị bỏ ra khi presence không được gửi trong 3 s | `room/presence` |
| `turn` | `{state, since_us}`: câu người đó đang nói đang ở đâu (`speaking`, `pausing`, `resumed`), được gửi trong 0,5 s. Bị bỏ ra khi không có câu nào đang mở | `hearing/turn` |
| `self.doing[]` | `{who, what, since_us, asked_by}`: giọng nói đang `listening`, `thinking` hoặc `speaking`; màn diễn của thư viện đang chạy, bằng tên của nó, từ phần đầu tiên tới khi kết thúc, có `asked_by` khi một người yêu cầu (contract 0.227); và khi không có màn nào, cử chỉ thân đèn đang làm theo một yêu cầu. Một động tác bị cắt ngang là đã xong khi `robot/outcome` của chính thân đèn nói vậy: `body/gesture` chỉ nói `dropped`, giống như với một yêu cầu chưa bao giờ bắt đầu | `voice/state`, `act/progress`, `body/gesture`, `robot/outcome` |
| `self.passed[]` | 8 yêu cầu mới nhất chưa bao giờ bắt đầu (`dropped`), cũ nhất trước, cùng dạng như `self.last[]` (contract 0.115). Để riêng, nên dù bao nhiêu yêu cầu bị bỏ qua, không yêu cầu nào chiếm chỗ của việc đèn đã làm | `act/progress`; `robot/outcome` cho một lần chạy skill, công việc và công cụ của app (contract 0.229) |
| `self.last[]` | 8 kết quả mới nhất của các việc đã bắt đầu, cũ nhất trước: `{ask, cause, act, outcome, why, by, by_ask}`; `by` và `by_ask` cho biết ai đã cắt ngang hoặc đến trước nó, và bằng yêu cầu nào, khi kết quả của nó có nói (contract 0.115). Một act của thư viện là một mục, theo kết quả của chính nó: những gì script của nó yêu cầu, có `cause` là id của act, không có ở đây, không có trong `self.passed[]`, `happened` và các sự kiện `outcome` (contract 0.197). Một skill có thể kiểm tra việc nó còn nợ đã được nói chưa, bằng trạng thái được lưu lẫn bằng sự kiện (contract 0.1) | `act/progress`; `robot/outcome` cho một lần chạy skill, công việc và công cụ của app (contract 0.229); `act/turns` |
| `self.posture` | `{stand, share, since_us, asked, by_hand}`, khi được gửi trong 3 s: `since_us` là lúc tư thế đứng thành như hiện tại (đồng hồ monotonic của máy), `asked` là mức đứng một người đã yêu cầu (`{share, at_unix_ms}`) hoặc null, `by_hand` là một bàn tay đã để nó ở chỗ hiện tại (hợp đồng 0.82) | `body/posture` |
| `self.hand` | `{pushed, since_us}`: có bàn tay đang đẩy thân đèn hay không, và trạng thái đó bắt đầu từ lúc nào theo đồng hồ này (contract 0.10). Chỉ nhận từ body; là null khi body im lặng quá 1 s | `body/hand` |
| `self.light` | `{on, colour, level, pattern, whose, skill, ask, since_us, drawn}` (contract 0.115), khi được báo trong vòng 3 s: ánh sáng đèn hiện khi nghỉ. `whose` là `person` (ánh sáng của chính người dùng), `lamp` (của chính đèn, xin qua `pai-act`), `mood`, `skill` (`skill` nói tên), `computer`, `app` hay `part`, đọc từ tên bên xin ở đây và không ở nơi nào khác. `ask` là id của yêu cầu sinh ra nó, nếu có. `since_us` là lúc nó thành ánh sáng này của bên xin này, hoặc lúc người dùng xin ánh sáng của mình (đồng hồ monotonic của máy); vắng mặt với ánh sáng của họ được giữ từ trước khi đèn khởi động. `drawn` là vòng đèn có đang hiện nó hay không: `false` khi khuôn mặt của lượt nói hay đèn mute đang che nó, chậm tối đa 3 s, vì khi đó vòng đèn không báo gì | `light/show`, chỉ từ `pai-light`; `light/drawn`; `light/state` cho ánh sáng giữ từ trước |
| `self.timers` | `{items[], more}`: các hẹn giờ và lời nhắc sắp tới, cái gần nhất trước, mỗi cái kèm `id`, là của ai và khi nào đến hạn (contract 0.189), khi được gửi trong 3 s. Rỗng khi chưa đặt cái nào. Nó ở lại trên đèn, không skill nào được đọc | `schedule/next` |
| `self.tasks` | `[{id, status, waits_for, line_us, cause, person, goal, note}]`: các việc đã bắt đầu từ khi đèn khởi động, còn chạy hay đã xong, mỗi việc đang ra sao, ai đã nhờ, nhờ để làm gì, và lời cuối của chính việc đó (contract 0.184), theo lần `pai-tasks` nói gần nhất. Null khi chưa có, rỗng khi không có việc nào. Nó ở lại trên đèn, không skill nào được đọc, và phần trò chuyện chưa được cho biết | `tasks/progress` |
| `self.meeting` | `{began_ms, ended_ms, seen_ms, face_ms, petted_ms, called_ms, updating}`: những gì một chiếc đèn mới đã gặp kể từ khi cài đặt, mỗi mục là lúc điều đó xảy ra (contract 0.212). Được kể cho đến khi đủ cả bốn và không còn chờ bản cập nhật đầu tiên, sau đó thì bỏ đi; không bao giờ có trên đèn đã cài đặt từ trước | `setup/meeting` |
| `self.mood` | Điều đèn đang cảm thấy, do `pai-expression` giữ (hợp đồng 0.175): `{energy, warmth, breath: {phase, pace, at_us}, felt}`, trong 2,5 s sau lần báo cuối. `felt` chỉ có khi cảm xúc còn kéo dài. Nó không rời khỏi đèn, và một skill chỉ nhận được khi có đồng ý face-expressions (`Mood::for_skills`) | `expression/state` |
| `self.health` | Một mã ngắn: `ok`, hoặc mức và bộ phận tệ nhất (`warn:body`). Không bao giờ lấy chữ của thông báo. Được gửi trong 15 s | `robot/health` |
| `self.waiting[]` | `{kind, since_us}`: mỗi impulse đang giữ, gồm loại và skill (`owed:reminders`), khi `skills/impulses` còn được làm mới (3 s); và `answer` khi giọng nói đang nghĩ | `skills/impulses`, `voice/state` |
| `people[]` | Mọi người có khuôn mặt cho thấy đúng là có người, theo ngưỡng của chính mắt đèn: chắc 0,70, hoặc cao một phần mười khung hình, trong ít nhất một lần nhìn (hợp đồng 0.247, cùng ngưỡng với `room/presence`). Tối đa 4 người, người gần nhất (khuôn mặt cao nhất) trước: `{track, ids, face, person, known, familiar, near, facing, speaking, here_s, away_s}`. `ids` (contract 0.139) là các id tạm mà mắt đã đặt cho khuôn mặt của họ, mới nhất ở cuối, trong 16 khuôn mặt gần nhất được giữ: bên đọc có một id, như `face` của `hearing/line`, tìm được đó là ai, dù lúc ấy họ đứng ở đâu; id không có trong danh sách nào là khuôn mặt không còn được giữ, chứ không có nghĩa là của người khác. `person` (contract 0.159) là id của bộ nhớ cho người đó, `p-…`, khi mắt biết khuôn mặt này là của ai; `pai-world` hỏi mắt qua `eyes/known` và không nhận tên nào. Không có `person` nghĩa là chưa biết là ai, không bao giờ là đoán. `person` chỉ theo lời của mắt: một khuôn mặt chỉ vào thế chỗ khuôn mặt vừa mất thì có `track` của nó mà không có `person` của nó, cho đến khi mắt biết chính khuôn mặt này. Mục `heard` của `happened` cũng có `person`: ai đã nói câu đó, theo `face` của chính câu đó; câu không có khuôn mặt thì không có. Mọi người mà mắt biết đều có `person`, tối đa bốn khuôn mặt ở gần, khi NPU đọc dấu khuôn mặt; chỉ người gần nhất được giữ khi quay đi. Trường này ở lại trên đèn: không skill nào nhận được và không mô hình nào được cho biết. `track` là id tạm của mắt cho khuôn mặt, đổi thành mã, giữ nguyên khi mắt báo một track mới nối tiếp nó, kể cả khi vài khung hình ở giữa không thấy khuôn mặt, và khi một khuôn mặt bị mất rồi lại thấy trong 60 s của cùng một lần ở lại: khuôn mặt mới duy nhất trong tầm nhìn được coi là người vừa mất sau cùng, dù ở một mình hay có người khác bên cạnh. Hai khuôn mặt mới cùng lúc, hoặc hai khuôn mặt mất trong cùng một lần nhìn, đều là mới, vì có thể là của bất kỳ ai trong hai. Lời của mắt sửa lại điều đó: khi mắt biết đó là người khác với người vừa mất, khuôn mặt được báo là chính nó, từ lúc nó đến; khi chính khuôn mặt vừa mất trở lại bên cạnh nó thì cũng vậy: hai khuôn mặt trong một lần nhìn là hai người, không bao giờ chung một `track`. Người mà mắt nhận ra lại (`person`) có lại đúng `track` họ có trước đó, dù đã đi bao lâu và dù ai đến hay đi trong cùng lần nhìn (hợp đồng 0.243): `here_s` tính tiếp nếu họ vắng chưa đến 60 s, còn lâu hơn thì tính từ lúc họ trở lại. Khi mắt khởi động lại, người đang ngồi một mình vẫn là người đó, chỉ dưới id mới. `known` và `familiar` chỉ thuộc về người gần nhất (mắt nhận ra người ngồi ở đèn). Không trường nào cho biết một người đang làm gì (contract 0.5): xem bên dưới. `near` là khuôn mặt cao ít nhất 0,14 chiều cao ảnh, đúng ngưỡng giọng nói dùng cho người đến ngồi. `speaking` là kết quả mắt đọc miệng; khi miệng không được đánh giá, nó đúng khi đang nghe thấy một người và chỉ có một khuôn mặt trong khung hình. `here_s` tính từ khi khuôn mặt xuất hiện. `away_s` (contract 0.245) là người mà mắt biết đã vắng mặt bao lâu trước lần ở lại này; không có trường này nghĩa là không biết. `face` là chính khuôn mặt của họ, `{n, ids}` (hợp đồng 0.270): một số không bao giờ cấp cho khuôn mặt khác, và các mã tạm khuôn mặt ấy đã có từ khi mắt đèn khởi động. `track` và `ids` có thể chuyển tiếp chỉ theo thời gian cho người đến ngay sau khi mất dấu một người; `face` thì không, nên những gì ghi lại về một người phải theo nó. Mất cùng các khuôn mặt sau 5 s `people[].facing` theo mắt của họ khi mắt đã được đọc (`looking`), nếu không thì theo hướng đầu, như `facing_lamp`. | `humans/faces/tracked`, `humans/familiar`, `voice/heard`, `ears/classes` |
| `hold[]` | `{scope, why}` cho mỗi phạm vi `gate/hold` đang giữ, khi nó còn được làm mới (3 s) | `gate/hold` |
| `touch` | `{kind, ms_ago}`: lần chạm mới nhất, chỉ khi điều khiển chạm đang bật. Nó ở lại dù đã lâu đến đâu (contract 0.115): bức tranh không bao giờ quên một lần chạm, chỉ là nó cũ dần | `controls/touch` |
| `heard` | `{laughed_ms_ago, spoke_ms_ago, called_ms_ago, music_playing_s, music_style_guess_best_first}`. `spoke_ms_ago` (contract 0.90): lần cuối nghe thấy lời của một người cách đây bao lâu, nói với đèn hay không, dù im lặng lâu đến đâu; một câu không có chữ nào (tiếng ồn trong phòng) thì không tính, giọng của chính đèn vọng lại cũng không, và trường này vắng mặt cho đến khi có người nói kể từ lúc `pai-world` chạy. `called_ms_ago` (contract 0.115): tương tự, cho lần cuối đèn nghe thấy tên mình. `laughed_ms_ago`: một tiếng cười trong phòng, giữ 60 s sau tiếng cười cuối. Tiếng cười là điểm laughter trên 0.05 (ngưỡng của skill laugh-glance) trong một khung mà đèn không nói vào: không bao giờ là khung `pai-ears` đánh dấu là tiếng của chính đèn, và khung được đánh dấu không rõ chỉ khi trạng thái giọng nói còn mới và không đang nói, và lời của đèn đã dứt ít nhất 0.5 s trước khung đó. `music_playing_s` (hợp đồng 0.102): nhạc đã phát được bao nhiêu giây tròn, chỉ có khi nhạc đang phát và từ giây thứ mười, nên một tiếng chuông điện thoại không được báo. Nhạc là điểm music trên 0.6 (ngưỡng của skill music-sway) trong cùng những khung đó: tiếng của chính đèn, kể cả bản ghi đèn được nhờ phát, không bao giờ mở đầu nhạc và cũng không kết thúc nhạc trong phòng. Nhạc hết sau 5 s không còn nghe thấy, hoặc khi tai không báo điểm nào trong 3 s (tắt mic, thanh gạt). `music_style_guess_best_first` đi cùng khi tai đã có thứ tự: `classical`, `hip_hop`, `jazz` và `rock`, giống nhất đứng trước. Đây là thứ tự, không phải độ chắc chắn, và nhạc không thuộc loại nào trong bốn loại cũng có thứ tự (sound-events.md). Chỉ là một gợi ý bên cạnh lời nói và khung hình, không bao giờ dùng riêng | `hearing/line`, `ears/classes` |
| `news` | Một dòng ngắn về những gì đã thay đổi trong 30 s vừa qua (contract 0.90), cũ trước mới sau, mỗi loại một lần kèm thời gian đã qua, tối đa 4 thay đổi mới nhất: `someone turned to you 4 s ago, someone laughed just now`. Bằng lời của chính `pai-world`, dựng từ các loại của `world/events`: không bao giờ có chữ nào một người đã nói, không bao giờ có tên. Không có hành động của chính đèn, không có việc bắt đầu nói, ngừng hay dứt lời (`turn` và `spoke_ms_ago` cho biết điều đó), cũng không có sức khoẻ của đèn. Vắng mặt khi không có gì thay đổi | các thay đổi của chính `world/events` |
| `seen` | `{raised_hand_ms_ago, face_ms_ago, face_at}`. `face_ms_ago` (contract 0.115): lần cuối có khuôn mặt trong khung hình cách đây bao lâu, là 0 khi đang có, dù đã lâu đến đâu; vắng mặt cho đến khi thấy một khuôn mặt kể từ lúc `pai-world` chạy. `face_at{x, y}`: chỗ cuối cùng của khuôn mặt gần nhất trong khung hình, từ 0 đến 1 tính từ góc trên bên trái, khi không còn ai trong khung hình, để đèn biết họ đi về phía nào. `raised_hand_ms_ago`: một bàn tay giơ lên với đèn của người ở gần, giữ 60 s sau lần cuối mắt báo. Mắt báo một lần, khi tay đã giữ khoảng 1,25 s, và không báo lại khi vẫn đang theo tay đó, nên một bàn tay còn giơ cũng cũ dần. Chỉ có tuổi của nó: vị trí bàn tay và độ chắc chắn của mắt bị bỏ đi. Chỉ có trên đèn có model bàn tay (eyes.md, "Gestures") | `humans/gestures`, `humans/faces/tracked` |
| `watching_s` | `pai-world` đã quan sát được bao nhiêu giây (contract 0.115). Một khoảng thời gian vắng mặt nghĩa là việc đó chưa xảy ra trong chừng ấy giây: ngay sau khi khởi động thì đó không phải là "chưa bao giờ" | lúc nó khởi động |
| `zone` | Múi giờ nơi đặt đèn (`Asia/Ho_Chi_Minh`), khi đã có người chọn (contract 0.190). Trước đó thì vắng mặt, vì múi giờ có sẵn trong bản cài không cho biết đèn đang ở đâu | `setup/zone` |
| `air` | `{feel, co2_ppm}`, khi được gửi trong 15 s | `air/state` |

`world/state` vẫn được gửi ngay khi có thay đổi và mỗi giây một lần, và kèm mỗi sự kiện. Từ contract 0.149, không thay đổi nào phải chờ: pai-world ngủ cho đến khi có tin trên một topic nó đọc, và khi không có tin thì chỉ nhìn lại theo nhịp bus yêu cầu ở người đọc (`Bus::looks_every`, 200 ms); đó cũng là lúc những gì hết hạn chỉ vì thời gian trôi được báo. Khi có tin, nó chỉ đọc những topic đang có tin chờ (`pai_bus::ready_or`); còn mọi topic thì được nhìn lại theo đúng nhịp `looks_every` ấy. Riêng `touch.ms_ago`, các thời gian trong `heard` và `seen`, `news` `here_s` của một người, thay đổi thì không tính là thay đổi, còn mỗi lần mắt nhìn thì có (điều `news` kể đến cùng sự kiện của nó). Mỗi bản được kiểm bằng `WorldView::check` trước khi gửi.

**Việc một người đang làm gì** (contract 0.5, quyết định của người phụ trách vision trên #10529). pai-world là chương trình mới duy nhất đọc `humans/doing_now`, được ghi tên kèm lý do trong bộ kiểm `crates/msgs/tests/doing_now_stays_home.rs`. Nó cũng đọc `consent/state`, chỉ nhận từ `pai-setup-settings.service` (`ConsentState::WRITERS`).
- **Không có gì của nó trong `world/state` hay `world/events`.** Kết quả đọc chỉ được nhận khi sự đồng ý seen-activity của chủ đèn còn hiệu lực (được nói là yes trong vòng 3 s), và kéo dài tối đa 15 s. Khi sự đồng ý hết hiệu lực (một lần no, hoặc không có tin trong 3 s), kết quả đọc bị bỏ ngay, và một lần yes sau đó không mang nó trở lại.
- **Loại hoạt động đi trên `world/doing`** (`pai_msgs::WorldDoing`), được giữ lại, chỉ cho `pai-mind`: `{track, kind, sure, since_s}`. `track` là của khuôn mặt gần nhất, `kind` là loại mắt đọc dưới dạng mã, `sure` từ 0 đến 1, và `since_s` là thời gian loại đó đã kéo dài. Nó được gửi ngay khi có thay đổi và mỗi giây khi còn hiệu lực, và bị xoá ngay (`kind` `none`, không có track) khi kết quả đọc hết hạn hoặc sự đồng ý hết hiệu lực. Nó ở lại trên đèn (`STAYS_ON_THE_LAMP`), và không skill nào đọc nó (`NEVER_READ` của pai-skills).

**Những gì các chương trình hành động cần: `signals`** (`pai_msgs::WorldSignals`, contract 0.149; `signals.rs`), để chúng chỉ đọc `world/state` mà không đọc riêng giác quan nào. pai-world chuyển tiếp đúng như đã nhận, không tự suy ra gì. Điều mà nơi gửi không còn nói nữa thì được bỏ ra, theo thời hạn trong contract của chính nơi gửi.

| `signals.` | Là gì | Từ |
|---|---|---|
| `faces` | `{at_us, age_ms, faces[]}`: lần nhìn mới nhất của mắt, đúng như mắt đã nói, cả khi không có ai, trừ các khuôn mặt không cho thấy có người theo ngưỡng của chính mắt đèn (hợp đồng 0.247) | `humans/faces/tracked` |
| `body` | `{at_us, score, keypoints}`: cơ thể chắc chắn nhất trong khung hình. Nó không nói là ai: mắt không ghép cơ thể với khuôn mặt | `humans/bodies/tracked` |
| `turn` | câu đang được nói, và câu mới nhất khi đã xong, cho đến khi giọng nói mất hoặc khởi động lại: id, trạng thái và, lúc kết thúc, có lời hay không | `hearing/turn` |
| `line` | câu đang được nói, kèm các lời đã nghe được đến lúc đó, để tâm trí bắt đầu suy nghĩ sớm (contract 0.158). Mất đi khi câu có lời cuối cùng: lời đó nằm trong `happened`, và chỉ lời đó mới tính | `hearing/line`, chưa phải bản cuối |
| `name` | `{began_us, at_us, sure}`: tên của đèn, từ dấu hiệu đầu tiên. `sure` khi đúng là tên; một lần nghe nhầm thì vẫn chưa chắc | `name/rising`, `name/heard` |
| `nearly_name` | `{began_us, at_us}`: một âm giống tên của đèn, từ dấu hiệu đầu tiên, dù sau đó nó là gì (contract 0.259). Không bao giờ là lời gọi | `name/nearing` |
| `verdict` | kết luận mới nhất về một câu, cả kết luận sớm | `call/verdict`, chỉ từ `pai-mind` |
| `stop` | `{id, by, said_us, at_us}`: lệnh dừng mới nhất, `said` hoặc `touch`. Nó dừng những gì được yêu cầu trước `said_us`, không dừng gì được yêu cầu sau đó: lúc bắt đầu nhấn, hoặc, với lệnh nói, lúc câu nói kết thúc, hay lúc nghe thấy từ đó nếu câu chưa kết thúc; không bao giờ là lúc câu nói bắt đầu. Làm gì với nó là việc của `pai-gate`, mỗi `id` chỉ nhận một lần | `call/verdict`, `controls/state` |
| `stop_heard` | `{at_us, score, ago_ms, word}`: lần nghe mới nhất của mô hình dừng | `stop/heard`, chỉ từ `pai-stop` |
| `slide` | `open`, `closed`, `fault` (có nối dây nhưng không đọc được) hoặc `not_wired`; vắng mặt khi phần điều khiển không nói gì | `controls/state` |
| `touch`, `press` | lần chạm và lần nhấn mới nhất, đúng như đã nói | `controls/touch`, `controls/gesture` |
| `held` | `[{source, name, contact_id, began_us}]`: tay đang đặt ở đâu trên đèn | `controls/touch_state` |
| `sudden`, `due` | âm thanh đột ngột mới nhất; lời nhắc đã đến hạn | `ears/sudden`, `schedule/due` |
| `mute` | ai đã tắt tiếng giọng nói, và vì sao | `voice/mute` |
| `camera` | camera có được mở lúc này không: false trừ khi giọng nói cho phép | `voice/camera_permit`, chỉ từ `pai-voice` |
| `own_light` | ánh sáng do người đặt, cả khi vòng đèn đang thuộc về một cảm xúc hay một kỹ năng | `light/command` |
| `sits_since_us` | thân đèn đã nghỉ ở tư thế hiện tại từ lúc nào; vắng mặt khi nó đang gập, đang chuyển động hoặc bị giữ | `body/now` |
| `desk` | `{state, since_us, sitting_since_us}`: khuôn mặt của người ngồi trước đèn cho thấy gì (`leaning_in`, `head_down`, `at_desk`, `away`) và từ lúc nào; và họ đã ngồi đó từ lúc nào, bỏ qua lần nhìn đi dưới 2 phút, không có khi không ai ngồi (contract 0.170). Mắt đếm lại từ đầu khi một người khác ngồi xuống | `room/activity` |
| `stood_up` | có người đứng dậy và rời đi: họ đã ngồi bao lâu, và đi ra phía nào của khung hình; trong 5 s | `room/stood_up` |
| `pat` | `{contact_id, began_us, resting}`: một bàn tay đang vuốt đầu đèn; vắng mặt khi tay đã rời ra | `controls/pet` |
| `mind` | `{at_us, thinking, why, since_us, attends, aware, saw, felt, withheld}`: bộ não có nghĩ được không và đang chú ý đến gì, vừa nhận thấy gì (0.162; mất khi có lệnh quên), chuyển tiếp đúng như nó đã nói (contract 0.152), theo đồng hồ của nó. Khi nó im lặng 3 s thì `why` là `gone`, cả khi nó chưa nói lần nào từ lúc pai-world chạy. Chỉ vắng mặt trong 3 s đầu của pai-world, cho đến khi bộ não nói: chưa biết | `mind/state` |
| `talk` | `{line, since_us, said, withheld}`: câu của người mà đèn đang trả lời, từ khi nào, và câu trả lời tới lúc này (contract 0.162): câu mà phần nói báo là đang trả lời, nếu không thì câu mà `voice/now` nêu, mỗi bên trong 3 s của nó. `said` lấy từ `talk/state` khi cùng một câu, nếu không thì rỗng, và rỗng khi bộ nhớ đã quên điều gì từ lúc bắt đầu. Mỗi chữ mới là một khoảnh khắc mới | `voice/now`, `talk/state` |
| `looking` | `[{line, since_us}]`: các câu mà đèn đang tra trên web, và từ khi nào (contract 0.315), từ lúc bắt đầu tra cho đến khi phần nói đã kể điều tìm được hoặc đã bỏ, kể cả khi đèn không trả lời ai. Không có lời nào | `talk/state` |
| `in_need_us` | Có người ở đây đang cần giúp: lần cuối họ nói những lời có thể nghĩa là họ muốn làm hại mình (contract 0.339), trong nửa giờ kể từ đó và chừng nào phần nói còn báo và còn sống (3 s); nếu không thì vắng mặt. Thân đèn giữ yên theo đó, và dòng suy nghĩ được cho biết | `talk/state` |

`signals`, `happened` và `memory` ở lại trên đèn, và `pai-skills` bỏ chúng khỏi `world/state` trước khi một skill nhìn thấy. Không mô hình nào được kể toàn bộ `signals`: bộ não nêu tên từng trường mà nó dùng. Một tin không bao giờ dài hơn mức bus nhận: các mục cũ nhất của `happened` bị bỏ trước.

**Điều gì đã xảy ra, kèm lời nói: `happened`** (`pai_msgs::WorldHappened`, contract 0.149; `happened.rs`). Một danh sách trong `world/state`, để không bên nào phải tự ghép khoảnh khắc từ các topic riêng của giác quan. Mỗi mục là một câu nghe được (`heard`), kết luận của `pai-mind` về câu đó (`judged`), điều đèn đã nói (`said`), kết quả của một hành động (`outcome`), hoặc một thay đổi trong phòng như trên `world/events`. Mục nào nói về khuôn mặt của ai thì có `face{n, away_s}` (hợp đồng 0.284), viết một lần: `n` là số của chính khuôn mặt đó, như `people[].face.n`, vì `ref` có thể là id đầu tiên của một người nay đã có id khác; `away_s`, đi với `known`, là họ đã vắng bao lâu. `at_us` là lúc nó kết thúc, `since_us` là lúc nó bắt đầu: từ đầu tiên của một câu; với một hành động là lúc nó được yêu cầu. Vì vậy một câu bắt đầu giữa hai thời điểm của một hành động là câu nói chen vào nó. Với lời nói, khoảng thời gian tới âm thanh đầu tiên cũng nằm giữa hai thời điểm đó: câu bắt đầu lúc ấy có trước khi đèn phát ra tiếng, nên không phải là ngắt lời.

- **Mỗi thứ một lần, theo thứ tự, có số.** `n` chỉ tăng, kể cả khi khởi động lại, nên bên đọc chỉ cần giữ số cuối đã lấy. Những gì đọc được trong một lượt được xếp theo thời điểm của chúng. Câu được báo lại chỉ kể một lần, và câu đèn đã nói xong chỉ được kể bằng chính lời của nó.
- **Một câu không bao giờ chờ kết luận về nó,** vì `pai-mind` có thể đang chờ stream đọc chính câu đó.
- **Câu được nói ra sao thì không có ở đây:** `talking`, `talking_over`, `paused` và `faced_line` vẫn ở `world/events`. `heard.faced` cho biết có người quay về phía đèn.
- **Một câu không rõ lời** được ghi rõ: `heard.words_unknown`, khi việc chuyển giọng nói thành chữ bị lỗi ở câu đó (contract 0.165). Không có dấu này mà cũng không có `words` thì đó là một âm thanh không có lời nào.
- **Khi có lệnh quên** (`memory/forgot`, `memory/forgot_one`), mọi lời nói trước đó bị xoá, cả câu trả lời đến sau cho một câu từ trước. Những việc đã làm thì còn.
- **Nó biết đến lệnh quên nào:** `forgot_us` (contract 0.238), là lúc bộ nhớ báo lệnh quên mới nhất, theo thời điểm ghi trong tin đó. Nếu `pai-world` khởi động sau lệnh ấy, đó là lúc nó bắt đầu. Khi đó danh sách không còn gì được nói cho đến thời điểm ấy. Bên nào giữ thứ được làm ra từ danh sách thì giữ thời điểm này bên cạnh.
- **Danh sách ngắn:** 64 mục mới nhất, hoặc 32 KiB lời nói. Nó chỉ nằm trong bộ nhớ: khởi động lại thì không giữ mục nào, và số bắt đầu từ đồng hồ của đèn, lớn hơn mọi số đã cấp.
- **Nó ở lại trên đèn,** không kỹ năng nào đọc được, và không lời nào vào nhật ký hay chẩn đoán. Câu nói về tự làm hại bản thân giữ dấu `care`, và câu trả lời cho nó cũng vậy.

**Điều gì đã thay đổi: `world/events`.** Một topic sự kiện, `{kind, at_us, ref, since_us}`: mỗi khi có gì trong bức tranh thay đổi thì có một sự kiện. `at_us` là lúc nó được báo, còn `since_us` là lúc nó bắt đầu như vậy (contract 0.115): `left` được báo khoảng 80 s sau dấu hiệu cuối cùng của một người (khuôn mặt, giọng nói, lần chạm, tên đèn), và `since_us` là dấu hiệu đó; một thay đổi của khuôn mặt phải giữ một lúc mới được báo, và `since_us` là lúc nó được đọc thấy lần đầu. Mười loại khiến dòng suy nghĩ (`pai-thought`) bước ngay: `arrived`, `left`, `face_came`, `facing`, `touch`, `called`, `laughed`, `faced_line`, `hand_raised` và `sudden_sound` (`WorldEventKind::starts_a_step`, #12464). Các loại còn lại chờ bước kế tiếp, kể cả `task_ended`, vì talker nói tin của task ngay: một câu nghe được kéo theo `talking`, `paused`, `conversation` và lúc chúng kết thúc, và nếu mỗi loại là một bước thì trong căn phòng đông người nói sẽ không còn nhịp nào.

| Về | `kind` | `ref` |
|---|---|---|
| Có người | `arrived`, `left` (không có gì cho thấy ai trong 60 s của `here`) | không có |
| Một khuôn mặt | `face_came`, `face_gone`, `known` (mắt nhận ra họ: từng người, mỗi lần ở lại một lần, contract 0.245), `facing`, `facing_away`, `near`, `moved_back` | track của nó |
| Lời nói | `talking`, `talking_over`, `conversation`, `conversation_over`, `paused`, `called` (đèn nghe thấy tên mình: mỗi lần một sự kiện, cả khi đang trò chuyện) | không có |
| Một câu | `faced_line`: một câu đã xong (`hearing/line`, bản cuối), và có người quay về phía đèn lúc câu được nói, từ 1 s trước khi câu bắt đầu đến khi xong. Mắt của họ cho biết điều đó khi đã được đọc (`looking`), nếu không thì theo hướng đầu (`facing`). Khuôn mặt mà mắt thấy miệng không cử động thì không tính, còn miệng chưa đọc được thì có. Nó không nói câu đó là dành cho đèn: việc đó là của `pai-mind` | id của câu |
| Bàn tay | `touch`; `hand_on`, `hand_off` (một bàn tay bắt đầu đẩy thân đèn, hoặc buông ra, so với lần đọc trong vòng 1 s; sau một quãng im lặng chỉ việc đẩy được báo); `hand_raised` (người ở gần giơ tay lên với đèn, sau ít nhất 3 s không có: giơ cả hai tay là một lần) | không có |
| Căn phòng | `room_quiet`, `room_busy`, `air` (`feel` của nó), `laughed` (một tiếng cười bắt đầu, sau ít nhất 3 s không có tiếng cười), `sudden_sound` (một tiếng động ngắn bật lên khỏi sự yên tĩnh, như tiếng gõ hay đồ rơi, sau ít nhất 3 s không có; từ `ears/sudden`. Không tính tiếng mà tai gọi là dài, như một giọng nói bắt đầu, và không tính khi một cử chỉ của chính đèn đang chạy, vì có thể là tiếng động cơ của nó) | không có |
| Task | `task_began`, `task_ended` | không có |
| Chính đèn | `muted`, `unmuted`, `slide_shut`, `slide_open`, `quiet_hours`, `quiet_hours_over`, `health` | không có |
| Một hành động kết thúc | `outcome` | id của yêu cầu |

- **pai-world không cân nhắc gì.** Nó báo mọi thay đổi nó biết và không bao giờ nói lúc này có phải lúc thích hợp hay không: dòng suy nghĩ đánh giá điều đó. Đến ngày 23/12/2026 `world/state` có trường `open` (`settled`, `busy`, ...) do một quy tắc viết tay ở đây tính ra. Trường đó đã bỏ; `here` và `turn` là các dữ kiện nó che đi.
- **Khuôn mặt khuất khỏi hình được báo mất muộn.** Khi `here` báo có người, một khuôn mặt chỉ có `face_gone` sau 60 s, không phải 2 s, hoặc khi họ rời đi, dù còn ai khác trong khung hình: khuôn mặt tìm lại được trong thời gian đó được coi là của cùng một người, nên cúi xuống bàn rồi ngẩng lên không tạo sự kiện nào.
- **Những gì không phải thay đổi:** một con số trôi dần (tâm trạng, CO2, thời gian), việc chính đèn đang làm (lời của chính nó cũng mở cửa sổ, nhưng `conversation` phải chờ phần của một người: một lời gọi, hoặc một câu của họ), tình trạng lúc pai-world bắt đầu, và một dữ kiện trở nên biết hoặc không biết.
- **Một thoáng chập chờn không phải thay đổi.** Dữ kiện của một khuôn mặt được báo khi đã giữ 0,5 s (báo ngay khi có người vừa đến, vì nó là một phần của việc đó), khuôn mặt mất sau 2 s, không khí và sức khoẻ sau 5 s (`crates/world/src/changes.rs`). Phần còn lại được báo ngay.
- **Trạng thái đi trước.** `world/state` được gửi ngay trước sự kiện của nó, nên chương trình được sự kiện đánh thức sẽ thấy thay đổi trong trạng thái đã lưu, và mất một sự kiện cũng không sao.
- **`outcome` và `task_began` là của chính đèn** (`WorldEventKind::is_the_lamps_own`); `task_ended` là tin mới, vì kết quả của nó đã về. Một suy nghĩ bắt đầu ngay vì chúng có thể lại hành động và không bao giờ dừng, nên nó thuộc về khoảnh khắc sau.

**`robot/outcome` trước khi các actor tự gửi.** pai-world dựng nó từ những gì các actor đang publish hiện nay, không actor nào phải sửa. Kết quả được publish với tên bus `world_outcomes`:

- `body/gesture`: không còn tạo kết quả, vì `pai-body` tự gửi kết quả của mình (#11816) cho mọi cử chỉ và chuyển động, kể cả những cái bị từ chối. `body/gesture` chỉ còn cho biết thân đèn đang làm cử chỉ nào theo một yêu cầu (`self.doing`): `over`, hoặc một lần bỏ đã kết thúc nó sau khi bắt đầu (`ended: ...`), sẽ kết thúc nó. Một yêu cầu thứ hai cho cùng clip bị từ chối thì không làm nó dừng. Các động tác nghỉ của chính thân đèn (`idle`, `tilt_left`, `tilt_right`, `look_up`, `dip`, `settle`), khi `pai-body` báo `did` hoặc `cut` mà không có nguyên nhân, là nhịp sống lúc nghỉ: chúng không vào `self.last` và `world/events`, nếu không chúng sẽ lấp đầy 8 mục cuối trong vòng một phút.
- Giọng nói: một câu trả lời bắt đầu ở mẩu `voice/said` đầu tiên và kết thúc khi có `voice/line` của nó, là `did`, hoặc `cut` nếu câu bị cắt. Yêu cầu có id `voice-<request>`. Chỉ `voice/said` thì không biết được câu có bị cắt hay không. Các câu khác kết thúc khi `voice/state` rời `speaking` hoặc khi câu tiếp theo bắt đầu. Một câu mà `voice/line` có `ask` (một yêu cầu Brain v3 mà giọng nói đã nhận, #11909) không có kết quả ở đây: giọng nói tự báo kết quả của nó, nên câu đó chỉ được đếm một lần. Câu trước nó vẫn kết thúc khi nó bắt đầu. Nó không lấy quyết định nào của mind làm nguyên nhân: kết quả của giọng nói mang nguyên nhân của chính yêu cầu, và `voice/line` không cho biết câu được yêu cầu đó là của ai. Khi giọng nói dừng hoặc khởi động lại, mọi việc nó đang làm thành `failed`, với `voice_gone`. Câu trả lời nào sau 60 s vẫn chưa có `voice/line` thì bị bỏ, không có kết quả, vì không biết nó ra sao.
- `actions/done`: mọi hành động của pai-actions đều cho một kết quả. Cửa của giọng nói và tasks, và cửa thân đèn cho mood hay gaze, chỉ cho kết quả khi từ chối (`dropped`) hoặc lỗi (`failed`): khi đã nhận yêu cầu, topic riêng của chúng sẽ báo kết quả. Thân đèn tự báo cử chỉ và chuyển động của mình, và việc từ chối vì bận. Một move sai định dạng (`bad_request`) không bao giờ đến được bước chọn cử chỉ của thân đèn, nên nó và một lỗi ở cửa thân đèn vẫn được báo ở đây.

Id của một yêu cầu lấy từ thời điểm của tin đã bắt đầu nó (`body-<at_us>`, `voice-line-<at_us>`), nên phát lại một bản ghi sẽ cho đúng các id đó. `cause` của một câu trả lời là id của `mind/decision` cho câu mà nó đáp: `voice/line` của câu trả lời nêu tên câu đó trong `answers` (contract 0.124), và quyết định nêu trong `cause_id` hoặc `also`. Câu của riêng giọng nói (`own`) và câu cố định thì không có. Mọi kết quả khác có `cause` = `null`, vì tin hiện nay không mang nguyên nhân. pai-world nhận `robot/outcome` từ mọi actor khác và bỏ qua tin do chính nó gửi. Khi một actor bắt đầu tự gửi kết quả, phần tương ứng của bộ dựng sẽ bị xoá.

**`hearing/turn` và `hearing/line` là của giọng nói** (`crates/voice/src/hearing.rs`, trên một luồng riêng của `pai-voice`, với tên bus `voice`). Trước đây chúng là bộ chuyển của chương trình này, cho đến khi giọng nói tự gửi (Brain v3, `brain-v3.md`); giờ pai-world chỉ đọc chúng. Giọng nói dựng chúng từ những gì nó vốn đã báo:

- **Lượt nói** lấy từ `voice/activity` (người đó có đang nói trong lượt nghe của giọng nói hay không, được gửi mỗi 100 ms trên mọi đèn). Một câu mở ra khi bắt đầu nói (`speaking`), ngừng khi im (`pausing`) và tiếp tục khi nói lại (`resumed`). Câu kết thúc (`ended`) khi giọng nói chuyển sang nghĩ hoặc nói (`voice/state`; trạng thái nghỉ không kết thúc câu, vì một câu không có dấu hiệu gọi vẫn được báo là nghỉ trong lúc đang nghe), khi lời được nghe trọn (`voice/heard` có `finished`, cho request của câu), khi activity của giọng nói ngừng 1 s, hoặc khi một request mới bắt đầu. Khi câu còn mở, lượt nói được gửi mỗi 100 ms, và một lần nữa khi câu kết thúc. `since_us` là lúc trạng thái đó bắt đầu, còn `request` là số của giọng nói cho câu đó, nhờ đó giọng nói chuyển câu cho `pai-mind` với cùng id.
- **Câu nói** được gửi khi mở ra, chưa phải bản cuối, kèm điều đã gọi nó theo những gì biết lúc đó: tên được nghe trong 5 s trước đó (`name`), hoặc một lần chạm trong 10 s trước đó (`touch`). Câu được gửi lại, vẫn chưa phải bản cuối, ngay khi tên hoặc một lần chạm đến trong lúc câu còn mở, để bên đọc quay sang người gọi ngay. Khi câu kết thúc, nó được gửi bản cuối kèm phán quyết của giọng nói cho request đó (`voice/turn`): `answered` là câu nói với đèn, kèm lý do (tên, chạm, nếu không thì `window`); `held_back`, hoặc không có phán quyết trong 3 s, là câu không nói với đèn. Phán quyết đến trước lời thì chờ lời 0,5 s.
- **Người nói câu** (`who`) là người mà mắt thấy đang nói câu đó, không bao giờ chỉ vì là khuôn mặt duy nhất trong khung hình (theo hợp đồng). Giọng nói đọc các khuôn mặt của mắt (`humans/faces/tracked`) và, theo quy tắc riêng của nó về ai đã nói một câu (`speaking_faces.rs`, một khuôn mặt được đọc là đang nói trong ít nhất một nửa số lần nhìn suốt câu), gán câu đang mở cho khuôn mặt duy nhất được thấy đang nói, đánh số như chương trình này đánh số `people` của `world/state` (gần nhất trước, tối đa bốn). Không có khuôn mặt nào, hoặc hơn một, thì câu không gán cho ai. Một lần gán xuất hiện, đổi chỗ hoặc bị rút lại trong lúc câu còn mở được gửi ngay, chưa phải bản cuối, để `pai-memory` nhớ lại trước lượt; bản cuối giữ lần gán sau cùng. `pai-mind` đọc cùng `who` đó ở đây.
- **Lời đã nói và âm thanh của nó:** mọi câu nghe được khi đèn thức đều được gửi, dù nói với đèn hay không, và bản cuối mang `words` (từ `voice/heard`) và `sound` (dài bao lâu, và chỗ to nhất so với mức yên của phòng theo `ears/level`), cho `pai-thought`. Ở đây không quyết định câu nào được trả lời. Lời của chính đèn bị nghe lại được bỏ ra (`own_echo.rs`), và lời của một câu chưa từng mở thì thành một câu riêng.
- **Tắt tiếng và nút trượt riêng tư dừng nó:** khi `voice/mute` báo đã tắt, hoặc giấy phép của giọng nói (`voice/privacy`) đóng, im 2 s, hay chưa có trên đèn bật tuyến riêng tư, câu đang mở kết thúc, các câu đang chờ được gửi không kèm lời, và không gửi gì thêm cho đến khi micro mở lại. Lời đến muộn của một câu trước lúc tắt tiếng bị bỏ.
- Chương trình này không bao giờ đọc lời. Id của câu là thẻ khởi động của tiến trình này và một số đếm (`<tag>-line-<n>`), nên sau khi khởi động lại sẽ là id mới.
- Tên và lần chạm được đọc từ `name/heard` và `controls/touch` (một lần chạm khi điều khiển chạm đang tắt không tính là gọi).

pai-world đọc `hearing/turn` của giọng nói, và `turn` của world view cho thấy điều đó. Với `hearing/line`, nó chỉ đọc id, câu đã xong chưa, có lời không và có `faced` không, cho `faced_line`. Lời đã nói chỉ đi vào `happened`.

## Chạy

Unit sản phẩm `deploy/product/pai-world.service` chạy
`pai-world --zone system --bus-root /run/pai-bus` dưới người dùng
`pai`, trong `pai-parts.slice` với `Nice=10`, sau dấu hoàn tất thiết lập,
và không có đường dẫn nào được ghi ngoài bus. Muốn ngừng phát, dừng hoặc mask unit.

Nó phát dưới tên `lamp_world` và đọc mọi topic dưới tên `world`, những tên
mà bus chấp nhận (`[a-z][a-z0-9_]{0,31}`; một bài kiểm tra giữ mọi tên nó dùng
theo quy tắc đó, #9161). Mỗi giây một lần nó báo tình trạng trên
`diagnostics` dưới tên phần `world` (pai-health coi một phần im lặng 5 giây
là đã cũ): số tin đã nhận, số tin không đọc được, số lần đọc thất bại, số lần
đọc nút trượt bị kiểm tra của chính giọng nói từ chối (`refused`), và số lần
đọc nút trượt sau khi lease đã hết (`late`), tất cả tính từ khi khởi động. Nó
ở mức `warn` khi có tin không đọc được, có lần đọc thất bại hoặc có lần đọc
nút trượt bị từ chối kể từ lần báo trước. Trong các lần đọc nút trượt đang chờ
ở một lượt xem, chỉ lần mới nhất được lấy: mỗi lần đọc là trọn vẹn. Khi nhận
SIGTERM hoặc SIGINT (cách systemd dừng nó), nó báo rằng nó dừng có chủ ý
(`state` = `stopping`), để pai-health bỏ qua nó thay vì tính là đã hỏng, rồi
thoát thành công.

Kiểm tra trên đèn bằng `pai-bus tap world/state`.
