# Tư thế nghỉ của tay đèn

Khi gập tay, khớp vai hoặc khuỷu có thể chạm điểm tựa trước khi đạt
vị trí đã đo. Nếu tải trên 100, sai lệch lớn hơn 6 đơn vị và khớp
dịch chuyển không quá 6 đơn vị trong 1,5 giây, bộ điều khiển lấy vị trí
hiện tại làm mục tiêu và giữ trong 2 giây.

Nếu khớp đang hướng đến vị trí gập đã đo và dừng cao hơn vị trí đó
từ 7 đến 50 đơn vị, bộ điều khiển giữ mục tiêu mới trong lần nghỉ này.
Điều kiện là các số đo ổn định, khớp không bị nhấc khỏi vị trí nghỉ và
đây không phải lần kẹt lặp lại ở cùng vị trí. Quy tắc này áp dụng cả
khi khớp kẹt ngay trước lúc tay gập xong (#8659).

Điểm tựa được giữ có thể chỉ là một bàn tay hoặc vật đã được lấy đi, nên
sau 3 phút, rồi cứ 5 phút một lần, bộ điều khiển thử gập lại: mục tiêu hạ
10 đơn vị mỗi giây và không bao giờ thấp hơn khớp quá 12 đơn vị. Nếu khớp
đi theo, tay hạ xuống vị trí gập; nếu khớp đứng yên nửa giây, điểm tựa
được giữ nguyên.

Khi có người nhấc tay đèn, khớp vẫn trở về mục tiêu nghỉ trước đó sau
2 giây và tiếp tục nhường nếu còn lực cản. Tư thế đã lưu không thay đổi.

Hai loại tải là của chính thân đèn, không bao giờ là tay người:

- **Tải do tăng tốc.** Động cơ đọc cao nhất ngay khi bắt đầu, trước khi khớp chạy nhanh. Mỗi count/giây mà khớp tăng thêm trong một
  giây được trừ `STARTING_COST`: trục gật 0,0175, trục nghiêng 0,006, đế 0,0072 (đêm thấp hơn trong hai đêm không có ai ở gần). Phần
  còn lại không thuộc về động tác, nên tay người được xét bằng cùng một ngưỡng khi đang chuyển động và khi đứng yên. Trước 26/12
  ngưỡng tăng lên 700 trong lúc chuyển động, trong khi động cơ chỉ được phép đến 600: không bàn tay nào trên đầu đèn đang chuyển
  động được cảm nhận.
- **Tải do đế và trục nghiêng (roll) tự xoay, và do nâng đầu đèn.** Động cơ chạy càng nhanh thì càng tốn lực, nên mỗi đơn vị (count) một giây mà
  khớp thật sự xoay về phía đích được trừ 0,25 trước khi xét tải (`left_over`, `TURNING_COST`). Với trục gật (pitch), khi đi lên
  thì trừ đủ, vì phải nâng trọng lượng của đầu đèn. Khi đi xuống, trọng lượng tự xoay nó, nên chỉ trừ phần vượt quá tải mà nó mang khi đứng yên: ở 850 count một giây
  nó đọc 292 dù không có ai gần, và đèn đã tưởng đó là một bàn tay (28/12). Tính theo tốc độ thật, không theo tốc độ
  được yêu cầu: tay làm đế chậm lại thì phần còn dư càng lớn. Khi đế bị xoay ra xa đích thì không trừ gì.
- **Trọng lượng của chính đầu đèn.** Trục gật kết thúc động tác **đi lên** khi còn thiếu khoảng 32 count, tải đọc được khoảng 130. Khi
  đầu ở dưới đích không quá 50 (`WAKE_SETTLE`), dưới ngưỡng tải, và không có tay theo phép thử chung (`hand_on`, bên dưới), đầu nghỉ ở đó (`rests_short`)
  và không bị coi là có tay. Nếu bị dừng trên đường đi xuống, nơi trọng lượng giúp nó đi, thì đó là tay. Tay chỉ chặn đầu tại chỗ, không làm nó dịch chuyển, được báo khi tải vượt ngưỡng (#13165).

**Một khớp đang tự chuyển động có bị tay giữ hay không là một phép thử duy nhất (`hand_on`, #13165).** Khớp chỉ bị coi là có
tay nếu, kể từ lần cuối nó tiến về phía đích, nó bị đẩy lùi ngược hướng chuyển động (ra xa đích) hơn 6 count (`STALL_SLACK`),
hoặc nó dịch chuyển trong khi đích đứng yên. Khớp chỉ chậm sau đích hay dừng thiếu đích thì không có tay, dù thiếu bao xa và
tải bao nhiêu dưới ngưỡng; khớp đang tiến dần về một đích đứng yên cũng không (đó là phần trễ đang khép lại). Luật bám đích
(tracking: khớp lệch đích quá ngưỡng trong lúc đẩy thì được bảo ngừng đẩy) và luật kẹt (stall rule, `Stall::step`) đều chỉ hỏi
phép thử này: khớp được bảo ngừng đẩy mà không có tay thì được giữ tại chỗ và không báo là tay (`alone`). Với `--wake on`, khớp không có tay mà
chậm sau đích ít hơn mức trễ tối đa của một khớp (`WAKE_TRACKING`, 100) cũng không bị tính vào điểm dừng bám đích (tracking
stop): đích chờ nó. Trên đèn thử ngày
29 và 30/12, không có ai ở gần, trục gật trễ 47 đến 51 count khi đi lên (quá mức 50 mà trọng lượng được phép giữ thiếu) và
trục nghiêng trễ 34 đến 38 count gần đỉnh, và bị báo là tay 7 lần, mỗi lần đến 21 giây (Touch trên #13165). Các bài phát lại
của những trường hợp đó đều ra "không có tay"; đẩy ngược hướng chuyển động và dịch chuyển khi đích đứng yên đều ra "có tay".
Tải vượt ngưỡng của chính khớp là một luật riêng và không đổi. Tay giữ khớp **đứng yên** trong khi đích đi tiếp thì không có
tay theo phép thử này, nhưng khớp không bị đẩy vào tay: luật bám đích vẫn bảo khớp ngừng đẩy (lệch đích sáu bước với tải trên
ngưỡng kẹt và không xoay về phía đích), và ngưỡng tải bắt cú giữ mạnh hơn. Đầu bị giữ đứng yên khi đang nâng lên trong một động
tác, tải tăng 160, 200, rồi 200 hoặc 300, được nhường sau 497 ms kể từ lúc bị giữ, giống hệt trước thay đổi này với cùng chuỗi
(`a_hand_that_holds_the_head_still_while_its_goal_goes_on_is_given_way_to_as_before`).
Khớp được bảo ngừng đẩy mà không có tay (`alone`) lấy đúng chỗ nó **đang ở** làm đích, kể cả khi chỗ đó nằm ngoài tầm của
tư thế đứng còn đang nâng lên; lần giữ bắt đầu từ đó và chỉ được kéo dài khi có tay hoặc tải vượt ngưỡng. Trước đây đích
bị giữ ở mép tầm đó và nằm quá tay 59 count suốt thời gian tay còn giữ nhẹ một cái đầu bị trễ
(`a_heads_goal_does_not_stay_beyond_a_hand_that_holds_it_gently`). Tay như vậy được nhường nhưng không được báo: với động
cơ, đầu bị rít cũng cho số đọc giống hệt, còn cảm ứng trên đầu mới cho biết có ai ở đó. Dừng hai lần ở cùng một chỗ thì
khớp nhớ đó là mức nó đi được (`reach_stops`), rồi thử lại sau một khoảng dài bằng thời gian nó đã đứng ở đó: giây 2, 5, 9,
17, 33 và cứ thế, tối đa năm phút. Nhờ vậy một bàn tay giữ bảy giây rồi buông thì khoảng 7 giây sau đầu lại đi tiếp
(`a_head_held_and_let_go_comes_back_soon`), còn một điểm chặn thật chỉ bị đẩy 5 lần trong phút đầu
(`a_head_that_cannot_lift_to_its_pose_tries_it_ever_more_rarely`).

**Khớp bị trượt cũng không phải là có tay (`slips_on`).** Khớp bị rít trên đường đi, như trục nghiêng đầu của đèn thử, sẽ bật ra đúng lúc được bảo ngừng
đẩy, do lực căng còn lại: 11 đến 33 count trong 0,2 giây, về phía đích nó đang đẩy tới. Trong lúc được giữ, khớp nhớ đích đó; trên đường tới đó và không
quá đó thì không bị báo là tay, còn điểm nhường và đích của khớp đi theo, để nó không bị kéo ngược lại. Bị quay ngược lại hoặc bị đưa quá đích đó thì là
có tay (`a_joint_turned_back_or_carried_past_its_goal_as_it_is_held_is_in_a_hand`). Điều này đúng dù trước đó nó đẩy mạnh đến đâu: khi tải vượt ngưỡng,
chỉ là có tay nếu tải vẫn ở đó sau khi đích đã về chỗ nó đứng. **Vì vậy tay chỉ chặn khớp, dù chặt đến đâu, được nhường nhưng không được báo:** không
còn gì đẩy vào nó nữa, và động cơ không phân biệt được với một khớp bị rít. Khớp đang trong tay có đích ở đúng chỗ tay giữ, dù ngoài tầm (khi được bảo ở
yên chỗ được đặt thì vẫn trong tầm); hết lần giữ thì nó bắt đầu lại từ đầu: việc từng bị tay xoay không phải lý do để báo có tay ở lần dừng sau
(`a_joint_a_hand_has_turned_back_and_let_go_is_in_no_hand_for_long`). Ngày 30/12, 9 trong 10 lần báo có tay còn sót lại trong hai giờ, khi không ai chạm cảm ứng,
là những cú trượt như vậy.

## Tư thế đứng thấp (lamp body v2)

Một đèn có cánh tay v2 (giới hạn lưu trong servo pitch đầu chứa được tư thế đứng thấp) nhưng để ở tư thế đứng v1 nhận tư thế đứng
thấp qua một bản cập nhật, khi không còn lần quay lại 21233 nào có thể chạy
([updates_vi.md](updates_vi.md), "Tư thế đứng thấp của lamp body v2 cho đèn mà
nhà máy để ở tư thế đứng v1 (#12860)").

Tay của lamp body v2 gập xuống một điểm tựa, và hạ thấp hơn sẽ làm gãy tay
(Lead, 24/12/2026, theo lời Leo; hardware lead đã xác nhận trên #12860). Với
`--body v2`, không mục tiêu vai hay khuỷu nào được ghi thấp hơn số đếm lúc gập
của khớp đó, hai số của `--folded-arm`, tức số đo của chính đèn; không có con
số cố định nào khác. Hạ xuống điểm tựa là số đếm giảm xuống dưới vị trí gập:
trên lamp-bde1 vị trí gập là 1956,2051, khuỷu ở tư thế đứng v1 là 2587 và ở tư
thế đứng thấp v2 là 2052. Hướng này được viết ở đúng một chỗ,
`on_arm_support` trong `crates/body/src/body.rs`.

Chốt chặn nằm ở lần sync write duy nhất gửi mục tiêu của cả năm khớp
(`Bus::write_goals`) và kẹp mục tiêu trước mọi kiểm tra có thể dừng lượt chạy;
số đọc không bao giờ bị kẹp hay từ chối, vì tay đang nghỉ đọc lệch vài đơn vị.
Nên khi đứng, khi chùng tay lúc nghỉ, khi gập, khi phục hồi lúc bật nguồn, khi
nhìn theo lease và với mọi cử chỉ (kể cả cử chỉ cắt từ bản ghi V1, cái gật đầu
đòi khuỷu thấp hơn vị trí gập 119 đơn vị), mục tiêu thấp hơn vị trí gập được
ghi bằng vị trí gập, và journal ghi lại mỗi lần việc đó bắt đầu. Quy tắc riêng
của tư thế đứng thấp (cử chỉ và động tác nghiêng giữ ở vị trí gập khi tư thế
đứng có pitch dưới 1670) giữ nguyên; chốt chặn này phủ mọi đường còn lại. Một
move (của skill, của file `--moves` hay của máy tính) có khung hình nào, đặt
lên tư thế đèn đang đứng, đưa vai hoặc khuỷu xuống dưới vị trí gập thì bị bỏ cả
move trước khi chạy, với lý do `dropped: it would lower the arm past its
support`, giống một move vượt quá tầm với của đèn. Mục tiêu ghi riêng một khớp,
giữ khớp tại chỗ vừa đọc khi nắm lại khớp, không phải chuyển động nên được ghi
như trước. Không ghi giới hạn nào vào servo. Không có `--body v2` thì không có
gì thay đổi.

**Các servo của đầu có cùng một giới hạn, trên mọi đèn đã đọc dải của servo** (`own_ranges`): mục tiêu của đầu hay
đế được giữ trong cửa sổ riêng của khớp ngay chỗ nó được tạo (`head_window`), vì mục tiêu vượt cửa sổ sẽ bị từ chối
khi ghi, và việc đó kết thúc cả lần chạy, buông cánh tay ra. Chuyện này đã xảy ra với một đèn thật ngày 24 tháng 12:
động tác đòi đầu nghiêng quá cửa sổ 4 đơn vị. Động tác được gửi tới có khung hình nào, tính từ chỗ đầu đang ở lúc
bắt đầu, nghiêng đầu quá cửa sổ về một trong hai phía hoặc cúi quá cửa sổ thì bị bỏ cả động tác và được báo
(`dropped: past this lamp's reach, its head servo's own window`; `reach` trên `act/progress`). Khớp được thấy nằm
ngoài cửa sổ vẫn được quay về phía cửa sổ, còn khớp bị tay ấn quá đầu dải của servo thì được giữ ở đầu dải đó (`hold_at`), dù đèn đang đứng, đang thức dậy hay đang nghỉ. Mọi mục
tiêu của đầu được ghi khi mô-men đang bật đều được giữ trong cửa sổ ở một chỗ (`bound_head`), và được báo một lần mỗi khi bắt
đầu. Sau khi đèn sụp xuống, một khớp chỉ được giữ lại ở đầu dải nếu nó vượt không quá 12 đơn vị; xa hơn thì bị từ chối như trước.

## Lần đọc đầu tiên khi khởi động

Trước khi ghi bất cứ thứ gì, thân đèn đọc cả năm khớp một lần. Nếu đường dây
không trả lời, hoặc chỉ có những byte không phải là câu trả lời (bus servo lên
chậm hơn thân đèn một chút lúc khởi động máy), lần đọc đó được thử lại với
cùng mức kiên nhẫn như khi nắm lại một khớp sau lúc mất điện: tối đa 10 lần
đọc, cách nhau 300 ms (`TAKE_HOLD_TRIES`, `TAKE_HOLD_RETRY`), khoảng 3 giây;
trong lúc chờ không ghi gì vào servo và câu trả lời đến muộn được bỏ đi. Nếu được yêu cầu dừng trong
lúc chờ, thân đèn dừng ngay mà không ghi gì. Servo vẫn im lặng sau đó thì
bị từ chối như trước (`first read: a reply did not come in time`), chỉ muộn hơn
khoảng 3 giây. Một lần đọc hỏng vì nội dung câu trả lời, và mọi lần từ chối vì giá trị
đọc được, không bao giờ được đọc lại. Báo cáo cuối ghi số lần đọc
(`first_read_tries`, bằng 1 khi servo trả lời ngay), và journal ghi lại khi
cần hơn một lần.

## Vì sao thân đèn dừng: ghi chú lúc dừng

Một lượt chạy không kết thúc theo yêu cầu sẽ nói vì sao bằng một tên trong
danh sách cố định (`pai_msgs::body_stop::STOPS`; `src/stop_name.rs` đặt tên
cho cách một lượt chạy kết thúc), và ở đâu: dòng mã nguồn đã quyết định việc
đó. Với lần từ chối lúc khởi động là dòng `refuse!` trong `body.rs` đã từ
chối; với một bước mở cổng servo là dòng bắt đầu bước đó; với một phần không
dựng lên được là dòng đã yêu cầu phần đó. Dòng cuối trong journal ghi cả hai,
ví dụ `pai-body: stopped: first_read_timeout at crates/body/src/body.rs:6248`,
và thân đèn giữ chúng trong ghi chú lúc dừng, `/run/pai-body/stop-note.json`
(`pai_ipc::stop_note`). `exit-note` của unit đưa ghi chú này vào báo cáo
crash dưới tên `stop` ([cloud.md](../cloud.md), "Health and crash reports").
Không bao giờ gửi nội dung lời từ chối. Thân đèn vẫn thoát với mã 1: việc khởi
động lại và giới hạn khởi động giữ nguyên. Một lần dừng sau khi đã chạy (tải,
nhiệt, bus …) chỉ có tên, không có dòng. Một lần panic thì giữ nơi nó xảy ra
(`pai_ipc::stop_note::on_panic`), không bao giờ giữ nội dung của nó. Danh sách tên đầy đủ có trong tài liệu
tiếng Anh ([body.md](../body.md), "Why it stopped: its stop note").

[Xem thêm tài liệu thân đèn bằng tiếng Anh](../body.md).

## Không bao giờ thả một cánh tay đang giơ

Ngày 26/12/2026 lúc 09:35, khuỷu của đèn thử được yêu cầu quá cửa sổ của nó hai số đếm giữa một động tác nhanh. Lần chạy kết thúc và thả cả năm động cơ cùng lúc như V1: vai rơi từ 2696 xuống chỗ tựa 2057 và lật cả cánh tay ra sau (#12964). Nay với mọi `Stop`, khi cánh tay đang giơ:

| Điều kết thúc lần chạy | Cánh tay | Thả |
| --- | --- | --- |
| Mọi thứ không phải khớp tay, dây còn trả lời | giữ mục tiêu cuối, rồi gập chậm ra trước (`leave_for`, hoặc `put_down` sau lần chạy) | khi đã gập |
| Khuỷu tự buông (cờ), hoặc vẫn đẩy vào vật gì hai giây sau khi đèn ngồi xuống | thả khuỷu trong khi vai giữ; khi thấy khuỷu đã xuống, động cơ vai hạ tay | khi đã gập |
| Vai tự buông | động cơ khuỷu đưa khuỷu xuống ngay, 50 số đếm mỗi bước (`drive_elbow_down`) | khi khuỷu đã xuống |
| Dây im một giây, lần gập dừng, hoặc quá tải dưới tay người | chỉ thả khuỷu trước | bốn khớp kia chỉ khi thấy khuỷu đã xuống |
| Không thấy khuỷu xuống trong ba giây, có thể vì tay người giữ | **động cơ nào còn giữ cánh tay thì giữ tiếp** (`kept_holding`), lần khởi động sau sẽ gập | không thả |

Báo cáo giữ lý do đầu tiên. Khớp nào tự buông thì hỏi chính các khớp, không theo lý do đó: một khớp thứ hai có thể buông khi tay đang hạ hoặc khi dây im, có cờ hoặc chỉ mất lực vì sụt áp, và cách hạ được chọn lại. Khớp không đọc được không che các khớp khác. Mỗi lần chờ đều được báo cho systemd như một bước của lần chạy. Bị yêu cầu dừng trong lúc hạ tay, nó giữ nguyên chỗ. Mất điện vẫn thả cả năm: ở đây không giúp được. Đầy đủ: [body.md](../body.md), "A raised arm is never let go".

## Đèn nghe, nghĩ, nói theo `voice/state`

Thân đèn lấy việc giọng nói đang làm (`resting`, `listening`, `thinking`, `speaking`) từ `voice/state`, như vòng sáng
(`src/voice_in.rs`), và chỉ từ `pai-voice.service` chạy bằng `root`. Vì vậy câu nói có dành cho đèn hay không chỉ được
xét một lần, trong giọng nói: câu không ai gọi đèn thì không báo ở cả hai nơi, và tiếng động cơ của chính đèn bị nghe
nhầm thành giọng người không cắt động tác nào. Trước 26/12 giọng nói báo thẳng cho thân đèn mỗi 40 ms bằng datagram;
trên lamp-dbda, không có ai ở gần, 15 trên 48 động tác đã bị cắt vì thế (#12964). Ba giây không nghe gì là giọng nói đã
tắt, và đèn nghỉ. Độ to của giọng làm đầu đèn cử động qua Expression (`voice/playout`). Giữ yên vì một
người: thân đèn đọc `still` trên `voice/care` (contract 0.277), chỉ nhận từ `pai-voice.service`. Topic này không rời
khỏi đèn, skill và app không đọc được. Mood socket không còn nhận `{"quiet":true}`.

Lời đèn tự nói (`remark` đi cùng `speaking`, contract 0.286) với thân đèn là lúc nghỉ: không ai vừa nói với đèn. Động tác
đi cùng lời nói chạy tiếp, ai gọi đèn lúc đó thì được đèn nhìn, và đèn đang gập không đứng dậy vì lời của chính nó.

## Chuyển động trong Brain v3

Khi bật bus, `body/move` nhận tên động tác, hoặc cả một động tác do skill tự
soạn, song song với socket hiện có.
Các tên theo hợp đồng là `nod`, `headshake`, `look_left`, `look_right`,
`look_up`, `look_down`, `look_at_face`, `lean` (hợp đồng 0.39) và bốn động tác tò mò bên dưới. `lean` là một
cái nghiêng nhẹ về phía người: vai và khuỷu tay vào đúng tư thế đèn nghiêng khi
nói (`body::LEAN`, -45 và -60 đơn vị), vào trong 0,8 giây, giữ một giây rồi trở
về trong một giây; đầu và đế giữ nguyên (`clips::LEAN`). Cái nghiêng và cái
nhìn sau nó chồng lên nhau: `act/progress` của `lean` báo `did` sau 35 bước
(0,7 giây, `clips::LEAN_IN_STEPS`), khi đã nghiêng hết, và không báo lại lúc
kết thúc; nhờ vậy động tác kế tiếp của bước (`pai-act`, "nghiêng rồi nhìn")
đi sau một nhịp, ngay trên đường trở về của cái nghiêng, thay vì chờ trọn 2,9
giây. Cái nghiêng có điểm chuyển giao ở 60 % (`clips::LEAN_HANDS_OVER`, 4 trên
29 khung): từ đó, yêu cầu mới cùng mức và cùng nguồn (cái nhìn của chính
`pai-act`) được đặt chồng lên, tay trở về trong lúc đầu quay. Nguồn khác,
hoặc yêu cầu trước điểm ấy, vẫn bị báo `busy`. Một lần gọi sẽ kết thúc cái
nghiêng thay vì tạm dừng nó. Động tác này qua quy
tắc chống đổ của V1 ở mọi mức, như các clip khác. Trên dịch vụ này, động tác nhìn được ưu tiên
hơn bản ghi cùng tên. `look_left`, `look_right` và `look_down` là nhìn một vật ở phía ấy:
đế xoay tối đa 200 đơn vị (khoảng 18 độ) hoặc đầu cúi tối đa 100 (khoảng 9 độ), dừng ở đó
1,2 giây rồi trở về, tổng cộng 2,4 giây (`clips::LOOKS_AT`), để người trong phòng thấy đèn
nhìn đi đâu và mắt đèn chụp được hình. **`look_up` do cánh tay làm**, vì đầu đèn đang
đứng không còn chỗ để ngẩng thêm: khuỷu mở 140 đơn vị, vai đưa tới trước 45 ở bên dưới,
cộng với 40 của đầu nếu còn chỗ (`clips::up`). Chỉ riêng cánh tay đã nâng hướng camera
lên khoảng 8 độ, và đèn vươn lên chứ không ngả ra sau; tổng cộng 2,8 giây, trong đó dừng
1,2 giây. Khi đèn đang gập, chỉ phần của đầu được thực hiện. **Ở `level` 1, mỗi động tác là một cái liếc:** đế 60 đơn vị
hoặc đầu 40, tổng cộng 1,2 giây (`clips::LOOKS`), như `pai-act` yêu cầu cho `glance`. Cái liếc lên
chỉ dùng đầu (40). Động tác `look_up` theo yêu cầu tách biệt với
động tác lúc nghỉ. Danh sách cử chỉ qua socket không thay đổi.
Sau khi một động tác được yêu cầu bắt đầu (nhìn, hay cử chỉ được yêu cầu; không
tính các cử chỉ đệm nhỏ của giọng nói, như gật đầu), đèn không liếc lúc nghỉ trong 15 s
(`ASKED_MOVE_REST`): đèn giữ nguyên chỗ được bảo nhìn, không đảo mắt đi
ngay như đang tìm kiếm.

**Khớp đã tới nơi thì nghỉ, cả khi đầu đang thở** (`--rest-glance on`): khớp mà Expression không yêu cầu gì, thường là trục nghiêng và đế, vẫn nghỉ tại chỗ sau khi tay đèn
đứng lên hoặc nằm xuống. Trước 31/12 mỗi bước của hơi thở lại đánh thức nó, nên một trục nghiêng bị kẹt cách đích 17 đơn vị cứ bị đẩy rồi thôi, lặp mãi khi không có ai
(`a_head_that_breathes_comes_to_rest_again_behind_a_move_of_its_arm`, #13331).

**Đổi cách ngồi khi nghỉ** (`shift`, hợp đồng 0.148, #12872): khi nghỉ, đèn đứng ngồi yên trong một trong bốn dáng. Luồng suy nghĩ của đèn có thể xin `shift` trên `body/move`: đèn rời dáng đang ngồi trong 2 giây, rồi ngồi sang một dáng khác trong khoảng 4 giây và giữ dáng đó. Dáng nào là do Body chọn, không bao giờ là dáng vừa rời. Xin trong lúc trò chuyện thì chờ tới khi đèn nghỉ lại; đèn đang gập thì bỏ qua (`not_standing`), không đứng lên vì việc này. Không có đồng hồ nào tự gọi nó. Khi đèn bị bảo gập xuống trong chốc lát rồi lại đứng lên (chẳng hạn thanh trượt riêng tư chỉ bị gạt nhẹ), nó quay lại đúng dáng đang ngồi theo đúng đường vừa đi, không vươn cao hơn dáng đó. Đèn cũng chỉ vươn vai nhiều bằng mức nó đã ngủ sâu.

**Các động tác tò mò** (hợp đồng 0.64, piece Q, PM lúc 10:10 trên #12464): `peek`, `tilt`, `perk_up` và `bob` cũng là tên theo hợp đồng, ngôn ngữ cơ thể của một đứa trẻ tò mò mà luồng suy nghĩ yêu cầu, mỗi động tác ở `level` nó chọn (`crate::curious`). Không có bộ hẹn giờ nào: chỉ khi được yêu cầu thì động tác mới chạy.

| động tác | ở mức 1 | |
|---|---|---|
| `peek` | đế xoay 70 đơn vị (khoảng 6°) về một phía, đầu ngẩng 25; ra trong 0,3 giây, giữ 0,2 giây, về trong 0,35 giây | lần lượt bên này rồi bên kia |
| `tilt` | đầu nghiêng (roll) 115 đơn vị, đế xoay 90 về cùng phía và đầu ngẩng 15; vào trong 0,4 giây, giữ một giây, về trong 0,5 giây | lần lượt hai bên; độ nghiêng của đầu trong mọi cử chỉ được chơi trọn vẹn ở mọi mức năng lượng (từ 26/12), chỉ giữ trong tầm với và tốc độ của servo |
| `perk_up` | đầu ngẩng 90 đơn vị; ra trong 0,4 giây, giữ 0,6 giây, về trong 0,5 giây | |
| `bob` | đầu cúi nhẹ hai lần, 52 đơn vị, mỗi lần 0,4 giây | 35 cho tới 24/12: ít hơn mức servo của đầu luôn theo được |

- **Chỉ đầu và đế.** Không yêu cầu tay chuyển động, nên động tác tò mò không bao giờ làm đèn nghiêng người. Mỗi động tác đều được làm mượt (smoothstep) ở cả hai đầu.
- **`level`, từ 1 đến 5, quyết định độ lớn và nhịp,** giống cách mức năng lượng làm với một clip có sẵn (`clip_size` và `clip_pace` của `energy::TABLE`, #8153): mức 5 lớn gấp 1,6 lần và nhanh gấp 1,5 lần. Không có `level` thì là mức 1. `level` ngoài khoảng 1 đến 5 bị phần kiểm tra của yêu cầu từ chối.
- **Giới hạn.** Ở mọi mức, mỗi động tác nằm trong giới hạn của bộ sinh clip về tốc độ nhanh nhất của từng khớp và khoảng cách xa nhất khỏi tư thế. Khi chạy, Body vẫn giữ nó trong tầm với, tốc độ và quy tắc chống đổ của V1.
- Kiểm thử: `curious::tests::*`, `a_curious_move_plays_at_the_level_asked`, và `every_named_move_plays_and_reports_once` (mọi tên theo hợp đồng).

**Các động tác riêng của một cảm xúc** (hợp đồng 0.164, #12872; `crate::felt_moves`): `recoil`, `shrink` và `hide`, do `pai-expression` yêu cầu khi đèn ngạc nhiên, sợ hoặc ngượng ở mức vừa, và `droop`, `startle`, `delight` và `cower` khi đèn rất buồn, rất ngạc nhiên, rất vui và rất sợ. Không model nào được mời dùng chúng, dù dòng suy nghĩ có đọc tên chúng khi được báo một động tác đã kết thúc ra sao.

| động tác | |
|---|---|
| `recoil` | cánh tay đưa đèn lên và lùi lại (vai 60, khuỷu 130 đơn vị), đầu ngẩng 40, trong 0,3 giây; đứng yên 1,8 giây; về trong 1 giây |
| `shrink` | đầu cúi 110 và đế quay 130 sang bên trong 0,35 giây, giữ 0,8 giây, liếc nhanh lại nửa đường, quay đi lần nữa 0,8 giây, về trong 0,9 giây; lần lượt mỗi bên |
| `hide` | đầu cúi 120 và đế quay 90 sang bên trong 1,1 giây, giữ 1,2 giây, liếc lại nửa đường, quay đi lần nữa 0,5 giây, về trong 1,2 giây; lần lượt mỗi bên |
| `droop` | như hít vào (0,6 giây), rồi cả đèn chùng xuống trong 2 giây (vai 170, khuỷu -260, đầu cúi 170), đế quay 80 sang bên này rồi 80 sang bên kia trong 3,1 giây, một hơi thở dài, ở yên dưới đó 1,2 giây, về trong 1,8 giây: tổng cộng 10 giây; lần lượt bắt đầu từ mỗi bên |
| `startle` | cánh tay đưa đèn lên và lùi lại (vai 100, khuỷu 260), đầu ngẩng 60, trong 0,6 giây; đứng yên 2,2 giây; rồi về nửa đường, đầu cúi 40, nhìn trong 0,9 giây; về trong 1,1 giây |
| `delight` | cánh tay đưa đèn lên và ở trên cao (khuỷu 90 đến 270): vươn sang một bên (đế 100, đầu nghiêng theo 90) rồi nhún trong 1,4 giây, một lần rộng và chậm sang bên kia (đế 120) rồi nhún trong 1,4 giây, rồi vươn lên ở giữa, cao nhất, giữ 0,9 giây, về trong 1,2 giây: tổng cộng 5,8 giây; lần lượt bắt đầu từ mỗi bên. Không có hai lần vươn nào giống nhau |
| `cower` | cả đèn thu nhỏ xuống (vai 150, khuỷu -240, đầu cúi 160) và đế quay 130 sang bên trong 0,55 giây, run nhẹ 14, liếc nhanh lại nửa đường, quay đi và thu nhỏ hơn nữa (khuỷu -270, đế 145) trong 1,8 giây, về trong 2 giây: tổng cộng 6,4 giây; lần lượt mỗi bên |

Chúng chỉ có một cỡ và không nhận `level`. Các bài kiểm thử giữ chúng trong giới hạn của bộ sinh động tác, và trong luật chống lật của V1 từ tư thế đứng.

**Các động tác ghi sẵn của v1, theo tên của v1** (hợp đồng 0.65, piece Q; `crate::v1_moves`):
- **Các tên:** `acknowledge`, `confused`, `curious`, `excited`, `fear`, `greeting`, `happy_wiggle`, `laugh`, `listening`, `sad`, `scanning`, `shock`, `shy`, `sleepy` và `stretching`, đúng như v1 đặt tên các bản ghi (`hal/recordings/NAME.csv`).
- **Cái được chạy:** mỗi tên là clip của Body cắt từ bản ghi đó (`fear` là `scared`, `happy_wiggle` là `happy`, `sad` là `caring`, `shock` là `surprised`), ở `level` người yêu cầu chọn. Không có `level` thì chạy như bản ghi: mức 5, cả bản ghi với biên độ và nhịp gần như của v1 (`energy::livelier`).
- **`act/progress`** báo theo đúng tên được yêu cầu (`move.fear`).
- **Các giới hạn:** khi chạy, Body vẫn giữ mỗi động tác trong tốc độ của servo, tầm với và quy tắc chống đổ của V1. Từ tư thế đứng của bài kiểm thử, `greeting` và `scanning` như bản ghi bị quy tắc chống đổ từ chối nguyên vẹn; `level` thấp hơn thì chạy được.
- **`goodbye` và `playful`** (hợp đồng 0.69) được cắt từ bản ghi bằng cùng bộ sinh clip nhưng nằm ngoài `clips::ALL` (`clips::V1_ONLY`), nên danh sách cử chỉ của socket và các tên mà động tác của ứng dụng không được dùng vẫn như của rc12. Các mức năng lượng chỉnh cỡ chúng như các động tác khác.
- **`nod` và `headshake`** không có `level` cũng chạy như bản ghi (chủ sản phẩm, 26/12); trước đó chạy nhỏ, ở mức 1.
- **`idle`** (hợp đồng 0.86, động tác của cảm xúc bình yên) được yêu cầu theo tên như các động tác khác, không có `level` thì chạy như bản ghi. Động tác lúc nghỉ của chính Body cắt từ cùng bản ghi và mang cùng tên. Cái được yêu cầu được nhận ra bằng chính clip của nó (`v1_moves::is_asked_idle`), nên có `act/progress` riêng và chỉ nhường chỗ như một động tác được yêu cầu.
- **Tám điệu nhảy của v1** (hợp đồng 0.107) chạy theo tên bản ghi của nó: `music_chill`, `music_classical`, `music_groove`, `music_hiphop`, `music_hype`, `music_jazz`, `music_rock` và `music_waltz`.
  - Năm điệu là clip của socket (`music_chill` là `dance_chill`, v.v.). `classical`, `hiphop` và `rock` được cắt riêng cho các tên này (`clips::V1_ONLY`).
  - `classical` được cắt ở 0,36 và `hiphop` ở 0,50 kích thước bản ghi. Nếu lấy hết tầm với, `hiphop` làm đèn lệch 18,9 mm khỏi trục đế, quá mức 18,7 mm của một clip, còn `classical` vung khuỷu 503 số đếm.
  - Từ tư thế đứng, không khung nào của cả tám điệu, ở mọi mức, rơi vào tư thế mà bản quét CAD không coi là an toàn, và cả tám đều chạy trọn như bản ghi.
- **Không có ở đây:** `thinking_deep`, bản ghi giữ mọi khớp đứng yên suốt 15 giây.

Động tác do skill tự soạn được gửi trọn vẹn trong `drawn` của yêu cầu
(`step_ms`, `frames` và `hand_over_at_ms` nếu có), còn `move` là tên của nó. Chỉ
`pai-skills` được gửi loại này, hoặc `pai-act` khi chuyển nguyên vẹn động tác của skill. Dù ai gửi, Body
kiểm tra nó như kiểm tra chính các động tác có sẵn của mình (`moves::check_positions`): tầm với của đèn này
(220 count cho đầu, 360 cho cánh tay, còn đế theo tầm riêng của đèn), riêng độ nghiêng của đầu được đi xa tới khi
cộng với góc xoay của đế trong cùng khung hình là 470 (`roll_over_base`: 220 trên đế 250, hoặc 303 trên 159), quy tắc chống đổ khi bắt đầu, dài từ
1,5 đến 20 giây tính theo lúc chơi thật, mỗi bước từ 20 ms trở lên, bắt đầu và kết thúc ở độ lệch bằng 0.
Động tác nhanh hơn servo thì được chơi chậm lại chứ không bị từ chối. Nhờ vậy mọi bản ghi của chính đèn đều
gửi lại được cho nó (`acts/recordings`). Socket vẫn giữ kiểm tra chặt hơn (`moves::check`) cho những gì còn
đi đường đó. Body từ chối tên trùng với động tác
của chính nó, kể cả mười hai tên theo hợp đồng. Động tác Body không chơi được thì trả lời
`unplayable` và ghi lý do vào nhật ký. Mọi trường hợp từ chối khác trả lời
`refused`. Khi gia hạn phải gửi lại đúng các khung cũ. Yêu cầu bị từ chối vì đã
đủ tám yêu cầu hoặc vì gia hạn sai thì Body không lưu động tác. `body/move` lưu
các động tác nhận được riêng với socket, không giới hạn số tên;
mỗi bên giữ tối đa 32 MB động tác khác nhau giữa hai lần khởi động (`MOST_SENT_BYTES`), gửi lại y nguyên thì chỉ tính một lần.
Từ khi đầy một nửa, nhật ký báo mức đầy ở mỗi phần tám.

**Động tác vẽ tay đi mượt qua các khung của nó** (`Clip::path`). Các khung là
những tư thế người soạn chọn, thường cách nhau một phần tư hay nửa giây, nên
động tác đi theo một đường cong mượt qua chúng chứ không đi thẳng từ khung này
sang khung kia: mỗi khớp qua đúng từng khung vào đúng lúc của nó, đổi chiều ở
nơi các khung đổi chiều mà không gãy góc, và bắt đầu, kết thúc khi đứng yên.
Giữa hai khung, khớp luôn nằm giữa hai khung đó, không bao giờ vượt quá khung
nào (đường bậc ba đơn điệu, độ dốc của Fritsch và Butland), nên tầm với mà các
khung giữ cũng được giữ ở giữa chúng. Đường cong nhanh nhất bằng một rưỡi bước
thẳng. Dưới mức trần tốc độ của mức năng lượng (`Limits::clip_ceiling`), mỗi bước
được kéo dài theo điểm nhanh nhất của nó trên đường cong, nên không khớp nào
chạy nhanh hơn tốc độ của servo. Clip có sẵn là bản ghi, cứ khoảng 50 ms một
tư thế, vẫn đi thẳng từ khung này sang khung kia như lúc ghi (`clips::Path`).
Bản ghi gửi qua `body/move` có ghi rõ điều đó (`drawn.path: "straight"`) cũng vậy.

**Động tác được xét đúng như lúc nó chạy** (`cog::worst_on_path`). Giữa hai
khung, mỗi khớp đi theo nhịp riêng của nó, nên đèn đi qua những tư thế không
khung nào có, và cũng không nằm trên đường thẳng nào giữa các khung. Vì vậy
quy tắc chống đổ của V1 xét cả tư thế ở từng bước của body trên đường cong,
không chỉ các khung. Động tác nào vượt 22 mm ở bất kỳ chỗ nào trên đường đi
thì bị từ chối nguyên khối ngay khi bắt đầu (Reviewer 4 trên #12831: trong
14.204 động tác tự tạo, khung nào cũng trong 22 mm, có 208 động tác vượt
22 mm ở giữa các khung, xa nhất 23,9 mm). Người soạn động tác nên biết hai
điều:

- **Động tác có thể dài hơn lúc viết.** Bước nào đòi một khớp chạy quá hai
  phần ba tốc độ servo thì điểm nhanh nhất trên đường cong vượt tốc độ đó, và
  dưới mức trần của mức năng lượng, bước đó bị kéo dài. Động tác vẽ theo một
  bài hát khi đó có thể chậm hơn bài hát.
- **Khi tắt mức năng lượng, không có gì kéo dài động tác.** Điểm nhanh nhất
  trên đường cong khi đó có thể nhanh gấp rưỡi bước mà cửa đã xét: một bước
  của cánh tay được cửa cho qua ở 800 count một giây sẽ bị đòi tới 1.200 count
  một giây trên đường đi, và servo theo nhanh nhất nó có thể.

**Hướng nhìn bằng cả cánh tay, khi chạy** (hợp đồng 0.71, piece Q; `aim` của Builder 4, phần của vòng chạy ở `aim_run`): `aim_desk`, `aim_user`, `aim_wall`, `aim_left` và `aim_right` hướng camera như các tư thế ngắm của v1, `aim_up` nhìn lên cao và `aim_down` nhìn xuống phía trước (0.197).
- **Cách tạo:** cửa nhận một dấu đứng yên cho mỗi hướng, và vòng motor đổi nó, như với `look_at_face`, thành động tác mà `aim::frames` tạo từ tư thế hiện tại của đèn. Tầm với được giữ trong:
  - đế trong dải riêng của thân quanh vị trí gốc (`own_yaw_reach`, tới 42°);
  - đầu trong giới hạn của nó, cánh tay trong cửa sổ của nó;
  - không khớp nào đi xa hơn mức một cử chỉ được phép.
- **Cách chạy:** vào êm, giữ 3 s, rồi về êm. Mỗi tư thế và dải chỉ tạo một lần rồi giữ lại.
- **Xong ngay khi tới nơi** (`Glimpse::gesture_there`): đường vào đã hết, tư thế không còn gì của động tác trước, của dáng nghỉ hay của cái nghiêng người (trong `lease::THERE_WITHIN`), đèn được đọc là đã đi, và các động cơ cũng đã tới (`aim_run::Arrival`). Góc ngẩng của đầu và đế được coi là tới theo đúng cách đo của lease: trong `THERE_WITHIN` so với đích và đứng yên đủ `THERE_STEPS`, hoặc dừng trong `REST_SLACK` đủ `REST_STOPPED_STEPS`. Cánh tay được coi là tới khi ở trong `THERE_WITHIN` so với đích và đã dừng đủ `THERE_STEPS`, hoặc dừng ở bất kỳ đâu đủ `REST_STOPPED_STEPS`, vì khi giữ trọng lượng nó thường nghỉ xa đích hơn thế. Hướng nhìn mà động cơ không tới nơi thì được báo lúc nó kết thúc. Lúc đó `act/progress` báo `did`, nên khung hình đầu tiên sau đó là khung hình được yêu cầu. Phần giữ vẫn chạy tiếp và `body/now` vẫn nêu yêu cầu của nó. Kết thúc của nó không được báo lần nữa.
- **Động tác kế tiếp không phải chờ phần giữ:** từ lúc đó một động tác mới hơn có thể thay chỗ (`blend::register`). Một hướng nhìn cả cánh tay khác đi thẳng từ chỗ hướng nhìn đầu đang giữ đèn, trong một lần chuyển êm, khi bản quét coi mọi tư thế trên đường đó là an toàn. Nếu có một tư thế không an toàn, hoặc có bàn tay hay lệnh tạm dừng xen vào, hướng nhìn đầu lui ra êm và hướng nhìn sau được tạo từ tư thế, như trước.
- **Tạo từ đích riêng của cánh tay,** không phải từ số vừa ghi. Số vừa ghi có thể vẫn còn cái nghiêng người khi nói, phần bù của động tác trước hoặc dáng nghỉ, và tất cả đều mất đi khi hướng nhìn chạy. Hướng nhìn khi đó kết thúc lệch đúng chừng ấy (Peter-actor trên #12831: 33 và 44 số đếm), hoặc `aim_desk` bị từ chối từ dáng nghỉ vì sẽ lật (Builder #2, 27,7 mm). Một hướng nhìn đưa đèn ra khỏi dáng nghỉ và hơi thở ngay cả khi cánh tay không phải đi đâu (`has_the_arm`).
- **Lưới của phép ngắm** được tạo ngoài vòng motor khi cửa khởi động (`aim_run::warm`). Trên M2, lần ngắm đầu mất 15 ms, mỗi lần sau dưới 1 ms.
- **Mọi tư thế trên đường đi phải không chạm đèn hay mặt bàn, nếu không thì hướng nhìn bị từ chối.** Phép ngắm kết thúc ở tư thế mà bản quét CAD coi là an toàn khi có một tư thế như vậy trong tầm, nhưng từ tư thế khác tư thế đứng, hoặc khi tầm với hẹp, có thể không có, và đường đi có thể qua một tư thế không an toàn. Vì vậy mỗi khung được xét khi tạo động tác (`crate::collide`), kể cả tư thế bắt đầu. Có một khung không an toàn thì không gì chạy: `dropped: it would meet the lamp or the desk`, `why` là `collides` (HOLD của Reviewer 4 trên #12656; phán quyết 2 của PM). Từ mọi độ cao giữa tư thế gập và tư thế đứng, cả năm đều tạo được.
- **Luật chống lật của V1 vẫn giữ mỗi hướng khi chạy,** và có thể từ chối cả động tác. Từ tư thế đứng trong các bài kiểm thử, cả bảy đều chạy. `aim_desk` từng bị từ chối ở đó, cho tới khi phép ngắm chỉ chọn tư thế an toàn (#12729).

**Đèn chạm vào chính nó hay vào mặt bàn** (piece Q, dòng 3 của backlog; theo các điều kiện của Peter-actor trên #12464; `crate::collide`): bản quét CAD của Brain Loop (#12648) thấy 4.142 trong 22.400 tư thế của một lưới phủ khoảng giới hạn của v1 mà ở đó đầu chạm mặt bàn, arm-1, khớp xoay hay vỏ đế. Lưới nằm ở `crates/body/data/grid_overlaps.json`.
- **Xét cả tư thế, theo cái đang chạy:** mỗi khung của một cử chỉ được kiểm tra trên tư thế mà quy tắc 22 mm xét, đổi sang đơn vị của bản quét (độ URDF tính từ giữa mỗi khoảng, các điểm không lấy từ `lean-first-software.json`, như `units.py` của nghiên cứu).
- **Biên an toàn:** lưới cách nhau khoảng 15° đến 18°, nên một tư thế bị tính là chạm nếu bất kỳ góc nào của ô lưới chứa nó chạm.
- **Ngoài bản quét:** tư thế vượt khoảng đã quét ở một khớp không phải khớp xoay đế thì là "ngoài", không bao giờ được coi là an toàn. Khớp xoay đế quay tự do.
- **Chỉ đếm, không từ chối gì**, trong `Tipping` của lượt chạy: `collides`, `outside_sweep` và lần gần nhất của mỗi loại.
- **Hướng nhìn cả cánh tay chỉ chọn tư thế an toàn** (xem "Hướng nhìn bằng cả cánh tay"): trên bản kiểm tra CAD của Brain Loop cho hướng nhìn cũ (#12717), quy tắc này bắt cả 32 hướng nhìn bị chạm, trong đó có `aim_desk`, và 20 trong 364 hướng an toàn.
- **Kiểm thử:** mỗi tư thế trong 4.142 tư thế của bản quét đều bị coi là chạm từ chính số đếm của nó, một tư thế nằm giữa một điểm chạm và một điểm an toàn bị coi là chạm, tư thế đứng của v2 an toàn, và vượt bản quét là ngoài.

**Cái nhìn do luồng suy nghĩ yêu cầu, và việc dõi theo** (piece Q, PM lúc 12:25 trên #12464):
- **Cái nhìn bắt đầu việc dõi theo.** `look_at_face` khi có khuôn mặt trong khung hình khiến ánh nhìn dõi theo khuôn mặt đó từ lúc ấy, bất kể tâm trạng, bằng những điều chỉnh nhỏ xen giữa các lúc đứng yên (`Gaze::look_asked`), như khi dõi theo người đang nói.
- **Khi nào kết thúc:** khi không thấy khuôn mặt nào trong 1,5 giây (`FRESH_US`; một lần không thấy, như attention báo sau mỗi lần nhìn trượt, chưa tính là đã đi), hoặc khi có yêu cầu nhìn sang chỗ khác (một hướng, hay `peek`: `Gaze::look_away`). Sau đó đầu buông ra như sau khi nói chuyện.
- **Nhìn vào khuôn mặt mà đầu đã hướng tới thì không phải động tác mới.** Trong `ALREADY_LOOKING` (40 đơn vị yaw và 30 đơn vị pitch, khoảng 3,5° và 2,6°), cái nhìn chạy đứng yên và được báo xong như một cái nhìn, thay vì quay ra rồi quay về. Khuôn mặt ở xa hơn thì vẫn quay tới như trước.
- Kiểm thử: `at_rest_the_streams_look_is_followed_until_the_face_is_gone` và `asked_to_look_at_a_face_it_is_already_on_it_turns_nothing`.

Với `look_at_face`, Body dùng khuôn mặt đã được chọn trong luồng điều khiển
hướng nhìn, với cùng hiệu chuẩn camera và giới hạn sáu giây như khi giữ
quyền điều khiển. Khi luồng báo không có mặt, Body không bỏ ngay vị trí đã lưu:
`pai-attention` báo như vậy sau mỗi lần nhìn lỡ mất khuôn mặt đang theo, nên trước đây
một khuôn mặt vừa thấy cách đó một phần tư giây đã bị bỏ (17 trên 25 lần nhìn bị bỏ
trên đèn test chính, ngày 23/12). Vị trí chỉ hết hạn sau giới hạn sáu giây.
Một lần nhìn thấy khi đầu đang chuyển động (lúc quay về phía người vừa đến,
hay một cử chỉ) không tạo hướng mới, nhưng cũng không xóa hướng đã lấy khi
đầu đứng yên: hướng đó là chỗ khuôn mặt, nên `look_at_face` lúc đang quay vẫn
quay về khuôn mặt chứ không báo `no_face`.
Khi có người gọi, vừa đến hoặc bắt đầu nói, `pai-attention` xin lượt quay qua
`act/request`, và `pai-act` cho lượt đó ở hạng 3 (PM, 14:50 trên #12464). Luồng hướng nhìn
giữ nguyên: Body vẫn nhận hướng nhìn của attention dù có lượt hay không. Lượt quay chỉ đổi
các động tác: trong lượt, `pai-act` trả `busy` cho động tác của dòng suy nghĩ và của phản xạ,
và cắt động tác đang chạy bằng cách xin `look_at_face` ở `conversation`, cao hơn mức `skill`
mà nó gửi động tác của dòng suy nghĩ. Body cắt theo luật của mình (claim mạnh hơn thì thắng):
động tác đang chạy kết thúc `cut`, `by` bên đã xin nó, và đầu quay về khuôn mặt. Hai giới hạn,
đều theo luật hiện có: một động tác khác ở `conversation` (như của chính `pai-act`) ngang hạng
nên giữ thân, và lượt quay bị bỏ, `by` bên đang giữ (động tác người dùng xin bằng giọng thì mind
xin ở `person`, cao hơn lượt quay, nên vẫn chạy tiếp); khi Body không thấy khuôn mặt nào, `look_at_face` bị bỏ
`no_face` ngay khi đến nên không cắt gì, và động tác đang chạy chạy hết. Test:
`pai_acts_turn_to_someone_cuts_the_streams_move_but_not_a_tie_nor_with_no_face`.
Khi thiếu dữ liệu hợp lệ hoặc hiệu chuẩn, yêu cầu kết thúc một lần với
`dropped` và lý do `no_face`. Với `--look-at-name`, khi không thấy ai, đèn
liếc một lần về phía giọng nói như khi được gọi (`clips::CALLED`, nếu không
có cử chỉ nào đang chạy hay chờ) rồi thôi. Cú liếc này theo nhịp của lần gọi
và được tính chung với nó (`CALLED_EVERY`, 10 giây): "Hey Lamp, look at me"
chỉ liếc một lần. Body không quét tìm. Hướng được lấy một lần,
làm tròn theo bước 20 đơn vị, tối đa 240 đơn vị xoay ngang và 200 đơn vị
ngẩng hoặc cúi. Động tác vẫn qua các kiểm tra như mọi cử chỉ khác. Ở tốc
độ chuẩn, đèn quay trong 0,6 giây, giữ 0,4 giây rồi trở về trong 0,6 giây.
Hoàn tất chỉ xác nhận đèn đã chạy hết động tác, không đảm bảo giao tiếp
bằng mắt.

[Hợp đồng](../brain-v3-contract.md) quy định yêu cầu và phản hồi. Body kiểm tra
dịch vụ gửi, đồng hồ của lần khởi động này và thời hạn tối đa 30 giây.
Skills được yêu cầu đến mức `skill`. Mind được yêu cầu đến mức
`conversation`, hoặc `person` nếu có nguyên nhân. Mức cao hơn được ưu tiên.
Nếu ngang nhau, bên đang giữ quyền tiếp tục. Khi so với yêu cầu có quyền,
Body giới hạn mức ưu tiên chưa xác minh từ socket ở `skill`. Hai cử chỉ từ
socket vẫn dùng quy tắc cũ. Nếu phải dừng, gập lại hoặc ngồi xuống để bảo vệ
khớp giữa chừng, Body báo `cut`. Chỉ khi chạy hết các khung mới có thể báo
`did`, và đèn phải thật sự làm được động tác. Nếu mọi khớp được yêu cầu đi từ 20
đơn vị trở lên đều đi chưa tới một nửa, Body báo `failed` với `why` là `servo` và
ghi tên khớp vào nhật ký (`travel.rs`). Vì vậy cái liếc lên khi đầu đèn đã ở mức cao
nhất là `failed`, còn `nod` lúc đó vẫn cúi xuống được nên là `did`. Nếu chính
giới hạn của Body đã giữ động tác lại, tức là mục tiêu Body ghi cho mỗi khớp đó
cũng chưa đi tới một nửa (sàn hay cửa sổ ngẩng của đầu, tầm với), thì `why` là
`reach` chứ không phải `servo`, và nhật ký ghi thêm mức mục tiêu bị giữ lại
(Peter-actor trên #12464, c7994411350). Một khớp chỉ được tính là đã đi khi nó vừa
thật sự di chuyển vừa rời khỏi tư thế bên dưới động tác, nên nhịp thở hay việc nhìn
theo khuôn mặt không bao giờ bị tính là cái nhìn. Mục tiêu đã ghi mà khớp không theo
vẫn là `servo`. Phần Body tự
cắt bớt khi đế đã xoay tới giới hạn của chính nó thì không tính là được yêu cầu. Khi hết hạn, động tác đang chờ
bị bỏ, còn động tác đang chạy thì dừng dần. Các kiểm tra khi có tay giữ,
tạm dừng, giới hạn tầm với và chống lật vẫn áp dụng.
Khi đợi người đặt lại tư thế hoặc tạm dừng để rút điện, Body báo
`dropped` cho động tác nhận được và giải phóng chỗ giữ kết quả. Khi đợi đặt tư thế,
Body báo `waiting` và không quy cho người nào. Cử chỉ từ socket của Voice
thua yêu cầu `conversation` và cao nhất chỉ ngang mức `skill`.

Body giữ kết quả khi đọc trượt lúc thả lỏng, khi khởi động lại vì có tay
di chuyển đèn đang nghỉ và khi đèn rũ xuống làm mất động tác đang chờ.
Nếu sau khi hết hạn 500 ms vẫn chưa có kết quả, luồng xử lý báo `cut` nếu
đã thấy động tác chạy, còn lại báo `dropped`. Kết quả đến muộn không thể
đóng chỗ đã cấp lại. Khoảng chờ báo kết quả không kéo dài động tác.

Đèn ảo Linux không có trình quản lý dịch vụ. Chỉ trong container của bộ
công cụ với mã `pai-sim` và cổng servo trỏ đến PTY có tên số trong
`/dev/pts`, bus mới nhận cùng người dùng và Body đối chiếu tệp thực thi
của bên gửi với Mind và Skills đã cài. Văn bản bên gửi không cấp quyền.
Khi nghe tên và đã thấy mặt, Body báo một `move.called` dù không liếc tìm.
Khi có người đến, đèn đang nghỉ quay về phía họ vì `pai-attention` yêu cầu
một cái nhìn (`look_at_face`), như với người gọi hoặc đang nói. Body không tự
theo dõi người đến: chỉ thấy một khuôn mặt, hay `world/state` báo có người, thì
đầu không quay. `pai-attention` dựa vào `here` trong `world/state`, giữ một người thêm một phút
sau lần cuối thấy hay nghe họ: người đang ngồi đọc rồi ngẩng lên không được chào lại. Cái nhìn đó lấy đầu khỏi động tác nghỉ đang chạy; khi đèn đang
được giữ yên (`quiet`) thì nó bị bỏ. Đèn đang gập vẫn đứng dậy như trước, và nếu
đã có yêu cầu nhìn thì chân đế quay về phía họ ngay khi bắt đầu đứng dậy, theo ba
lần thấy mặt cuối lúc còn gập; đứng xong thì cái nhìn quay nốt phần còn lại.
Không có yêu cầu nhìn thì đèn đứng dậy nhìn thẳng. Chưa chạy trên đèn thật.
Một câu mà `pai-mind` nói là dành cho đèn (`call/verdict` mở, `why` là `name` hay `for_me`,
hợp đồng 0.289) cũng là một lần gọi, kể cả khi tai không nghe ra tên. Mỗi câu chỉ tính một lần,
và không tính khi phán quyết đã quá 1,5 s. Chạm có phản ứng riêng; câu gõ tay hay đến từ
máy tính thì không ai nói ở đây. Thân đèn không tự đoán nữa.
Cú liếc khi được gọi mà không thấy ai
thay đổi nhẹ kích thước và nhịp mỗi lần (`vary::CALLS`), không lặp lại
đúng lần trước.

**Khi được bảo gập xuống**, đèn chỉ đứng lên vì một câu nói với nó nếu trong lời có tên đèn (`name_confirmed`), dù
người nói ở đâu, hoặc nếu đèn đang thấy người. Một câu chỉ được đoán là dành cho đèn (`for_me`) khi không thấy ai thì
đèn trả lời mà vẫn nằm: bằng giọng, ánh sáng và đầu. Trong văn phòng, đôi khi lời người khác nói với nhau bị hiểu là nói
với đèn; trong phòng trống, đó có thể chỉ là tiếng động. Nếu lần đọc thứ hai tìm thấy tên, đèn đứng lên. Bài kiểm tra:
`asked_down_it_stays_down_for_a_line_with_no_name_from_nobody_in_view`.

Để gia hạn động tác còn hiệu lực, dùng mã mới cho lời gọi và yêu cầu,
đặt `renews` bằng mã ban đầu. Giữ nguyên bên gọi, nguồn, nguyên nhân, mức
ưu tiên, phiên khởi động và động tác. Hạn mới phải muộn hơn nhưng không
quá 30 giây kể từ lúc gọi. Body đọc tám hạn mỗi bước. Gia hạn dùng lại chỗ
ban đầu kể cả khi cả tám chỗ đã đầy, không chạy lại và không thêm kết quả.

Phản hồi chấp nhận nghĩa là yêu cầu đã vào hàng đợi. Một luồng riêng nhận
yêu cầu và gửi `pai_msgs/RobotOutcome` trên `act/progress`. Tối đa tám yêu
cầu đã nhận có chỗ dành riêng cho kết quả. Mỗi yêu cầu kết thúc với mã và
nguyên nhân ban đầu, `who=body`, `what=move.<clip>` và một trong bốn kết quả
`did`, `dropped`, `failed`, `cut`. Khi bị ngắt bởi yêu cầu ưu tiên hơn,
`by` ghi nguồn của yêu cầu đó. Động tác từ socket, cử động lúc nghỉ, quay
nhìn khi được gọi và nhường tay người dùng có mã cục bộ. Vòng điều khiển
servo không chờ bus. Định dạng `body/gesture` và `robot/did` vẫn như cũ.

## Hơi thở của cánh tay lúc nghỉ

Khi đứng thẳng và không có việc gì, cánh tay hạ xuống một chút theo đường gập của nó rồi lên lại, không bao giờ cao hơn mức được yêu cầu (`crate::breath`, quyết định 23:07 ngày 23/12 của PM trên #12464). Một hơi thở bằng 0,13 quãng đường gập (`SWING`), khoảng 60 đơn vị ở vai.

- **Vì sao là cánh tay:** hơi thở của Expression nâng đầu 1,7 độ, mà đầu của đèn đang đứng gần như hết chỗ để nâng. Trong 69 trên 109 quãng yên của một phiên, mục tiêu của đầu không đổi.
- **Cảm xúc chỉ đổi tốc độ và chiều cao** (`look`, đọc `self.mood.felt` trên `world/state`, `crate::felt_in`):

| Cảm xúc | Đỉnh hơi thở, phần đường gập | Một hơi thở |
|---|---|---|
| không có | 0,08 | 5,2 s |
| curious | 0,08 | 5,2 s |
| excited | 0,00 | 3,4 s |
| happy | 0,02 | 3,8 s |
| amused | 0,05 | 4,5 s |
| playful | 0,05 | 4,5 s |
| surprised | 0,20 | 3,8 s |
| scared | 0,20 | 3,8 s |
| shy | 0,20 | 7,9 s |
| sad | 0,16 | 7,9 s |
| sleepy | 0,20 | 9,0 s |
| confused | 0,08 | 5,2 s |

  Trong mã không có dòng riêng cho từng tên: chiều cao và tốc độ được đọc từ ba số `dials` của cảm xúc ([mood.md](../mood.md)), và bảng này là kết quả cho mười một tên.

- **Khi đang nói chuyện, hoặc khi chỉ có đầu chuyển động (gật đầu), nó ngừng đung đưa ngay tại chỗ,** và chỉ chiều cao đi theo cảm xúc, trong khoảng 1,5 s: đèn đứng cao hơn khi có tin vui và thấp hơn khi có tin buồn. Không động cơ nào chạy chỉ vì có người nói. Cuộc nói chuyện bắt đầu khi chưa có hơi thở thì vẫn không có, cho đến khi đèn cảm thấy điều gì.
- **Dừng dần trong 2 s** khi có động tác của cánh tay, lúc ngồi xuống, ứng dụng giữ thân, hoặc khi đầu đang cúi quá thấp. Khi ứng dụng giữ thân, cảm xúc đổi không làm đèn chuyển động. Sau đó hơi thở trở lại.
- **Đứng yên đúng chỗ** trong 3 s sau lệnh dừng của người, khi đèn được giữ yên cho ai đó, khi có tay trên cánh tay, và khi động tác của một ứng dụng đang chạy: động tác ấy giữ nguyên hình dạng, và cảm xúc đổi trong lúc đó không đổi chiều cao.
- **Có người làm việc dưới đèn thì hơi thở vẫn tiếp tục.** Đèn được yêu cầu ngồi thấp, đèn đang gập, đèn không có bus và đèn chạy `--rest-glance off` thì không thở.

## Ai đang giữ thân đèn (`body/lease`, hợp đồng 0.59)

Khi `pai-control` giữ thân đèn qua lease (cho máy tính ghép đôi, chạy với
`--lease-socket`), Body báo trạng thái lease trên bus mỗi khi đổi và mỗi giây một lần
(`lease::Report`). Nhờ vậy lớp hành động không trao lượt cho các động tác của bộ não trong lúc đầu
đèn đang bị giữ:

- `{"state":"held"}` khi đang giữ, kể cả lúc có người nói chuyện với đèn: SDK xếp trên việc nói;
- `{"state":"suspended"}` khi lần giữ đang chờ vì giọng nói giữ đèn đứng yên cho một người (care hold);
- `{"state":"free","why":...}` trong các trường hợp còn lại. `why` là lý do lần giữ trước kết thúc
  (lý do mất lease, `lapsed`, hoặc `gone` khi bên giữ đã đi), cho đến khi có lần giữ mới hoặc lease
  được trả lại (`{"state":"free"}`).

Khi đang `held`, Body bỏ mọi cử chỉ và chuyển động ở mức ưu tiên `conversation` trở xuống không phải của bên giữ (`replace` của `pai-control`), kể cả cái gật đầu của giọng nói và chuyển động `pai-act` gửi qua `body/move` (`dropped: pai-control holds it`). Cử chỉ của chính bên giữ vẫn chạy, cả lúc có người nói chuyện với đèn: SDK xếp trên việc nói (PM 12:04 trên #12464). Cử chỉ của bên giữ là `replace` mang tên `control:<client>`, và chỉ `pai-control` (hoặc chương trình của chính nhà phát triển trên đèn ảo) được dùng tên đó: phần nhận yêu cầu gỡ tên ấy khỏi yêu cầu của bên gửi khác, như skill hay bridge, nên `replace` của họ không bao giờ di chuyển thân đèn đang bị giữ. Yêu cầu của chính người dùng và của an toàn vẫn chạy.

`since_us` là lúc trạng thái ấy bắt đầu. Lần giữ quá hạn được báo `free`, `lapsed` ngay trong bước
hết hạn. Chủ đề này chỉ cho biết thân đèn có đang bị giữ hay không, không nói ai giữ. Chỉ
`pai-control` lấy lease này: ứng dụng SDK qua `pai-bridge` điều khiển thân đèn bằng `body/mood` và
`body/gaze` mà không lấy lease, nên lúc đó `body/lease` vẫn báo `free`. Không có bus thì không báo gì.

## Khi người bảo dừng (trên `act/request`; hợp đồng 0.57 và 0.151)

Khi người nói "dừng", hoặc bấm nút dừng, động cơ dừng ngay. `pai-gate` báo việc này trên
`act/request`, từ phán quyết loại `stop` của `pai-mind` hoặc từ cú bấm. Body chỉ nhận nó từ
`pai-gate.service`, qua datagram, không bao giờ từ giá trị đã lưu (`stop_in.rs`), và không chờ
`pai-act`, Voice hay bộ chọn. Ngay trong bước nhận được (`Asked::stopped`):

- **Cái đang chạy dừng ngay,** lui ra nhẹ nhàng, dù ai yêu cầu, trừ khi nó cho biết một người đã
  yêu cầu nó không sớm hơn lệnh dừng (`said_us` của nó so với của lệnh dừng, hợp đồng 0.122;
  `claims::ended_by_stop`). `body/move` mang thông tin đó; điều một cử chỉ hay động tác trên mood
  socket hoặc `body/request` nói về nó thì không được tin khi đến từ một chương trình. Vì thế nó kết thúc động tác của skill, của chính đèn, của cuộc
  trò chuyện hay của chính người đó. Chỉ động tác an toàn chạy tiếp. `act/progress` của nó là
  `cut`, lý do `stop`, do `person` (`body::STOPPED`).
- **Cái đang chờ bị bỏ,** theo cùng quy tắc, và cử chỉ được yêu cầu đúng bước ấy cũng vậy: `dropped`, lý do `stop`, do
  `person` (`body::STOP_DROPPED`).
- **Không có cử động lúc nghỉ trong 3 s** sau đó (`GateStop::HOLDS`), vì `pai-gate` giữ các hành
  động của chính đèn trong khoảng ấy. Hết 3 s, các cử động lúc nghỉ chạy lại.
- **Động tác bị dừng đứng lại ngay tại chỗ,** êm như khi tạm dừng, và giữ nguyên như thế trong 3 s ấy
  (`Asked::just_stopped`). Sau đó đèn mới từ từ về tư thế của nó, kể cả khi `gate/hold` còn kéo dài: nó kéo dài cho tới khi
  có người nói với đèn hoặc chạm vào đèn. Trước ngày 26/12 nó về ngay: còn chuyển động 5 đến 23 độ
  trong khoảng một đến ba giây sau lệnh dừng.
  Nếu trong lúc ấy có người nhờ đèn làm một động tác, đèn thôi đứng yên, về tư thế của nó rồi làm động tác đó.
- **Đèn vẫn sống:** hơi thở vẫn tiếp tục. Khi lệnh giữ sau khi dừng hết
  (xem dưới), đèn lại nhìn theo khuôn mặt.
  Dừng không có nghĩa là đứng đơ.

Mỗi lần dừng (theo `id`) chỉ được xử lý một lần. Body không có bus thì không nhận lệnh dừng nào và
chạy như trước. Trong một cảnh của đèn ảo, `pai-gate` chạy theo đồng hồ của cảnh, nên body đọc lệnh dừng
và lệnh giữ của nó theo đồng hồ ấy.

## Khi `pai-act` không còn (hợp đồng 0.151)

Khi `pai-act` đã tắt hoặc bị treo, không ai khác kết thúc được việc nó đã bắt đầu. Vì vậy khi `act/now`
quá 3 s (`pai_ipc::act_in`, `ActIn::left`), cái đang chạy dừng như khi có lệnh dừng, và cái đang chờ bị bỏ:
`act/progress` là `cut` hoặc `dropped`, lý do `act_gone`, không do ai (`body::ACT_GONE`). Động tác an
toàn vẫn chạy tiếp. Mỗi lần `pai-act` mất chỉ xảy ra một lần, và không xảy ra khi nó chưa từng có mặt.
Đèn vẫn sống, đứng lên hay gập xuống theo đồng hồ của chính nó.

## Khi `pai-act` chia lượt (`body/move`, `body/now`)

`stand_motion` cho biết bộ điều khiển đang nâng đèn, hạ đèn hay giữ nguyên độ cao. Khi đèn múa,
cánh tay vẫn có thể chuyển động trong lúc bộ điều khiển giữ nguyên độ cao. `pai-posture` vẫn
đo độ cao và chuyển động từ các khớp.

Khi cơ chế bảo vệ buộc đèn ngồi xuống, `arm_seat` trên `body/now` cho biết thời điểm, khớp
bị ảnh hưởng, nguyên nhân và cách đứng dậy. Đèn có thể tự đứng lên khi nguội hoặc cần người
giữ nhẹ miếng cảm ứng trên đầu. `head_hold_us` là thời gian giữ tính bằng micrô giây.
`pai-world` chuyển thông tin này cho bộ phận suy nghĩ để đèn giải thích một lần.

`pai-act` là nơi duy nhất chia lượt cho cái đầu, nên thân đèn chỉ kiểm tra và báo lại:

- **Kết thúc một động tác:** `{id, end: id của yêu cầu}` kết thúc đúng động tác ấy, chỉ khi bên đã yêu cầu nó gọi.
  Đang chạy thì `cut`, đang chờ thì `dropped`, lý do `withdrawn`. Đã xong rồi thì bị từ chối `over`.
- **Thay chỗ một động tác:** `instead` nêu id của động tác bị thay, hoặc null khi không có gì đang chạy. Thân đèn
  không so thứ hạng, chỉ xem đúng động tác ấy có đang chạy không. Đúng thì động tác mới chạy: hòa vào động tác cũ nếu
  nó đang trên đường về, còn không thì động tác cũ lui ra nhẹ nhàng trước (`cut`, lý do `replaced`). Nếu động tác của
  yêu cầu khác đang chạy thì cái mới bị bỏ, lý do `playing`. Nếu đèn đang nhìn người gọi tên nó thì bị bỏ, lý do `held`.
- **Chờ đèn đứng dậy:** động tác có `instead` chờ đến khi đèn đứng xong, không giới hạn 3 s; chỉ claim của nó
  kết thúc việc chờ. Nếu lúc này đèn không đứng được thì `failed`, lý do `not_standing`.
- **Đèn đổi độ cao khi động tác đang chạy** (có độ cao khác được yêu cầu trên `body/stand_asked`, hoặc hết thời gian đứng): động
  tác kết thúc là `cut`, lý do `not_standing`. Nếu đèn ngồi xuống vì một khớp tay bị quá tải, lệch hay nóng thì là
  `failed`, lý do `servo`. Trước đây cả hai đều được báo là `interrupted`.
- **Yêu cầu trước lệnh dừng:** `asked_at_us` là lúc yêu cầu được đưa ra. Yêu cầu có trước lần dừng cuối (`at_us` của lệnh dừng) bị bỏ, lý do `stop`. Yêu cầu cho biết lúc một người đòi nó (`said_us`) thì theo thời điểm ấy, so với `said_us` của lệnh dừng.
- **Bị từ chối ngay ở cửa:** ngoài câu trả lời còn có một kết thúc trên `act/progress`, `dropped`, cùng lý do.
- **Những điều một yêu cầu trên `body/move` có thể nói thêm:** `from` (contract 0.194), chỉ nhận từ `pai-act`, có tác dụng như trên mood socket và `body/request`: động tác của một máy tính hay một agent vẫn chạy tiếp khi đèn mới chỉ ngờ là nghe thấy lệnh dừng, và chiều cao đợi động tác của máy tính kết thúc.
- **`stand` và `fold`** (contract 0.119) đi qua `body/move` như mọi động tác và xong khi đèn đã tới nơi. Khi
  `pai-act` còn chạy, không đồng hồ nào của thân đèn tự gập đèn, dù điều gì đã làm đèn đứng dậy. Đèn giữ nguyên như vậy cho đến khi có `stand` hoặc
  `fold` khác, một động tác, có người gọi tên hoặc nói với đèn, hoặc an toàn của chính thân đèn. Khi thân đèn phải nằm
  xuống vì lý do riêng, `stand` kết thúc là `failed` kèm lý do. `act/now` quá 3 s (`pai-act` đã tắt) thì thân đèn lại theo
  đồng hồ của nó.
- **`body/now`** báo cái đang thật sự chạy, khi thay đổi và mỗi giây: `ask` là id của yêu cầu, hoặc `reflex` là
  `called` khi đèn nhìn người gọi tên nó, hoặc `other` là true khi một động tác đến bằng đường khác (cái gật đầu
  của giọng nói, động tác của ứng dụng). Kết quả của động tác luôn được báo trước khi `body/now` rời nó. Hướng nhìn
  cả cánh tay và cái nghiêng người được báo xong khi đã tới nơi, và vẫn được nêu ở đây cho đến khi không còn chạy.

## Khi các động tác bị giữ (`gate/hold`)

Đèn có thể nghe thấy âm giống "dừng" trước khi biết chắc từ đó là gì. Trong lúc chờ lời nói rõ,
`pai-gate` giữ động cơ: `gate/hold` có `move` (hoặc `all`) trong `scopes`. Body chỉ nhận nó từ
`pai-gate.service`, qua datagram, mỗi bước một lần (`gate_hold_in.rs`, `Asked::held_still`). Khi bị giữ:

- **Động tác của chính đèn tạm ngừng,** dừng lại nhẹ nhàng tại chỗ: động tác được yêu cầu ở mức cuộc
  trò chuyện trở xuống, và cử động lúc nghỉ.
- **Không động tác nào của chính đèn bắt đầu:** `dropped`, lý do `held` (`body::HELD_STILL`). Cái đang
  chờ thì chờ thêm.
- **Động tác do người hay chương trình (SDK qua `pai-bridge`, máy tính đã ghép qua `pai-control`) yêu
  cầu vẫn chạy,** và vẫn được bắt đầu: lệnh giữ chỉ áp dụng cho
  hành động của chính đèn. Lệnh dừng thật thì ngắt tất cả (ở trên). Động tác an toàn cũng chạy tiếp.
- **Nhưng khi đèn có thể vừa được bảo dừng thì tất cả đều chờ** (`why: "maybe_stop"`,
  `Asked::maybe_stop`; 26/12; `pai-gate` báo ngay khi `pai-stop` nghe thấy, 0.308): thứ người ta vừa yêu cầu chính là thứ họ có thể muốn dừng. Động tác do
  người hay chương trình yêu cầu tạm ngừng như của chính đèn, rồi chạy tiếp từ chỗ đó khi lời nói cho
  biết không phải lệnh dừng. Động tác được yêu cầu trong lúc ấy không bị từ chối mà bắt đầu sau đó.
  Chỉ động tác an toàn chạy tiếp.
- **Đầu ngừng nhìn theo khuôn mặt,** kể cả khi đang quay dở: đèn nghe "dừng" mà vẫn quay thì trông như
  không nghe thấy. Khi lệnh giữ hết, đèn quay nốt.
- **Đèn vẫn sống:** hơi thở vẫn tiếp tục.

Khi lệnh giữ hết, động tác đang tạm ngừng chạy tiếp từ chỗ đó, không chạy lại từ đầu. Nếu trong lúc
ấy một cuộc trò chuyện bắt đầu, cử chỉ của skill kết thúc như bình thường. Có tay chạm vào đèn thì
động tác của skill kết thúc ngay. Lệnh giữ có hiệu lực 3 s kể từ lần báo cuối, nên nếu `pai-gate`
chết giữa chừng, body được thả ra. `own` (đèn đang ngủ) không giữ động cơ.

## Giữ yên khi đèn trả lời

Theo phát hiện của PM trên #11876 (20/12): khi Voice đang nghĩ hoặc đang nói, Body giữ các cử
chỉ lấp chỗ của chính đèn: `acknowledge`, `curious`, cái gật đầu sôi nổi (`lively`) và cái quay
nhìn khi được gọi mà Voice yêu cầu qua socket mood như của chính nó (`conversation`, không nêu bên
yêu cầu; của skill, yêu cầu có quyền của người hay của máy tính ghép đôi thì không bao giờ bị giữ ở
đây) đều bị bỏ ngay khi được yêu cầu, báo `held: it answers` (`act/progress` là
`dropped`, lý do `held`). Trên đèn thử chính, một `curious` gặp lực cản đúng giây mà Voice tự cắt
câu trả lời của mình, vì tưởng tiếng động cơ là có người đang nói. Một cái gật đầu thường (cái gật
nhỏ theo giọng của chính đèn), cái lắc đầu cho câu "không" và cử chỉ do skill hay người yêu cầu vẫn
chạy như cũ (`body::held_while_answering`, kiểm thử `the_lamp_holds_its_own_fills_while_it_answers` và
`only_the_voices_own_fill_is_held_while_it_answers`).
Cử chỉ lấp chỗ đã chạy trước khi câu trả lời bắt đầu thì chạy hết.
Từ quy định 1 ngày 23/12, `pai-voice` không còn tự yêu cầu cử chỉ cho mỗi câu trả lời (gật đầu
với "yes", lắc đầu với "no", cử chỉ lấp chỗ trên mức năng lượng 1, `body_link.rs` `cue_for`): phần trả
lời của bộ não cũ đã rời khỏi giọng nói, và động tác hợp với lời đèn nói giờ do bộ não chọn qua
`pai-act`. Body vẫn giữ các luật trên cho cử chỉ đến từ socket.

## Điểm dừng được ghi nhớ và một lần thử (`ReachStop`)

Khi một khớp đầu hoặc đế dừng trước đích của chính nó hai lần trong một
phút tại cùng một chỗ, thân đèn ghi nhớ điểm dừng đó. Đích của khớp ở lại
phía bên này cho đến khi khớp được thấy đã vượt qua, cánh tay di chuyển,
hoặc hết thời gian ghi nhớ: dài bằng thời gian nó đã đứng ở đó, tối đa năm
phút (nếu nó đã bị tay xoay thì năm phút ngay từ đầu; #11876). Điểm dừng đó có thể không có thật: ngày
23/12, đầu của đèn thử nghiệm bị giữ ở 1.736 suốt năm phút và mười lần
`perk_up` liên tiếp không nhúc nhích, dù tối đó đầu đã lên tới 1.694.

Đầu tự dừng trước đích như vậy, không bị kéo ra xa đích và tải dưới giới hạn,
không được coi là có tay giữ: đèn không báo có tay, và một động tác được yêu
cầu lúc đó vẫn chạy từ vị trí hiện tại của đầu. Trong hai giây đó, và đến khi cử động ấy xong, đầu không
đi quá chỗ đã dừng, vì vật chặn có thể là một bàn tay.

Vì vậy, chuyển động đầu tiên muốn vượt qua điểm dừng được thử một lần, dù
là của đèn hay của ứng dụng. Nếu vượt qua được, điểm dừng bị quên. Nếu gặp
lại, nó được ghi nhớ ngay và trong thời gian đó không chuyển động nào khác thử
nữa. Các tư thế của chính đèn (tâm trạng, hướng nhìn) không thử. Ứng dụng
đang giữ thân đèn được thử một lần với mỗi hướng nhìn hoặc tư thế mới, chứ
không phải với tư thế đang giữ. Khi đèn đang kết thúc phiên chạy, hướng nhìn của ứng dụng không còn được tính: đầu trở về cùng lúc cánh tay gập.

## Hướng nhìn bằng cả cánh tay (`src/aim.rs`)

`pai_body::aim::aim` cho biết năm số đếm khớp nào hướng camera về một hướng: `across_deg` tính vòng từ phía trước đèn (dương là bên trái, như `look_left` xoay) và `up_deg` tính từ mặt phẳng ngang lên. Nó dùng mọi khớp, không chỉ khớp xoay đế và khớp gật đầu như cái nhìn hiện nay (PM 12:55 trên #12464). Đây là một hàm thuần: trong thân đèn chưa có gì gọi nó, một thay đổi sau sẽ nối nó vào chỗ thân đèn nhìn.

- **Động học** là mô hình của luật chống đổ (`deploy/lamp-4ace/lean-first-software.json`): mỗi số đếm là một góc quanh điểm giữa của servo.
- **Trục camera** là trục +x của đầu (động học của Brain Loop, c7981887047). Ở tư thế đứng, camera nhìn lên 15°, nên mặt người ngồi nằm trong khung hình cao 62,5°, như bộ nhìn vẫn tìm thấy mặt ở đó. Chỉ xoay khớp lăn thì khung hình lia ngang, độ cao thay đổi không quá 3°, như bài thử trên máy đã thấy. Tư thế `desk` của V1 nhìn xuống 41°.
- **Giới hạn khớp** là của V1, bằng số đếm theo ID servo 1..5 (`aim::STOPS`): đế 847 đến 3.275, vai 2.007 đến 3.419, khuỷu 1.823 đến 3.624, lăn 1.148 đến 2.727, gật 1.553 đến 2.725. Số của V1 là phần trăm của dải đã hiệu chỉnh, không phải độ (bảng của Mood, c7981443745, khớp với #12611).
- **Chống đổ:** cái nhìn là của chính đèn, nên ngả ra sau không quá 16 mm và lệch khỏi trục đế không quá 18,7 mm (85% của 22 mm của V1, như các clip riêng của thân), chừa 0,25 mm. Nhờ vậy mọi khung hình của một cái nhìn cả cánh tay đều cách xa mức 22 mm mà thân từ chối động tác khi chơi, kể cả từ tư thế đứng thật: khi giữ trong tầm của một cử chỉ, hướng nhìn bàn từng dừng ở 21,7 mm và bị từ chối.
- **Đèn chạm vào chính nó hay mặt bàn:** mọi tư thế phép tìm đi qua đều là tư thế mà lưới của bản quét CAD coi là an toàn (`crate::collide`), xét ở đúng góc quay của đế (24 trong 605 dáng tay bị chạm của lưới chỉ chạm ở một số góc quay) và theo số đếm nguyên (giới hạn lăn của đầu nằm quá ±69° đã quét 0,04°, nên lấy số đếm nguyên an toàn gần nhất). Bản kiểm tra CAD của Brain Loop cho hướng nhìn cũ (#12717) thấy 32 trong 396 hướng có đầu chạm đế hoặc mặt bàn: mọi hướng nhìn gần, và các hướng 150° đến 180° vòng ra sau, từ 80° xuống đến 20° lên. Quy tắc của lưới bắt cả 32. Hướng nào mà các tư thế an toàn đều chỉ lệch hơn thì được ngắm gần nhất có thể. Trường `clear` của `Aim` cho biết bản quét coi tư thế là an toàn. Nó chỉ sai khi phép tìm không thấy tư thế an toàn nào, và khi đó bên chơi hướng nhìn ghi vào nhật ký hoặc từ chối nó. Mọi hướng mà các bài kiểm thử thử đều an toàn, từ 80° xuống đến 70° lên.
- **Dáng:** trong các tư thế cách hướng tốt nhất không quá 2°, chọn tư thế gần nhất với các tư thế ngắm của V1 hoặc tư thế đứng, đế quay về hướng nhìn và đầu thẳng với nó. `close: true` chọn camera thấp nhất, để đọc một trang giấy, đế vẫn giữ gần thẳng: độ cao tính theo bước 5 mm, và trong các camera thấp như nhau thì chọn đế gần thẳng nhất. Khi một bước về dáng của V1 bị từ chối (một dáng có thể nằm ở chỗ đèn chạm chính nó), vẫn thử riêng việc quay đế về thẳng.
- **Đạt được:** nhìn thẳng xuống bàn (88°, camera cao 23 cm; với `close` cũng 23 cm, đế thẳng: 12 đến 16 cm như trước thì đầu chạm đèn hoặc mặt bàn), ngang phía trước, 90° trái hoặc phải, 150° trái và 143° phải, 30°, 60° và thẳng lên trần: đều trong 0,2°. Phía sau 28° hướng lên: trong 9°, vì đế dừng ở dải đã hiệu chỉnh của V1 và đầu chỉ đi tới chỗ bản quét coi là an toàn. Giữ an toàn làm các hướng nhìn ra sau kém đi: trong 420 hướng (mỗi 10° một vòng, từ 80° xuống đến 20° lên, và một hướng nhìn gần mỗi 30°), 58 hướng lệch thêm hơn 0,5° so với trước, 49 hướng lệch hơn 2° (trước là 2), đều từ 150° đến 180° vòng ra sau: ngang và thẳng phía sau lệch 27°. Biên của lưới cũng bắt một số tư thế an toàn (Brain Loop: 20 trong 364 hướng an toàn); kiểm tra chính tư thế (các khối cầu của #12717) sẽ trả lại một phần. Các con số milimét là của luật chống đổ V1 trên khối lượng ước tính của V1; nghiên cứu an toàn lúc 16:00 sẽ thay chúng.
- **Trong tầm với hiện tại của thân** (`aim::aim_within(look, base)`): cùng phép ngắm, với góc quay của đế giữ trong một dải số đếm, như tầm quay riêng của thân hai bên vị trí gốc khi bản đồ tầm với của đèn chưa phủ góc quay (480 số đếm, 42°, #12607). Hướng nhìn trong dải thì giống như với toàn bộ giới hạn. Vượt dải, đế dừng ở đầu dải, cánh tay và khớp lăn của đầu làm phần còn lại: với ±480 quanh 2.048, 60° và 90° bên trái đạt trong 0,1° và 0,5°, nhìn xuống chếch một bên trong 0,1°. 150° bên trái, trước đây ngả ra sau qua đế, nay nhìn cao 33°: các tư thế gần hơn có đầu chạm đế. Dải vượt giới hạn bị cắt về giới hạn. `aim` là `aim_within` với toàn bộ giới hạn của đế.
- **Giữ mọi khớp, và bảy hướng nhìn thành động tác** (`aim::aim_inside(look, spans)`, `aim::frames(look, pose, spans)`): `aim_inside` giữ mỗi khớp trong một dải số đếm, tầm với mà thân cho một động tác từ tư thế hiện tại, và bắt đầu từ các tư thế của lưới nằm trong dải. `aim_within` là `aim_inside` chỉ thu hẹp dải của đế. `aim::MOVES` đặt tên bảy hướng nhìn cả cánh tay, năm theo kiểu các tư thế đặt sẵn của V1 và hai ở giữa chúng: `aim_desk` (xuống 88°, từ gần), `aim_user` (lên 15°, vào mặt người), `aim_wall` (lên 25°), `aim_left` và `aim_right` (45° mỗi bên, ngang), `aim_up` (lên 50°) và `aim_down` (xuống 35°, phía trước đèn; 0.197). `frames` biến một hướng thành động tác thân chơi từ `pose`: độ lệch so với tư thế, bước 100 ms, vào êm (mượt ở hai đầu, ít nhất 1 s, trung bình bằng nửa tốc độ nhanh nhất của mỗi khớp), giữ 3 s để mắt lấy một khung hình đứng yên, rồi về êm. Một động tác mới hơn có thể thay chỗ từ lúc nó tới nơi (`hand_over_at_ms` là lúc đường vào kết thúc): phần giữ dành cho hướng nhìn không có gì theo sau. `frames_from` bắt đầu một hướng nhìn từ chỗ hướng nhìn trước đang giữ đèn. Từ tư thế đứng với toàn bộ giới hạn, `aim_desk` mất 7,3 s, `aim_user` và `aim_wall` 5 s, `aim_left` và `aim_right` 7 s; cả năm đều giữ giới hạn của một động tác vẽ, và mọi khung hình của mỗi động tác đều là tư thế bản quét coi là an toàn (`aim_desk` cũ có 43 trong 63 khung ở ô bị chạm). Giữ trong tầm động tác hiện nay (đế 480, vai và khuỷu 350, lăn 200, ngẩng 220 lên và 80 xuống), hướng nhìn bàn thiếu khoảng 45° và 60° sang bên thiếu khoảng 5°: tầm với mà vòng chạy cho quyết định hướng nhìn bàn. Các tên đến `body/move` cùng phần của vòng chạy (dải trực tiếp và cách giữ).
