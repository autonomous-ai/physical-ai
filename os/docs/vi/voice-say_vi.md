# Yêu cầu đèn nói qua bus

[English](../speaking-first.md#asking-on-the-bus-10152)

Khi dịch vụ nói và bus đang chạy, tác vụ `voice/say` (`pai_msgs/Say`)
nhận một câu qua [dịch vụ riêng tư](bus-services_vi.md). Dùng
`pai_bus::action::Client::new_private` và giữ nguyên mã lần gọi khi thử lại.
Ví dụ về nội dung yêu cầu
`{"skill":"timer","text":"Hết giờ rồi.","priority":6,"expires_in_ms":30000}`.
Nhân hệ điều hành xác định dịch vụ và người dùng gửi yêu cầu. Tác vụ nhận
ghi chú, văn bản (kể cả lời đọc nguyên văn và lời của kỹ năng tự tạo),
trích dẫn và câu trả lời của trợ lý. Lệnh điều khiển, tệp âm thanh và luồng
âm thanh vẫn đi qua socket. Các chương trình hiện có vẫn dùng `say.sock`
kể cả khi tác vụ không khởi động được.

Hai đường dùng chung giới hạn 16 yêu cầu, hàng đợi, thứ tự ưu tiên, quy
tắc và loa. Bên gửi nhận mã yêu cầu trong phản hồi riêng khi được chấp nhận.
Trạng thái công khai liệt kê các mã đang xử lý. Sự kiện `begun` ghi thời điểm
bắt đầu lượt nói (`at_us`), có thể sớm hơn âm thanh đầu tiên. Kết quả là
`succeeded` khi đã nói, `cancelled` khi đã dừng theo yêu cầu của bên gửi,
hoặc `failed` kèm mã lý do cố định. Sự kiện công khai không chứa lời nói hay
văn bản lỗi tự do. Chỉ dịch vụ và người dùng đã gửi mới có quyền hủy.
Giọng nói chờ hàng đợi hoặc loa kết thúc trước khi xác nhận đã dừng.
Yêu cầu mà lần gọi còn dưới 20 ms khi giọng nói đọc tới bị từ chối với
`too_late`, và không có gì được nói: nếu không, phản hồi có thể tới bên gửi
sau khi bên gửi đã thôi chờ, khiến bên gửi không có mã yêu cầu để hủy trong
khi câu vẫn được nói. Bus trả lời một lần gọi trong khoảng 0,1 ms
([bus.md](../bus.md)). `pai-body`, `pai-seen` và `pai-cloud` cho mỗi yêu
cầu 5 giây; `pai-mind` cho câu đầu của một khoảnh khắc thời gian còn lại
của khoảnh khắc đó cộng 150 ms, và mỗi câu sau 3 giây.

**Yêu cầu Brain v3** (chỉ trên `first/brain-v3`; mục
[an ask, a claim, an outcome](../brain-v3-contract.md#an-ask-a-claim-an-outcome)
của hợp đồng). Một yêu cầu còn có thể mang `cause` (một mã, hoặc null) và
`claim` (`pai_msgs::Claim`: `source`, `priority`, `clock_id`, `until_us`).
Mã của yêu cầu là mã lần gọi của nó. Yêu cầu không mang cả hai là yêu cầu
như hiện nay: được nhận, xếp hàng và trả lời đúng như trước, và không có gì
được đăng lên `act/progress`. Giọng nói kiểm tra yêu cầu Brain v3 ngay khi
nhận, như `pai-body` kiểm tra `body/move`:

- mã lần gọi và `cause` là mã hợp lệ, và `source` của claim là một mã;
- claim nằm trong mức ưu tiên của bên gửi, theo dịch vụ mà nhân hệ điều
  hành xác định, như `pai-body` nhận claim: `pai-mind` tới `conversation`,
  hoặc `person` kèm `cause` (câu người đó nói với đèn); `pai-skills` tới
  `skill`; `pai-controls`, phần nói thay một người, mọi mức. Không dịch vụ
  nào khác mang claim. Phần thứ ba mà hợp đồng cho phép nói `person`, cầu
  nối của ứng dụng, chưa được gọi tên bằng một dịch vụ, nên chưa nhận từ
  dịch vụ nào;
- claim theo đồng hồ của lần khởi động này và có hiệu lực từ bây giờ tối đa
  30 giây.

Nếu không, yêu cầu bị từ chối với `invalid_ask_id`, `invalid_cause`,
`invalid_claim`, `person_not_allowed`, `person_needs_cause`,
`claim_not_allowed`, `claim_other_clock`, `claim_expired` hoặc
`claim_too_long`, và không có
kết quả nào được đăng. Claim không cho câu nào chen hàng và không cắt câu
nào. Câu của nó phải bắt đầu trước `until_us`, nếu không thì kết thúc là
`expired`. Yêu cầu có claim thấp hơn một claim mà câu khác đang giữ bị từ
chối với `outranked`. Yêu cầu không có claim không nhường yêu cầu nào, như
trước.

**Bị cổng giữ lại.** Giọng nói tuân theo `gate/hold`
([what a hold holds](../brain-v3-contract.md#what-a-hold-holds)) ngay tại cửa
này: yêu cầu mà cổng giữ thì không được nhận. Nó bị từ chối với `held`, và
yêu cầu Brain v3 được báo `dropped`, với `why: "held"` và `by: "pai-gate"`,
như `pai-actions` và `pai-skills` kết thúc một việc bị giữ. Việc một lệnh
giữ giữ những gì là do `GateHold::holds` quyết định; giọng nói chỉ nói câu
đó là của ai, và đầu ra của nó là lời nói, nên `own`, `all` và `speak` giữ
nó, còn `move` và `light` thì không (`say/action/gate.rs`):

| Câu của ai | Ai, theo dịch vụ mà nhân hệ điều hành xác định | Bị giữ? |
|---|---|---|
| Của một người | `pai-cloud` và `pai-control` (ứng dụng), các phần của chính giọng nói, hoặc claim ở mức `person` từ `pai-mind` (câu người đó nói với đèn) hay `pai-controls` | không bao giờ |
| Còn nợ | `pai-seen` (câu nói lại khi người dùng đồng ý) | không bao giờ |
| Đã được cân nhắc | `pai-skills`, phần cân nhắc mỗi lần chạy trước khi bắt đầu, và `pai-mind` ở mức `skill`, mà lựa chọn đã cân nhắc lệnh đi của nó | không cân nhắc lại ở đây |
| Của chính đèn | mọi bên khác: câu báo ngồi nghỉ của `pai-body`, `pai-mind` ở mọi mức khác | bởi `own`, `all` hoặc `speak` |

Lệnh giữ được đọc mỗi khi đọc một yêu cầu, trên luồng riêng của tác vụ: một
lần đọc một chủ đề được giữ, không bao giờ trên đường nói. Lệnh giữ đã hết
hạn (cổng nói lại mỗi giây, và nó có hiệu lực 3 giây), không đọc được, hoặc
không phải do `pai-gate` nói thì không giữ gì, nên đèn không có cổng vẫn nói
như hiện nay. Câu trả lời cho câu một người nói đi qua cửa trò chuyện và
lượt nói, không bao giờ qua cửa này, nên không lệnh giữ nào chạm tới nó.
Socket (`say.sock`) giữ nguyên: không thể phân biệt các bên gọi nó theo dịch
vụ (`pai-skills` và các add-on dùng chung một người dùng). Các câu của chính
đèn trên socket đến từ `pai-skills` và các add-on nó chạy, mà nó đã cân nhắc
trước; các câu còn lại là của một người hoặc còn nợ (của phần cài đặt, của
ứng dụng, lần đứng dậy đầu tiên của một đèn được chuyển sang, câu nói lại khi
người dùng đồng ý). Các
câu của chính giọng nói là của một người hoặc còn nợ (ngôn ngữ chọn trong
ứng dụng, câu của một kỹ năng tự làm, tên của một lần chạy), trừ lời nhờ giúp
của thân đèn, nói một lần khi thân đèn buông. Câu đó vẫn được nói như hiện
nay cho tới khi PM quyết định nó là của chính đèn hay là một lời cảnh báo.

Mỗi yêu cầu Brain v3 đã được nhận kết thúc bằng đúng một kết thúc trên `act/progress`
(`who: voice`, `what: say`, kèm `ask` và `cause` của nó), đăng với nguồn của
giọng nói. Yêu cầu bị `outranked` cũng được đăng một lần, như hợp đồng yêu
cầu:

| Kết thúc thế nào | `outcome` | `why` | `by` |
|---|---|---|---|
| Nói trọn | `did` | | |
| Bị dừng sau khi đã bắt đầu | `cut` | mã của lần dừng, như `user_interrupted` hoặc `ended` | `person` khi người nói chen vào |
| Bên gửi hủy | `dropped` khi còn chờ, `cut` khi đã bắt đầu | `cancelled` | `source` của claim |
| Bị từ chối sau khi đã nhận | `dropped` | `muted`, `paused`, `held` (lúc tạm giữ), `speaking`, `answer_owed` và các mã tương tự | |
| Không bắt đầu kịp, hoặc claim hết hạn trước | `dropped` | `expired` | |
| Bỏ qua, không nói | `dropped` | `someone_talking`, `turned_away`, `stayed_quiet` | |
| Thấp hơn một claim đang được giữ (không nhận) | `dropped` | `outranked` | `source` của bên giữ |
| Bị cổng giữ (không nhận) | `dropped` | `held` | `pai-gate` |
| Giọng nói dừng mà không báo kết thúc | `failed` khi đã bắt đầu, nếu không thì `dropped` | `unavailable` | |
| Tác vụ nói dừng | `failed` khi đã bắt đầu, nếu không thì `dropped` | `stopped` | |

Câu mà yêu cầu đó phát không qua mô hình (lời nguyên văn, câu có sẵn trong
bộ nhớ đệm) ghi tên yêu cầu trên `voice/line` (`ask`, mã lần gọi), nên cầu
nối của `pai-world` để giọng nói tự báo kết quả và câu chỉ được đếm một
lần. Ghi chú hoặc văn bản mà mô hình diễn đạt cho nó đi ra như một câu trả
lời, và chưa ghi tên yêu cầu nào. Mọi câu khác không ghi tên yêu cầu.

`why` luôn là một mã cố định, không bao giờ là một câu hay lời đã nói. Kết
quả đi qua một hàng đợi 64 chỗ tới một luồng riêng, nên cả đường nói lẫn
luồng của tác vụ đều không chờ bus. Kết quả không vừa hàng đợi được đếm và
ghi lại. Nếu giọng nói bị sập hoặc bị buộc dừng, không yêu cầu đang mở nào
được báo kết thúc: bên gửi thấy yêu cầu biến mất khỏi `voice/say/status`, và
câu còn nợ được yêu cầu lại, như mục "What must not be lost" của hợp đồng.
Kiểm thử: `say::action::tests`.

## Câu trả lời chờ một quãng ngắt, không chờ im lặng

Dòng nguyên văn có `answers` của `pai-mind` (câu trả lời cho lời một người)
bắt đầu khi không còn câu nào đang mở và 0,3 giây không nghe ai nói; nó được
chờ tối đa 8 giây. Lời khác của lamp vẫn cần trọn một giây không ai nói.
Ngày 23/12 trong phòng có người nói liên tục, giây im lặng đó không đến và
mọi câu trả lời đều hết hạn (`expired`).
