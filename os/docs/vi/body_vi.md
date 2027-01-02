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

**Servo của đầu cũng có chốt chặn tương tự, trên mọi đèn đã đọc dải của servo** (`own_ranges`): mục tiêu của đầu hoặc
đế được giữ trong cửa sổ riêng của khớp ngay tại chỗ nó được tạo ra (`head_window`), vì mục tiêu vượt cửa sổ bị từ
chối khi ghi, và việc đó kết thúc cả lượt chạy, buông cánh tay ra. Chuyện này đã xảy ra trên một đèn thật ngày 24/12,
khi một động tác đòi đầu nghiêng quá cửa sổ 4 đơn vị. Động tác được gửi tới có khung hình nào, tính từ chỗ đầu đang ở
lúc bắt đầu, nghiêng đầu quá cửa sổ về một trong hai phía hoặc cúi quá cửa sổ thì bị bỏ cả động tác và được báo
(`dropped: past this lamp's reach, its head servo's own window`; `reach` trên `robot/outcome`). Khớp được thấy nằm
ngoài cửa sổ vẫn được quay về phía cửa sổ, còn khớp bị tay ấn quá đầu dải của servo thì được giữ ở đầu dải đó
(`hold_at`), dù đèn đang đứng, đang thức dậy hay đang nghỉ.
Mọi mục tiêu được ghi khi mô-men đang bật đều được giữ trong cửa sổ của khớp tại một chỗ duy nhất (`bound_head`), và
được báo một lần mỗi khi bắt đầu bị cắt (`... is past its window ...: written as ...`), nên lớp chặn cuối không còn
kết thúc lượt chạy vì một mục tiêu của đầu vượt cửa sổ; nó vẫn làm vậy với cánh tay và với số đếm vượt quá bộ mã hoá.
Sau khi đèn sụp xuống, lúc mô-men của đầu đang tắt, một khớp chỉ được giữ lại ở đầu dải nếu nó vượt không quá 12 đơn
vị; xa hơn thì bị từ chối như trước. Lúc khởi động vẫn như cũ.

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

## Đỡ tay đèn khi gặp lỗi

Với cấu hình đứng, nếu ngắt cả vai và khuỷu cùng lúc khi tay đèn đang giơ,
tay có thể lật ra sau. Khi gặp lỗi, bộ điều khiển đọc lại các khớp và gập
tay bằng động cơ nếu có thể. Nếu vai mất lực, động cơ khuỷu đưa khuỷu xuống.
Nếu khuỷu mất lực, vai tiếp tục đỡ cho đến khi thấy khuỷu đã hạ.

Nếu sau ba giây chờ vẫn chưa xác nhận được khuỷu đã hạ, các khớp còn đỡ
tay tiếp tục giữ lực (`kept_holding`). Lần khởi động sau sẽ thử gập lại.
Cách này không bảo vệ được tay khi mất điện toàn bộ. Xem mục
[Supporting a raised arm on a fault](../body.md#supporting-a-raised-arm-on-a-fault).
