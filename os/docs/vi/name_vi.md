# Chọn mô hình nhận biết tên gọi cho từng robot

Khi khởi động, `pai-name` đọc `melspectrogram.onnx` và `embedding_model.onnx`
từ thư mục `--models`. Mặc định chương trình dùng `name.onnx` trong cùng thư
mục. Dịch vụ trên đèn vẫn dùng mặc định này. Đổi tên hiển thị của robot
không làm thay đổi câu gọi.

Để dùng câu gọi khác, truyền một lần `--name-model` với đường dẫn tuyệt đối
đến tệp ONNX đã huấn luyện. Chỉ mô hình cuối thay đổi. Mô hình nhận đầu vào
float32 `[1,16,96]` và trả về một điểm trong khoảng `[0,1]`. Khi kiểm tra
ngoại tuyến, đặt tùy chọn trước các tệp âm thanh.

Nếu không truyền `--bus-root`, `pai-name` đọc `PAI_BUS_ROOT`, mặc định là
`/run/pai-bus`. Khi đèn thức và micrô được phép thu âm, `pai-sound`
gửi âm thanh từ micrô trên đầu đèn qua `mic2/audio` cho `pai-name`.

    pai-name --models /opt/pai/name/models --name-model /opt/robot/call.onnx
    pai-name check /opt/pai/name/models --name-model /opt/robot/call.onnx sample.wav

Chương trình tải mô hình và kiểm tra bằng âm thanh im lặng một lần khi
khởi động. Nếu tệp đã chọn bị thiếu hoặc không hợp lệ, chương trình thoát
với mã 1 và không dùng lại mô hình mặc định. Đường dẫn tương đối hoặc tùy
chọn lặp lại khiến chương trình thoát với mã 2.

Khi chương trình bị chậm, `ago_ms` tính cả thời gian âm thanh nằm chờ, nên
tên gọi được gắn đúng câu đã nói. Dòng nhật ký mỗi phút kết thúc bằng
`behind_ms`, lần chờ lâu nhất trong phút.

`pai-name` nhận lời đèn đang nói từ `pai-speak` qua `voice/saying` và đối chiếu
với thời điểm phát âm thanh mà `pai-sound` báo qua `speaker/played`
(`src/own.rs`, dùng chung với `pai-stop`). Tên gọi nghe được đúng lúc đèn tự
nói "Hey Lamp", "Hi Lamp", "Hello Lamp" hoặc "Lamp ơi" không được báo trên
chủ đề nào; nhật ký ghi `its own name`.

[Xem tài liệu tiếng Anh](../name.md)

Với `--step-ms 10`, tám lưới bước dùng chung phần việc của
`embedding_model.onnx` (`embed.rs`). Mô hình gồm các lớp tích chập không đệm
theo thời gian, và cứ tám khung lại cho một embedding. Mỗi lưới chạy mô hình
theo dòng cho riêng mình (`Net`), mỗi khung vào chỉ tính các hàng mới. Các
hàng đã tính được giữ chung (`Shared`) cùng với chính các hàng đầu vào của
nó; lưới nào đến với đúng các hàng đầu vào đó thì lấy lại, không tính nữa.
Khi có tiếng nói cạnh khoảng gần như im lặng, khung của các lưới có thể khác
nhau. Khi đó lưới ấy chỉ tính lại các hàng nằm trên khung khác, nên mọi điểm
số vẫn như khi chạy cả mô hình, chỉ lệch do làm tròn (dưới 0,0001).

Các lớp được đọc từ chính tệp mô hình. Khi tải, kết quả được so với mô hình
chạy nguyên khối. Nếu sai lệch quá 1 phần 10.000, mọi lưới chạy cả mô hình
như trước, và dòng khởi động ghi `embedding=whole(...)`. Trên Mac 3, một bản
thu văn phòng nhiều tiếng nói mất 2,0 ms mỗi bước (trước đó 4,5), bản thu yên
tĩnh vẫn 1,7 ms, và mọi dòng kết quả giống hệt. Dòng `last minute:` đếm
`rows_worked_in_all=` (hàng đã tính) và `rows_shared_in_all=` (hàng lấy lại
từ lưới khác).

## Khi đèn ngủ

Khi được bảo đi ngủ, bằng lời hay bằng tay, đèn chỉ còn nghe tên của mình ([0.521](../contract/0.521.md)). Lúc đó `pai-sound` phát
âm thanh của micrô trên `mic2/sleep_audio`, chỉ cho riêng `pai-name`, và không phát gì trên `mic2/audio`. `pai-name` nghe cả hai, với
cùng mô hình và cùng ngưỡng. Khi nghe thứ gì giống tên mình (từ 0.6) sau lúc đi ngủ, `pai-gate` chỉ mở tai: có
phải đèn được gọi hay không thì câu nói cho biết, như lúc thức. Những gì được nói trước đó chỉ `pai-name` có. Nó giữ 6 giây mới nhất
khi đèn ngủ, và khi tai mở, nó đưa cho `pai-hear` một lần phần âm thanh từ 1,5 giây trước dấu hiệu đầu tiên của tên
(`hearing/its_name`, [0.543](../contract/0.543.md), `src/asleep.rs`). Nếu một bàn tay đánh thức đèn thì không ai được biết đèn đã ngủ
qua những gì. Khi thanh trượt đóng hoặc có
người tắt tiếng đèn, không có âm thanh nào ở cả hai nơi.
