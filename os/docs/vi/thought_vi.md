# Tóm tắt trong ngày của pai-thought

Khi tổng dung lượng các dòng ghi nhận và phản hồi vượt 24.000 byte UTF-8, một yêu cầu chạy
nền tạo bản tóm tắt từ bản trước và các lượt trao đổi, trừ bốn lượt mới nhất. Yêu cầu nền
tiếp theo gửi phần mở đầu, bản tóm tắt mới và các lượt được giữ lại để làm nóng bộ nhớ đệm
của cùng mô hình. Luồng bỏ qua lời đáp này và không chờ hai yêu cầu để bắt đầu bước tiếp theo.
Việc dùng lại bộ nhớ đệm tùy thuộc máy chủ mô hình.

Giữa hai bước, khi không có thay đổi mới hoặc đang chờ, luồng chỉ thay phần lịch sử đã tóm
tắt và giữ mọi lượt phát sinh sau đó. Mỗi yêu cầu có tối đa 30 giây. Nếu yêu cầu thất bại,
lời đáp trống hoặc bản tóm tắt dài hơn 4.096 ký tự, luồng giữ nguyên lịch sử và chỉ thử lại
khi lịch sử có thêm một lượt. Luồng hủy công việc đang chờ khi đèn ngoại tuyến, ngủ, thay
phần mở đầu hoặc nhận yêu cầu quên.
