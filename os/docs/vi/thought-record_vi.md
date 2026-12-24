# Đọc bản ghi suy nghĩ

`pai-thought` phân tích toàn bộ phản hồi của mô hình trước khi chuyển hành động
đi. Chín nhãn câu trả lời là `seeing`, `listening`, `the people`, `the mood`,
`awareness`, `thought`, `habits`, `action selection` và `learning`. Câu trả lời
bị bỏ qua sẽ để trống. Phải có ít nhất một nhãn câu trả lời. Trình phân tích
chấp nhận lời dẫn không có nhãn, khối mã, số thứ tự, dấu đầu dòng, nhãn in đậm
và khác biệt chữ hoa, chữ thường. Dấu câu trong câu trả lời được giữ nguyên.

Chỉ mục `actions` ở cuối mới có thể yêu cầu thực hiện hành động. Nếu thiếu mục
này, mục trống hoặc ghi `actions: nothing`, `actions: none` hay `actions: []`,
đèn sẽ nghỉ. Mỗi hành động có dạng `- kind: what`, có thể kèm một đối tượng
JSON ở cuối. Hành động đầu tiên có thể nằm cùng dòng với tiêu đề. Bảy loại là
`body`, `light`, `skill`, `talk`, `task`, `note` và `intention`. Mỗi
bước có tối đa tám hành động. Riêng body, light và talk mỗi loại chỉ được
xuất hiện một lần. Hành động `talk` nêu ý cần nói. `pai-mind` chọn lời. Nếu có
hành động `voice`, trình phân tích từ chối toàn bộ bản ghi.

Đầu vào tối đa 32 KiB. Mỗi câu trả lời và nội dung mỗi hành động tối đa 480
byte UTF-8. Câu trả lời dài được cắt ở ranh giới ký tự. Hành động quá dài bị từ chối. Đối tượng tham số có tối đa tám khóa hợp lệ theo quy tắc mã và
chiếm tối đa 1.024 byte JSON viết gọn. Nếu gặp loại lạ, nhãn câu trả lời trùng
lặp, lệnh nghỉ kèm hành động, tham số sai hoặc vượt giới hạn, trình phân tích
từ chối toàn bộ bản ghi. Nhật ký ghi lý do cố định, không chứa lời của mô hình.

Các phản hồi giả lập của lần thử 3 chỉ kiểm tra phần câu trả lời. Dù mục
`action selection` mô tả cử động hay trích dẫn lời nói, mục này không tạo ra
hành động.
