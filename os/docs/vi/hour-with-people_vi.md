# Một giờ với người thật bên đèn

Có khoảng hai mươi điều chỉ người thật trước một chiếc đèn thật mới cho thấy được. Đây là tờ hướng dẫn cho chúng. Bạn không cần biết gì về đèn, và không cần ai giúp.

**Bạn chỉ có mười phút? Hãy làm bước 1 đến 10 rồi về.** Đó là mười điều quan trọng nhất, và một người là đủ. Ai có thêm thời gian thì đi tiếp: từ bước 16 có người thứ hai, bước 20 có người thứ ba. Tay đèn chỉ chuyển động ở cuối cùng.

| Phần | Phút | Số người | Thân đèn |
|---|---|---|---|
| **Một: điều ai cũng làm với đèn** | 0 đến 10 | một | tắt |
| **Hai: hai người, một cuộc gọi, một đêm** | 10 đến 44 | một, từ bước 16 hai, bước 20 ba | tắt |
| **Ba: phích cắm, tay đèn** | 44 đến 60 | hai | bật từ bước 28 đến 33 |
| **Một đèn mới, nếu có** | thêm 15 | một | – |

**Ai là ai.** **Bạn** (you) ngồi trước đèn. **Người bạn** (friend) là người đèn chưa từng thấy. **Người thứ ba** (third) là bất kỳ ai. **Người điều khiển** (operator) ngồi ở máy tính sau đèn và nói khi nào bước tiếp theo bắt đầu.

**Đồng ý trước đã.** Đèn ghi lại điều nó hiểu, cảm nhận và làm, và một máy tính giữ những điều đó để đếm. Nó không giữ hình và không giữ âm thanh. Người điều khiển hỏi từng người thêm hai điều, và trả lời không cũng được:

- **Một đoạn phim** quay đèn và ghế. Nếu không có, một người ghi lại ánh sáng và tay đèn đã làm gì.
- **Giọng nói của bạn, chỉ ở bước 13 và 14.** Nếu không có, chỉ đếm những từ đèn nghe ra.

Nếu bạn cũng không muốn giữ những ghi chép của chính đèn, hãy dừng ở đây.

## Quy tắc để bạn và đèn đều an toàn

- **Không bao giờ đẩy, xoay hay giữ đèn, và không bẻ tay đèn.** Chỉ chạm lên đỉnh đầu đèn, bằng bàn tay mở, như chạm vào một con mèo.
- **Từ bước 28 đến bước 33 tay đèn chuyển động. Không ai để tay, mặt, cốc hay dây trong vòng một mét,** kể cả khi trông nó đứng yên.
- **Khi tay đèn chuyển động, một người đặt tay ở phích cắm và không làm gì khác:** người điều khiển, và ở bước 32, khi người điều khiển cầm miếng bọt biển, là người bạn.
- **Nếu đèn chùng xuống hoặc đổ, cứ để nó.** Không đỡ. Lùi lại.
- **Nói "Stop" là kết thúc bất cứ lúc nào,** và người điều khiển kết thúc buổi thử.
- **Nếu đèn làm sai, đừng lặp lại và đừng giúp nó.** Cứ đi tiếp. Một câu trả lời sai có giá trị với chúng tôi như một câu đúng.
- **Hôm nay bạn tên là Sam.** Dùng tên đó, không dùng tên thật, để không có gì của bạn ở lại trên đèn. Nếu về sớm, hãy làm bước 25 trước. Chỉ mất một phút.

## Trước khi mọi người đến (người điều khiển, 10 phút)

1. Đèn đứng trên bàn, ánh sáng ban ngày, quanh đèn trống một mét, đèn gập lại, nắp trượt mở, thân tắt. Tắt các đèn khác trong phòng: một chiếc trả lời theo sẽ làm hỏng kết quả.
2. Nếu mọi người đồng ý quay phim: một máy quay thấy cả đèn, hai chiếc ghế và một chiếc đồng hồ.
3. Không phải bật gì: hôm đó đèn tự ghi các thông điệp của nó cả ngày, thành từng đoạn 45 phút. Báo cho người lo việc ghi (Pipeline) biết giờ, và rằng trong lúc đó không được phát gì khác trên đèn.
4. Chuẩn bị: sáu câu trên một tờ giấy, một màn hình sau đèn với một trang để đọc, một chiếc loa, một điện thoại để gọi và để quay bước 26, một miếng bọt biển khô buộc vào đầu cán chổi.
5. Chạy các bước: `python3 -B -I os/tools/hour-with-people/hour.py steps.json`. Nó hiện từng bước một. **Nhấn Enter khi bước bắt đầu, và Enter khi nói "now".** Đó là tất cả những gì phải ghi lại. `--from 11` bắt đầu muộn hơn, cho người đến sau.
6. Rồi tất cả ra khỏi phòng hai phút, đóng cửa.

## Các bước

Bảng các bước chỉ có trong [trang tiếng Anh](../hour-with-people.md), vì công cụ đọc từ đó, và các câu nói với đèn là tiếng Anh. Mỗi bước ghi: ai, làm gì, nói gì, thế nào là đúng, và cho hàng nào.

- **Nếu thứ Hai chưa có tay đèn,** giờ này kết thúc ở bước 27.
- **Nếu không có đèn mới,** bỏ bước 34: không bao giờ cài đặt lại đèn thử, trí nhớ của nó sẽ mất.
- **Bước 23 cần hợp đồng 0.470 trên đèn.** Nếu không có, lần chạm đầu đánh thức đèn hoàn toàn như trước: ghi lại điều đó rồi đi tiếp.

**Bao nhiêu lần thì một hàng là đạt:** bước 3 và 18 như đã viết (2 trên 2, 5 trên 6). "Khi tôi về" 3 trên 3 với bước 8, 15 và 16, không lần nào nhắc hai lần. Ai nói gì: 3 trên 3. Nắp trượt: 2 trên 2, nên cần người khách thứ hai. Sáu câu: với người thật, nhiều nhất một phần ba số từ sai so với loa. Các bước khác: mọi lần, như cột "What right looks like".

## Những gì được ghi

| Gì | Ai ghi | Bước nào cần |
|---|---|---|
| Thông điệp của chính đèn: điều nó hiểu, cảm nhận, biết ai ở đó, và làm | đèn tự ghi, cả ngày | tất cả trừ 28, 33 và 34 |
| Phút mỗi bước bắt đầu, và mỗi "now" | phím Enter của người điều khiển | tất cả |
| Phim quay đèn và ghế, có đồng hồ, *nếu họ đồng ý* | một máy quay | 1, 4, 11, 12 và 28 đến 33 |
| Vòng sáng, từ trước khi rút phích cắm | một điện thoại | 26 |
| Đèn và trang trên điện thoại cùng lúc, *nếu họ đồng ý* | một điện thoại | 34 |
| Cả hai micro, *nếu họ đồng ý* | người lo việc ghi | 13 và 14, và 27, khi không ai nói |

## Sau đó (người điều khiển, 5 phút)

1. Xin Pipeline các đoạn của giờ đó (nửa giờ sau khi một đoạn kết thúc), nối chúng thành một tệp: `cat piece1 piece2 > recording.jsonl`.
2. `python3 -B -I os/tools/hour-with-people/hour.py steps.json --count recording.jsonl` in một dòng cho mỗi bước: chỉ số, không bao giờ có lời đã nói. Dòng ghi SHOW cần người đã nghe câu trả lời: so với cột "What right looks like".
3. Cho bước 26, trên đèn, chỉ đọc: lệnh `journalctl` trong trang tiếng Anh.
4. Đưa các dòng đó lên issue nơi mọi người nói về đèn. Bản ghi và phim ở nguyên chỗ của chúng.

## Chỉ người điều khiển (15 phút, trước hoặc sau)

Thân đèn tắt, không ai nói. Một loa khác, cách đầu đèn 30 cm: ba mươi câu. Loa của phòng ở 0,6 m, 1,3 m và 4 m (cửa): mỗi lần cùng hai mươi câu, không đổi âm lượng. Ghi khoảng cách vào tên bản ghi, ví dụ `far-4.0`: đó là điều duy nhất không topic nào biết.
