# Bộ đếm trong báo cáo (#6256 F8)

> Trình cập nhật `lamp-update` giữ nguyên tên chương trình, đường dẫn và các biến riêng.

Bản tiếng Việt của mục "Report counters" trong [cloud.md](../cloud.md); nếu
hai trang khác nhau, bản tiếng Anh đúng.

Cho bảng số liệu theo vùng B10 của Backend (đèn ở Trung Quốc so với phần còn
lại): một trường thêm vào dưới `lamp-report/1`, `metrics`, trên báo cáo sức
khoẻ, theo đúng dạng Backend đăng trên #6256 (12/11, cùng khối `mqtt` của
Twelve).

Bản phát hành hiện tại không gửi trường `metrics`. Biến `PAI_REPORT_COUNTERS`
không có tác dụng: bộ đếm của dịch vụ đám mây và bộ đếm Wi-Fi khi thiết lập
đều tắt. Thời gian đèn trả lời không nằm trong đó (bỏ ra ngày 26/12/2026,
#12992: những gì đèn của khách gửi về là lời đồng ý của họ, cho những gì họ
đã được kể lúc đó).

Ví dụ và quy tắc thu thập bên dưới mô tả cách xử lý khi các bài kiểm thử bật
bộ đếm. Báo cáo vẫn cần người dùng đồng ý và phải qua cả ba cổng. Bộ đếm
chỉ chứa số. Máy chủ phân nhóm theo vùng.

```json
"metrics": {
  "ota_download_s": {"edges": [30,60,120,300,600], "counts": [0,1,0,0,0,0]},
  "wifi_setup": {"attempts": 2, "ok": 1, "fail_password": 1, "fail_no_ip": 0, "fail_other": 0},
  "mqtt": {"transport": "tcp", "reconnects": 0, "tcp_fail": 0, "wss_switches": 0}
}
```

Một giá trị nằm ở ô đầu tiên có mốc lớn hơn nó; vượt mốc cuối thì vào ô
cuối. Khối không có gì thì bỏ ra; `mqtt` luôn có, toàn số 0 khi không có gì
hỏng.

| Khối | Đo bởi | Đến `pai-cloud` bằng cách nào |
|---|---|---|
| `ota_download_s` | bước `fetching` của `lamp-update`: từ `step_started_at_unix_ms` của nó tới của bước kế tiếp trong cùng một vòng; vòng kết thúc ngay trong `fetching` (tải hỏng) không được đếm | `update/status`, đọc mỗi giây khi có lời đồng ý (`counters::Fetching`) |
| `wifi_setup` | lần join của `pai-setup` (`wifi::join`): `ok`, `fail_password` (`wrong_password`), `fail_no_ip` (`no_dhcp`), `fail_other` (mọi lý do khác) | tổng cộng dồn trong `/etc/pai/setup/wifi-setup.json` (0644, bị xoá khi reset), do `wifi_counts::count` ghi trong bài kiểm thử. Khi thiết lập, `wifi_counts::on()` trả về false |
| `mqtt` | kết nối của chính `pai-cloud` (`online.rs`): `transport` hiện tại (`tcp`, hoặc `wss` khi cầu nối F9 đang sống), `reconnects` (mỗi CONNACK sau cái đầu tiên kể từ khi `pai-cloud` chạy), `tcp_fail` (kết nối TCP không tới được CONNACK), `wss_switches` (số lần chuyển sang WSS) | trong cùng tiến trình (`Reports::link`) |

- **Tính từ báo cáo trước:** những gì đã đếm mà chưa được broker xác nhận
  được giữ trong state của báo cáo (`state.json`); một báo cáo sức khoẻ mang
  phần đó trừ đi phần mà báo cáo đã trao đi nhưng chưa được xác nhận đang
  mang, và ack của broker chỉ trừ đúng phần báo cáo đó mang. Báo cáo mất
  giữa đường, hoặc khởi động lại, thì số đếm đi lại cùng báo cáo kế. Số đếm
  nằm trong bộ nhớ khi tới, và xuống flash ở lần ghi state kế tiếp (một báo
  cáo được đưa vào hàng đợi hoặc được xác nhận): không số đếm nào tự thêm
  một lần ghi.
- **Các lần join của setup chờ trên đèn** tới khi một báo cáo mang chúng đi,
  nên đèn join được sau vài lần hỏng vẫn kể được; phần `pai-cloud` đã lấy
  được giữ làm mốc, nên mỗi lần join chỉ gửi một lần.
- **Chỉ khi có lời đồng ý:** một lần nối lại hay một lần tải xảy ra lúc không
  có lời đồng ý thì không được đếm. Một lời "không" xoá các số đếm,
  và các lần join của setup trước đó không bao giờ được gửi.
- **Có giới hạn:** số đếm là một tập số cố định (14 số), dù chuyện gì xảy ra.
