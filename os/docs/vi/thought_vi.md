# Tóm tắt trong ngày của pai-thought

Khi tổng dung lượng các dòng ghi nhận và phản hồi vượt 24.000 byte UTF-8, một yêu cầu chạy
nền tạo bản tóm tắt từ bản trước và các lượt trao đổi, trừ bốn lượt mới nhất. Yêu cầu nền
tiếp theo gửi phần mở đầu, bản tóm tắt mới và các lượt được giữ lại để làm nóng bộ nhớ đệm
của mô hình. Luồng suy nghĩ bỏ qua lời đáp của yêu cầu này. Khi không có bước nào đang chạy
và không có thay đổi mới, luồng chỉ thay phần lịch sử đã tóm tắt. Mọi lượt trao đổi phát sinh
trong lúc chờ hai yêu cầu đều được giữ lại.

Mỗi yêu cầu có tối đa 20 giây. Nếu yêu cầu thất bại, lời đáp trống hoặc bản tóm tắt dài hơn
4.096 ký tự, luồng giữ nguyên lịch sử và chờ 30 giây trước khi thử lại. Khi đèn ngủ hoặc
ngoại tuyến, luồng hủy công việc đang chờ. Việc dùng lại bộ nhớ đệm tùy thuộc máy chủ mô hình.
