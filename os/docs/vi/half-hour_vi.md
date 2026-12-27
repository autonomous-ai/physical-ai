# Nửa giờ với một người bên đèn

Có mười điều chỉ người thật trước một chiếc đèn thật mới cho thấy được. Trang này mất ba mươi phút. Bạn không cần biết gì về đèn, và không cần ai giúp.

**Ba người.** **Bạn** ngồi trước đèn. **Người bạn** là người đèn chưa từng thấy. **Người điều khiển** ngồi ở máy tính, bắt đầu và kết thúc mọi thứ, và là người duy nhất chạm vào phích cắm.

**Đồng ý trước đã.** Đèn ghi lại lời nói, không ghi hình, và một máy quay thứ hai quay hai bạn. Cả hai chỉ ở trên đèn và trên máy của người điều khiển. Nếu một trong hai người không muốn, hãy dừng ở đây.

## Quy tắc để bạn và đèn đều an toàn

- **Không bao giờ đẩy, xoay hay giữ đèn, và không bẻ tay đèn.** Chỉ chạm lên đỉnh đầu đèn, bằng bàn tay mở, như chạm vào một con mèo.
- **Từ bước 14 đến bước 18 tay đèn chuyển động. Không ai để tay, mặt, cốc hay dây trong vòng một mét,** kể cả khi trông nó đứng yên.
- **Nếu đèn chùng xuống hoặc đổ, cứ để nó.** Không đỡ. Lùi lại.
- **Nói "Stop" là kết thúc bất cứ lúc nào,** và người điều khiển kết thúc buổi thử.

## Trước khi bắt đầu (người điều khiển, 10 phút)

1. Đèn đứng trên bàn, ánh sáng ban ngày, quanh đèn trống một mét, đèn gập lại. Nắp trượt mở. Một máy quay thứ hai thấy cả đèn và ghế.
2. Thân đèn tắt. Chỉ bật ở bước 14, theo trang thử tay đèn chậm (`arm-trial.md`, một bản nháp riêng), ban ngày, và luôn có người đứng cạnh phích cắm. Nếu không được như vậy, dừng sau bước 13: mười chín phút đó tự nó đã có giá trị.
3. Không phải bật gì: hôm đó đèn tự ghi cả ngày, thành từng đoạn, không có hình. Người lo việc ghi (Pipeline) chỉ cần biết giờ.
4. Buộc sẵn một miếng bọt biển khô vào đầu cán chổi, cho bước 17. Không bao giờ dùng tay người.
5. Bên cạnh đó, chạy các bước: `python3 -B -I os/tools/half-hour/half-hour.py steps.json`. Nó hiện từng bước một. **Nhấn Enter khi bước bắt đầu.** Đó là tất cả những gì phải ghi lại.

## Các bước

Bảng các bước chỉ có trong [trang tiếng Anh](../half-hour.md), vì công cụ đọc từ đó, và các câu nói với đèn là tiếng Anh. Nếu đèn làm sai, đừng lặp lại và đừng giúp nó, cứ đi tiếp. Một câu trả lời sai có giá trị với chúng tôi như một câu đúng.

Dùng tên Sam, không dùng tên thật, để không có gì của bạn ở lại trên đèn. Nếu đèn đã biết bạn, hãy đổi chỗ với người bạn.

## Thêm mười phút với bạn, nếu bạn còn thời gian

Sau bước 19, thân đèn tắt. K: đọc một trang trên màn hình ngay sau đèn trong một phút, khi người điều khiển nói "now" thì nhìn đèn ba giây rồi đọc tiếp, ba lần. L: ngồi ở bàn, nói sáu câu trên tờ giấy. M: đứng cách ba mét, nói năm câu trong số đó, không to hơn. N: ngồi ở bàn, nói năm câu bằng giọng nhỏ. O: người điều khiển phát sáu câu của L từ một chiếc loa đặt chỗ bạn ngồi. Người điều khiển ghi giờ của mỗi "now" và của câu đầu trong L đến O.

## Loa (chỉ người điều khiển, thêm 15 phút, trước khi mọi người đến hoặc sau khi họ về)

Không ai phải nói: một chiếc loa phát các câu đã ghi, đèn đứng yên, thân tắt. A: một loa khác, cách đầu đèn 30 cm, ba mươi câu. B, C, D: loa của phòng ở 0,6 m, 1,3 m và ở cửa 4 m, cùng hai mươi câu, không đổi âm lượng. Ghi khoảng cách vào tên bản ghi, ví dụ `far-4.0`: đó là điều duy nhất không topic nào biết.

## Sau đó (người điều khiển, 2 phút)

1. Xin Pipeline các đoạn của nửa giờ đó, nối chúng thành một tệp: `cat piece1 piece2 > recording.jsonl`.
2. `python3 -B -I os/tools/half-hour/half-hour.py steps.json --count recording.jsonl` in một dòng cho mỗi hàng: chỉ số, không bao giờ có lời đã nói.
3. Đưa các dòng đó lên issue nơi mọi người nói về đèn. Bản ghi ở nguyên chỗ của nó.
