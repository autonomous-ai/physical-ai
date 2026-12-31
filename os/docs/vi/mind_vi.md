# Bộ óc (`pai-mind`)

Bộ óc của Brain v3 ([brain-v3.md](../brain-v3.md), phần 6; [hợp đồng](../brain-v3-contract.md)):
nhận một câu người nói với đèn, gọi một mô hình nhanh, đưa câu trả lời ra, và nhờ các phần sở hữu
hành động làm việc đó. Bản thân nó không nghe cũng không nói: `pai-voice` nghe câu và nói lời. Mã
nằm ở `os/crates/mind`; [README của nó](../../crates/mind/README.md) có chi tiết từng mô-đun.

Trang này mô tả những gì đang có trên `first/brain-v3`. Các bản nháp thay đổi nó được ghi tên ở
chỗ liên quan.

## Nó đọc gì

| Cái gì | Từ đâu | Khi nào | Vào lời nhắc (prompt)? |
|---|---|---|---|
| Câu của người (`hearing/line`, sự kiện) | giọng nói | mỗi câu mà `pai-mind` chốt là nói với đèn, và một `talk` có `answers` cho câu nó chưa nghe | có: tin nhắn của người dùng |
| Câu nói trước đó mà chưa được trả lời, vì câu này bắt đầu chồng lên nó (0.117) | những câu nó còn phải trả lời (`Mind::waiting`) | khi có | có: lời của nó, cách đây bao lâu, và có phải cùng một người nói không; một câu trả lời cho cả hai, và `also` của `mind/decision` ghi tên nó |
| Đèn đang làm gì khi câu được nói, và câu nghe có giống lời bảo dừng không (0.122) | phán quyết đã chốt của `pai-mind` trên `call/verdict` | khi đèn đang nói hoặc đang cử động | có, bằng lời thường: "You were speaking when they said this. The sound itself was like somebody saying stop, so you went still. Your own voice lay over theirs, so their words may be written wrong.". Khi chính âm thanh đó cắt lời đèn, nó được kể cùng lời bị cắt và không nhắc lại ở đây, vì kể hai lần thì một câu hỏi bị coi là lời bảo dừng: "your last answer … was cut off by a sound like somebody saying stop". Khi đang cử động hoặc diễn, đèn chỉ khựng lại rồi làm tiếp, nên nó được kể đúng như vậy, và rằng nó có thể hỏi: "… so you went still for a moment, no more: that stops nothing by itself. If it was a stop, call stop now. If you cannot tell, ask them whether you should stop. …" |
| Cách trả lời những lời có thể cho thấy người đó muốn tự làm hại mình, đúng theo bản đọc an toàn (#7689), và câu chỉ nơi giúp đỡ của vùng đó | `voice/care` (hợp đồng 0.186); khi không ai ghi topic này thì là của chính trí óc (`pai-care`) | mỗi câu, vì phần kiểm tra lời có thể bỏ sót | có, nguyên văn; cạnh một câu, còn cho biết giọng nói có tự đọc câu đó sau câu trả lời này không, hay vừa đọc xong (`care.rs`). Khi không có giọng nói, chính câu trả lời kết thúc bằng câu đó, và mô hình cũng được cho biết. `talk` của dòng suy nghĩ cũng được kể khi nó trả lời một câu. `talk` ấy không có lượt nào của giọng nói, nên câu đó không theo sau, và ở đó mô hình tự nói. Khi `hearing/line` có `care`, câu đó và câu trả lời không được ghi nhật ký |
| Lần cuối người đang ở đây nói những lời như vậy là khi nào | chính trí óc, từ những câu nó đã trả lời (`care.rs`, `Hard`), cho từng người đã nói, theo đúng khuôn mặt hoặc tên của họ (`Sayer`); không có gì từ một câu mà nó không thấy mặt người nói, và không còn gì sau khi khởi động lại | mỗi câu của chính người ấy sau một câu như vậy, và lời của chính đèn khi chỉ có người ấy trong tầm nhìn. Không ai khác được kể, kể cả việc đã có người nói. Không sau khi quên, và không sau khi có người yêu cầu quên, dù bộ nhớ tìm thấy gì | có, bằng lời thường: "12 min ago, the person here now last said words that may mean they might harm themselves ...". Trang của ngày và trí nhớ không có điều này, nên quá 10 phút sau những lời cuối thì không gì khác kể cho nó. Bản ghi của ngày bỏ câu này ra (`Telling::leave_out`) |
| Đèn có thấy ai nói câu đó không | `face` của `hearing/line`, được biết qua mục `happened` của câu đó trong góc nhìn thế giới (`heard.person`, lúc họ nói), rồi mới đến `people[]` (`ids`, `known`, `person`) | mỗi câu nói ra tiếng: không với ghi chú của một chương trình, câu gõ chữ, hay câu mà lời báo của giọng nói không còn | có, bằng lời thường, chỉ theo khuôn mặt: "You saw who said this line: somebody whose face you know.", "..., and you don't know whose face it is.", "You saw who said this line." với khuôn mặt đã ra khỏi tầm nhìn mà không ai biết là của ai, hoặc "You didn't see who this line is from, so you don't know who is speaking." Với khuôn mặt lạ, còn nói thêm rằng chưa ai cho nó biết đó là ai, và các ngày cùng trí nhớ của nó nói về ai, để nó không nhận nhầm người lạ là họ. Có người trong tầm nhìn, hay đã thấy trước đó, không nói lên câu đó là của ai. Không tên, không id |
| Góc nhìn thế giới (`world/state`, giữ lại) | `pai-world` | mỗi câu và mỗi khoảnh khắc; bản cũ coi như không có | có, dạng JSON, tối đa 3.000 byte (chỉ số đếm và trạng thái: không lời, không tên), rồi bằng lời thường: có người ở đây bao lâu (`here.since_us`) và đã ngồi ở bàn bao lâu (`signals.desk.sitting_since_us`, 0.170; không bao giờ nói đó là ai), trước mắt đèn có tối không và từ bao giờ (`seen.light`, 0.301), và khi không có khuôn mặt nào trong tầm nhìn (`people_in_view` bằng 0, kể cả khi chỉ nhờ giọng nói mà biết có người ở đây), lần cuối thấy một khuôn mặt, nghe lời nói và được chạm là bao lâu trước (`seen.face_ms_ago`, `heard.spoke_ms_ago`, `touch.ms_ago`), đèn đang đứng cao bao nhiêu (`self.posture`), có gì đang đẩy vào thân đèn hay không, kể cả khi không có gì (`self.hand`), động tác gần nhất của nó ra sao và cách đây bao lâu (`happened`), và ánh sáng đang hiện là gì, của ai, từ bao giờ (`self.light`), kể cả khi JSON bị cắt. Và có tay trên đầu đèn hay không, kể cả khi không có tay nào hoặc đèn không biết được (`now::head`, contract 0.360), và lần cuối được chạm là ở đâu, như thế nào, bao lâu trước (`now::touched`, contract 0.371); phần suy nghĩ chưa được kể hai điều này |
| Việc đã giao kể từ khi đèn khởi động (0.184) | `self.tasks` của `world/state` | mỗi câu, không bao giờ cho một khoảnh khắc | có, bằng lời (`work.rs`): mỗi việc có số, đang ra sao và được nhờ cách đây bao lâu. Việc để làm gì, nó hỏi gì và kết quả ra sao chỉ được kể khi chính người đã nhờ nói câu đó, hoặc trong phòng riêng (`PAI_PRIVATE_ROOM`); với người khác, và khi đèn không biết ai đang nói hay việc của ai, chỉ biết là có người đã nhờ. Không có việc nào thì cũng nói vậy; chưa ai biết thì không nói gì |
| Đèn đang ở đâu, theo mức mà múi giờ người dùng đặt nói được (0.190) | `zone` của `world/state` | mỗi câu và mỗi khoảnh khắc; không có gì khi chưa ai đặt | có, bằng lời (`whereabouts`) và không nằm trong JSON: tên quốc gia, theo bảng của chính hệ thống (`pai_local_time::country_of`), và rằng điều đó không cho biết thành phố nào. Tên múi giờ không được kể ở đâu cả: nó là tên một thành phố cho mọi nơi dùng chung giờ, và bị hiểu là nơi đèn đang ở. Không có gì với múi giờ không thuộc quốc gia nào (`Etc/UTC`). Mô tả của hàm tra cứu nói rằng công cụ tìm kiếm không biết đèn ở đâu, nên câu tìm nêu tên quốc gia khi giá cả hay điều tương tự phụ thuộc vào đó |
| Khu vực người dùng đặt trong ứng dụng cho nơi đèn đứng (0.302) | `setup/place` | mỗi câu, và mỗi lượt kể điều đã tra được | không gì trước khi tra: `web_search` có `here`, và báo lại khi chưa đặt khu vực nào. Tên khu vực đi vào lượt tra về nơi này, và được cho biết cùng với điều tìm được |
| Tính cách mà người dùng viết trong ứng dụng là họ muốn đèn có ([0.375](../contract/0.375.md)) | `setup/character` | mỗi câu và mỗi khoảnh khắc | có, trích nguyên văn trong một câu ngay sau phần đèn là ai, cùng câu với phần mở đầu của dòng suy nghĩ |
| Những gì một chiếc đèn mới chưa gặp (0.212) | `self.meeting` của `world/state` | mỗi câu và mỗi khoảnh khắc, cho đến khi đủ cả | có, bằng lời (`now.rs`), chỉ những gì còn thiếu: đã có ai nói chuyện với nó chưa, nó chưa thấy rõ ai, chưa học khuôn mặt nào, chưa được chạm đầu hay chưa được gọi tên, và nó đang được cập nhật |
| Giờ và ngày tại chỗ của đèn | múi giờ của hệ thống (`pai_local_time`) và đồng hồ thực mà mind chạy theo: của máy, hoặc của cảnh trên đồng hồ cảnh của đèn ảo (`--clock-file`); kernel cho biết đồng hồ của máy đã được đặt chưa | mỗi câu và mỗi khoảnh khắc, lúc được hỏi | có: giờ chính xác, ngày và cách nói giờ đó, như giọng nói hôm nay báo cho tuyến thứ hai (`time.rs`), phút nào cũng đọc theo số, "three ten" chứ không phải "ten past three", vì cách nói tròn ấy bị lặp lại sau vài phút; đồng hồ chưa đặt thì được báo như vậy, không bao giờ đưa một giờ. Nên "mấy giờ rồi?" được trả lời mà không cần một vòng gọi công cụ. Giờ ở một nơi khác là hàm `the_time`, với múi giờ IANA của nơi đó: đọc từ các múi giờ đèn có sẵn, kèm nơi đó cách đây mấy giờ (`from_here`), không phải hành động và không tìm trên mạng. Một ngày trên lịch là hàm `the_calendar`, với ngày đó: là thứ mấy, cách hôm nay bao xa, tháng đó có bao nhiêu ngày và ở giữa có mấy ngày của mỗi thứ, để không phải đếm nhẩm hay tìm trên mạng. Lời gọi của một câu có `list_reminders` còn được dặn gọi nó trước cho hẹn giờ và lời nhắc của chính người đó; lời gọi của một khoảnh khắc không có công cụ nào nên không được dặn |
| Điều đèn nhớ (contract [0.239](../contract/0.239.md)) | `memory/week`, `memory/people/<person>`, `memory/today`, theo dõi khi bộ nhớ báo từng thay đổi; giá trị lúc đầu lấy từ `memory/page`, `told` (riêng tư), trong một câu trả lời (`pages.rs`) | mỗi câu, mỗi khoảnh khắc và mỗi `talk`, từ những gì đang giữ: không ai phải chờ. Chỉ hỏi bộ nhớ, tối đa 350 ms, ở lần đầu, với người chưa từng hỏi tới, và sau khi quên, nên điều đã quên thì câu sau không còn. Trang của một người chỉ được đọc cho người có khuôn mặt đã nói câu đó; với lời của chính đèn, chỉ cho người ở một mình trong tầm nhìn và được nhận ra | có, ngay sau phần nói đèn là ai và trước mọi thứ thay đổi theo từng câu, thứ ít đổi nhất đứng trước, để mô hình giữ được phần đã đọc (`remembered.rs`): bảy ngày qua, người đang nói cùng điều họ đã dặn đèn, và hôm nay cùng điều căn phòng đã dặn |
| Điều bộ nhớ gợi lại theo lời của câu, hoặc cho một khoảnh khắc | `memory/recall` (riêng tư) | mỗi câu, theo lời và theo ý nghĩa của nó, của căn phòng và của người đang nói (0.239), và mỗi khoảnh khắc, theo điều cần nói; từ thông dụng ("what", "my") tự nó không tìm ra gì, một từ tìm được các dạng khác của nó, và điều đã kể đứng trước điều đã hỏi (`recall_ask`); tối đa 400 ms, quá thì trả lời với những gì các lời ấy đã tìm ra đến lúc đó, thường sau khoảng 10 ms, và không có những gì chỉ ý nghĩa mới tìm ra (`Senses::find`) | có, tối đa 200 mục, 32 KiB, mỗi ngày nói một lần với các mục của ngày ấy ở dưới; ba mục bộ nhớ xếp hạng tốt nhất theo lời (`rank` của nó) ghi "closest" (gần nhất), và mô hình được dặn đọc chúng trước, trả lời từ những mục trả lời được câu ấy, mục nào không trả lời được thì không phải là câu trả lời (`bus_door::CLOSEST`), vì nếu chỉ theo thời gian thì điều đã kể nằm trong 52 mục mà lần gợi lại của câu trả về vẫn không được dùng để trả lời (Nova, 29/12: mục số 13 trong kho, journal 1798551508.89); và ai hỏi những người nào thì nghe tên từng người mà bộ nhớ giữ ở đó cho câu ấy, vì một danh sách tên thì ngắn (`remembered::EVERY_NAME`: từ lần gợi lại của chính câu, "who came by today?" chỉ nêu tên hai trong bốn người khách trong 83 mục, Jade, 30/12, journal 1798623926.22); điều đã giữ, và câu đã được nói, kèm số của bộ nhớ để sửa (điều đã kể thường chỉ được nói: không có số thì lời sửa được giữ bên cạnh và câu đã kể vẫn còn, M4, 29-30/12), được nói rõ là từ mọi người đã trò chuyện với đèn, mỗi mục nói rõ là của ai khi `speaker` của bộ nhớ cho biết (`this`: người đang ở đây, `other`: người khác; `unknown` hoặc không có thì không nói gì), vì một cái tên trong mục không phải của người này có thể là của người khác; mỗi lượt trao đổi kèm ngày nó được nói, ngày trước đó và ngày sau đó (không có với câu nói hôm nay), theo múi giờ của đèn (`time::said_day`), nên "hôm qua" hay "ngày mai" trong đó tính từ ngày ấy, và không có phần của chính đèn: khi phần ấy nằm trong mọi câu hỏi, 29 trên 36 câu trả lời thường ngày là câu cũ y nguyên từng chữ, và 4 trên 30 lần tra cứu được hứa mà không làm (26/12). Phần ấy chỉ đến khi đèn tự nhớ lại, ghi là "you answered then" (lúc đó đèn đã trả lời); câu cũ có ghi là `recall` giữ nó, trừ khi điều đã tra cứu đứng ngay đó. Điều đèn đã tra cứu cho một câu thì luôn đi cùng câu đó (`found`, 0.239) |
| Điều bộ nhớ gợi lại trước lượt (`memory/ahead`) | `pai-memory` (#11841) | được hỏi theo chính id của câu, `memory/recall {ahead: LINE}`, không bao giờ theo câu mới nhất | **chưa**: để ngoài lời gọi (`AHEAD_IN_THE_CALL`) cho đến khi bộ nhớ xác nhận lúc trao rằng câu đó là của chính người ấy; phần gợi lại theo lời vẫn vào như trước |
| Một ghi chú do đèn hoặc một chương trình của đèn viết để nó diễn đạt (`mind/hear`, riêng tư) | giọng nói | mỗi ghi chú: lời của một ứng dụng cần diễn đạt, tin của một việc | có: tin nhắn của người dùng, được nói rõ là không phải của ai nói |
| Một câu là nói với đèn (`call/verdict`, giữ lại) | `pai-mind` | mỗi phán quyết đã chốt thì bắt đầu trả lời, mỗi câu một lần, qua `pai-act` (xem `aloud.rs` trong [mind.md](../mind.md)) | không |
| Người đó muốn nó dừng (`stop` và `pause` chắc chắn của `call/verdict`, lệnh dừng trên `act/request`, giữ lại) | `pai-mind`; `pai-gate` | ngay khi có | không: câu trả lời nói qua `pai-act` cho một câu được hỏi trước đó (`said_us`, 0.122) thì dừng, hoặc không bao giờ bắt đầu (`aloud.rs`) |
| Người đó muốn đèn im (`ends_before_us` của `gate/may_say`, giữ lại): tắt tiếng, gạt công tắc, hoặc cho đèn ngủ. Không tính khi có lỗi, hay khi `pai-gate` khởi động lại | `pai-gate` | ngay khi có | không: mọi câu trả lời như vậy cho câu nói bắt đầu trước đó đều dừng, cả câu hỏi câu ấy nói với ai và câu trả lời bắt đầu song song với nó. Không nói, làm hay giữ thêm gì (`aloud.rs`) |
| Không khí ngột ngạt đến mức nào, và đã bao lâu | `air` trong `world/state` (`since_us`, 0.326; `stuffy_since_us`, 0.490), từ `pai-air` | mỗi câu | có: "Stuffiness from CO₂: stuffy for 40 min.", "very stuffy for 2 min, and stuffy for 42 min." Nếu không ai thấy lúc nó bắt đầu: "It was stuffy already when you began to read the air, so for how long in all isn't known." Không đo được: `air_unavailable` kèm lý do, và không có câu này |
| Cài đặt nào đang bật (`watching_desk`, `usage_reports`) | `consent/state` của `pai-setup settings`; `reports/state` của `pai-cloud` | mỗi câu của một người | có: "Your settings now: watching_desk is on, usage_reports is off. Only set_setting changes one.", và khi đèn không nhìn thì kèm theo điều đó nghĩa là gì, và chỉ `watching_desk` bật mới bắt đầu lại (hợp đồng 0.167); khi đèn có nhìn thì kèm theo rằng một mô hình trên internet cho nó biết trong ảnh có gì, rằng nó giữ lại lời, còn ảnh thì chỉ giữ ảnh của một khoảnh khắc rất có ý nghĩa với nó, cho đến khi người ta bảo nó quên hết; mô hình kia giữ lại gì thì nó không biết (`LOOKS`). Cài đặt nào chương trình của nó không nói thì không được kể, và lời nhắn của một chương trình không được kể gì |
| Mọi thứ đèn tự làm, dù ai khởi động, mỗi cái bằng lời một người sẽ dùng (`by_itself`, [0.513](../contract/0.513.md)), và kỹ năng nào đang tắt hoặc tạm nghỉ, vì sao và đến khi nào, hay còn chờ được phép dùng camera | `skills/brief` của `pai-skills` | mỗi câu của một người | có: "What you do by yourself when its moment comes: nobody has to have asked you for it". Cạnh mỗi tên là trạng thái hiện tại, kể cả khi đang bật: `sip-of-water (on): …`. Câu trả lời của `list_reminders` nói rằng không có gì trong số đó nằm trong danh sách ấy, vì nó chỉ biết những gì ai đó đã đặt. Không nói gì khi chưa đọc được danh sách |
| Điều `pai-learn` đã học | Dịch vụ riêng `memory/page` với `{page: "learned", who: ID}` ([0.176](../contract/0.176.md)) | Đọc cùng lúc với phần gợi nhớ khi đã xác định người nói. Khi chủ động bắt chuyện, đèn chỉ đọc nếu thấy một người duy nhất và nhận ra họ. | Thông tin mới nhất do chính người đó sửa được ưu tiên hơn ký ức cũ. Nếu chưa rõ ai nói, đèn không dùng danh sách nào. Hồ sơ cũ và danh sách chung của phòng không được đưa vào lời nhắc. |
| Điều dòng suy nghĩ đang nhận biết (`signals.mind` trong `world/state`, hợp đồng 0.162) | `pai-thought`, qua `mind/state` và `pai-world` | mỗi câu và mỗi `talk`, từ cùng một khung cảnh; điều có từ trước một lệnh quên thì không được kể, và không điều gì bị bỏ vì cũ | có: câu trả lời `awareness` của nó kèm bước đó cách đây bao lâu ("4 s ago: ..."), rồi đến `seeing` theo lúc hình được chụp (`saw`: "What you saw 5 s ago, and all you saw (the rest you haven't seen yet): ...", khi bước đó không được xem hình nào thì là điều nó thấy lần cuối kèm tuổi của chính điều đó (`last_saw`, hợp đồng 0.123), hoặc "What you have noticed with your eyes by yourself in the last minute: nothing." khi nó trống, hay khi một câu không có bước nào như vậy), tối đa 650 ký tự tất cả, như dòng suy nghĩ của chính đèn. Hình từ camera chỉ đến dòng suy nghĩ, nên nhờ `seeing` mà mô hình trả lời ngay được "trên bàn tôi có gì?" |
| Điều vừa xảy ra (`happened` của `world/state`) | `pai-world` | mỗi câu và mỗi khoảnh khắc | có, trong một danh sách chung với những gì đã nói (`lately::note`), cũ nhất trước, mỗi điều kèm bao lâu trước; những gì đến cùng một lúc là một mục. Thay đổi trong phòng dùng đúng lời của `news` (`WorldEventKind::in_words`), và lúc hết tắt tiếng thì kèm đã tắt bao lâu. Ai đến và đi được kể theo từng lần ở lại, mỗi lần một dòng (`stays.rs`, hợp đồng 0.478): từ lúc nào đến lúc nào, và là ai, theo `face.n` và `person` của chính mục đó. Đó là người đang nói, một người theo tên trong bộ nhớ (chỉ kể cho người đèn biết; với người lạ là "somebody you know"), "somebody you didn't recognise", hoặc, khi đèn không biết ai cả, rằng không thể nói đó có phải là người đang nói hay không. Lần ở lại bị nắp trượt hay tắt tiếng cắt ngang chỉ được kể đến lúc đó; giữa hai lần của chính họ thì kể là đèn không thấy ai ở đây. Lời của người không ai biết là ai được kể kèm việc khuôn mặt đó đã ra khỏi tầm nhìn, khi đúng vậy. Một hành động của đèn: kết quả ra sao, vì sao bị cắt hoặc hỏng, và có người đã nhờ khi một câu trong danh sách là câu nhờ đó. Câu đèn nghe được mà không nói với đèn, theo lời cuối của trí óc về câu đó (`called`, hoặc `judged` khi đến sau), được kể là "said, not to you" (khi chưa ai nói thì không kể câu đó dành cho ai), nên đèn trả lời được "họ vừa nói gì?" cho bất kỳ ai hỏi. Những câu đó, và lời cũ hơn mười phút của hàng dưới, chỉ kể cho mọi người trong một phòng riêng (`PAI_PRIVATE_ROOM`, bật trong sản phẩm); nơi khác chỉ kể cho chính người đã nói, còn lời cũ của đèn thì không kể. Không kể: lời của một lượt cần quan tâm (care), lời của chính đèn không được giữ (`withheld`), những câu đang được trả lời, những gì hàng về các câu của chính đèn đã có, và mọi thứ trước một lần quên. Danh sách dài bao nhiêu là do `pai-world` quyết định. JSON không còn `happened`, `news` và `self.last` |
| Điều chính đèn đã nói (`voice/line`, sự kiện) | giọng nói | mỗi câu, mỗi khoảnh khắc và mỗi `talk`: các câu trong 10 phút vừa qua, 12 câu mới nhất, mỗi câu kèm cách đây bao lâu và có bị cắt ngang không. Với câu bị cắt ngang, khi giọng nói đã báo người ta nghe được bao nhiêu (`heard` trên `act/progress`): những lời đã được nghe, và tách riêng ra là những lời họ chưa nghe, cho đến khi đèn đã nói nốt phần ấy. Một lần quên trong bộ nhớ (`memory/forgot`) bỏ hết chúng | có: tối đa 300 ký tự mỗi câu, như dòng suy nghĩ được báo, để nó nói tiếp từ điều đã nói và đã hỏi. Câu trả lời vừa nói được kể bằng chính lời của bộ óc cho đến khi giọng nói báo câu đó (một lần quên bỏ nó đi khi câu nó trả lời được nói trước lần quên ấy, vì "The picnic is gone" nêu tên điều đó), kèm việc chưa ai cho biết đã nghe được bao nhiêu nếu đúng là vậy. Một lần gọi hàm chưa làm được mà bên thực hiện trả lời bằng lời ("Ask for it, then call this again with it.") cũng nằm trong đó cùng câu trả lời ấy, cho đến khi chính hàm đó được gọi lại. Các câu nói với đèn trong 10 phút đó cũng được báo xen vào, theo thứ tự (16 câu mới nhất nó đã trả lời, giữ trong chương trình, bỏ đi cùng lần quên đó), trừ câu đang được trả lời; một câu được báo là "another person, not the one speaking to you now, said" khi hai khuôn mặt thuộc hai người đang trong tầm nhìn, và là "they said" khi không ai biết được. Giọng nói chỉ báo một câu khi đã nói xong, nên một khoảnh khắc hay một `talk` được diễn đạt trong lúc một câu trả lời còn đang được nói cũng được báo câu trả lời đó, từ `signals.talk` trong `world/state` (hợp đồng 0.162), là điều nó vẫn đang nói, chừng nào câu đó còn đang được trả lời. Trang đó chậm hơn một chút, nên khi chính giọng nói báo rằng nó không trả lời ai (`voice/now`), `talk` không còn được báo như vậy nữa, mà được báo những gì đã nói kể từ khi nó nảy ra trong đầu |
| Lệnh giữ của cổng (`hold[]` trong góc nhìn thế giới) | `pai-gate` qua `pai-world` | trước mỗi hành động | không: kiểm tra trong mã |
| Mỗi hành động ra sao (kết quả của nó trên `act/progress`) | `pai-body`, `pai-schedule`, `pai-skills`, `pai-tasks`; và lúc lời của chính bộ óc kết thúc: `pai-voice` (một lần nói) và `pai-world` (một câu trả lời giọng nói đã nói cho một câu) | sau các hành động của một vòng, giữ theo yêu cầu (64 cái mới nhất) | có: `state` của từng hành động trong kết quả báo cho mô hình; và, ở câu sau một lần bị chen ngang, một ghi chú rằng người đó đã chen ngang |
| Người đang làm gì (`world/doing`) | `pai-world` (#11858) | chưa đọc. Hợp đồng 0.5: chỉ dùng trên đèn, để giữ hay để yên, **không bao giờ vào prompt** cho đến khi chủ sản phẩm quyết định | không bao giờ |

Khi đèn gọi `recall`, mỗi lượt trò chuyện trong cùng ngày có thêm giờ và phút
theo giờ địa phương nếu biết cả thời điểm và giờ hiện tại. Nếu thời điểm đó
ở tương lai, đèn bỏ phần giờ phút. Những điều được ghi nhớ riêng và kết quả
tra cứu tự động trước khi trả lời hoặc lên tiếng vẫn như cũ.
Khi chỉ hỏi theo ngày và những ngày đó có hơn hai điều, câu trả lời còn nói nó để làm gì (`to_tell`): ai hỏi hai bên đã
nói chuyện gì thì nghe hai điều quan trọng nhất với họ và được hỏi có muốn nghe tiếp không. Ai muốn nghe hết, hoặc chỉ một
điều, thì được đúng thế, và ai hỏi những người nào thì nghe tên từng người, vì một danh sách tên thì ngắn
(`remembered::EVERY_NAME`: kể hai điều một lần, "who came by today?" chỉ nêu tên ba trong bốn người khách, Jade, 30/12, journal 1798622604.71). Kết quả của một `recall` còn được kể lại cùng lượt trao đổi cuối ở câu ngay sau đó, để khi họ nói
"có" thì đèn có phần còn lại mà kể. Kết quả từ trí nhớ của riêng một người chỉ được kể lại cho chính người đó;
khi không biết ai đang nói, hoặc đó là người khác, đèn được báo đúng như vậy thay cho nội dung, và kết quả đi tiếp sang câu
kế: họ nhìn vào đèn, nói lại, và nó vẫn còn đó.

## Nó nhờ gì

| Yêu cầu | Nhờ ai | Để làm gì | Mang theo |
|---|---|---|---|
| `body/move` | `pai-body` | một động tác có tên, bất kỳ tên nào trong `BodyMoveRequest::NAMED` của contract (những tên mọi thân đèn đều làm được, gồm cả các động tác ghi sẵn của v1): khi ai đó nhờ một động tác, đó là động tác họ gọi tên hoặc gần nhất với nó | `{id, cause, claim, move}` |
| `act/ask`, loại `call` (riêng tư) | `pai-act`, rồi hỏi `pai-sound` cho âm lượng, `pai-light` cho ánh sáng, `pai-schedule` cho hẹn giờ và lời nhắc, `pai-cloud` để ngừng gửi báo cáo, `pai-voice` về ngôn ngữ, giọng nói và việc đèn có nhìn mọi người hay không, `pai-eyes` để nhớ hoặc quên khuôn mặt của người đang hỏi và việc có kể cho người khác là họ đã ở đây hay không (0.202), và để giữ hoặc bỏ khuôn mặt của họ lấy từ ảnh (0.268), `pai-skills` để tắt hoặc bật một kỹ năng, hay cho biết nó đang bật hay tắt (0.296), và `pai-tasks` về nơi nhận việc | cài đặt của chính đèn: `set_setting {name, value}` (volume, usage_reports, watching_desk, language, voice, work_goes_to, tell_others_i_was_here), `remember_face`, `forget_face`, `turn_skills {skills, to?}`, đèn, hẹn giờ và lời nhắc | `{id, cause, asked_by, from: talk, action: {kind: call, what: name, args}}` |
| `schedule/call` (riêng tư) | `pai-schedule` | danh sách hẹn giờ và lời nhắc (`list_reminders`): chỉ đọc, trả lời ngay trong lượt, không có kết quả phải chờ. `turn_skills` không có `to` trên `act/ask` cũng vậy, vì chỉ hỏi các kỹ năng đang bật hay tắt (`acts::only_asks`): điều nó mang về được nói ra, kể cả sau câu "Để mình xem." Thay đổi một cái là một hành động trên `act/ask`, do `pai-schedule` kết thúc (0.173) | `{op: call, name, args}` |
| `act/ask`, loại `task` (riêng tư) | `pai-act`, rồi hỏi `pai-tasks` | việc dài cho một agent: đề nghị và đọc lại, bắt đầu khi một câu nói sau đó đồng ý, dừng theo lời người đó. Một kỹ năng làm theo trang của nó bắt đầu ngay khi được nhờ (`start_skill`), và câu trả lời của hàm nói ai đang làm: agent của đèn, ngay lúc này, chính là đèn, còn kết thúc sẽ được báo khi đến. Nó cũng nói thân và ánh sáng đang thuộc về ai cho đến lúc đó (`body_and_light`): bên cạnh kỹ năng, một động tác được đánh dấu sẽ mất, còn một ánh sáng được đánh dấu sẽ che ánh sáng của kỹ năng (lượt của `pai-act`). Kết thúc đó được kể là chính đèn đã làm (`task.skill` trong `get_task` của `pai-tasks`), không phải tin về việc của một agent. `on` chỉ có khi họ nói rõ việc này làm ở đâu: `robot`, hoặc một máy tính theo tên mà `status` gọi (hợp đồng [0.167](../contract/0.167.md)). Nơi không có thì báo `no_such_computer` hoặc `no_agent_there`, và không việc nào được đề nghị | `{id, cause, asked_by, from: talk, action: {kind: task, what, args: {person?, on?} \| {start} \| {stop, person?}}, work?}` |
| `skills/run` (riêng tư) | `pai-skills` | một kỹ năng theo tên; đối số chỉ là số, có hay không, và tên ngắn. Mô hình được đưa hàm riêng của từng kỹ năng đã cài, kèm công dụng của nó (tối đa 32, đọc cho mỗi câu từ `tools.json` của `pai-skills`, trong thư mục riêng của nó, `/run/pai-skills` hoặc `--skills-dir`, tối đa 64 KB), nên kỹ năng của một nhà phát triển được khởi động theo công dụng. Kỹ năng tạo ngay trên đèn không có hàm riêng, nên được đưa theo tên và các câu gọi lưu cùng nó: cho chủ của nó, và trong phòng riêng (`PAI_PRIVATE_ROOM`) cho bất cứ ai đang nói. Không đưa: hàm của kỹ năng Move và Pose (đã có `move` và `set_pose`), hàm trùng tên với một hàm đã có ở đây, và các hàm không chạy kỹ năng nào (`wellbeing_nudges`, `stay_plugged_in`). Khi không đọc được danh sách, `run_skill` với một cái tên được đưa thay. Tư thế đứng mà một người yêu cầu (`set_pose`: đứng thẳng lên, trở lại bình thường, thấp xuống, ngồi) là kỹ năng Pose, `{skill: "pose", args: {pose: normal \| lower \| sit}}` (contract 0.15). Những gì hàm của một kỹ năng làm thì được làm ngay, không bao giờ chờ một câu nói: lời của chính bộ óc đi song song. Hàm chỉ có ghi chú (FAQ, ai đã ở đây) trả ghi chú đó lại trong `next`, và hàm của một kỹ năng đã cài mà còn cử động hoặc bật ánh sáng (lời động viên) cũng vậy; bộ óc diễn đạt nó ở vòng thứ hai, dù trước đó đã nói gì, không chờ kỹ năng xong khi người ta chưa nghe thấy gì. Kỹ năng giao việc cho agent (như lên kế hoạch buổi tối trong hướng dẫn) cũng được khởi động như vậy khi một người yêu cầu, và bộ óc nói nó đang bắt đầu việc gì | `{id, cause, claim, skill, args}` |
| `apps/call`, trả lời trên `apps/called` | một ứng dụng đang chạy, qua pai-control | một công cụ của chính ứng dụng đó ([app-tools.md](../app-tools.md)), được đưa dưới tên `<app>_<tool>` khi ứng dụng đang chạy (`apps/tools`, đọc cho mỗi câu) và chỉ được gọi khi đối số khớp với schema của công cụ. Không đưa: công cụ tác động ra ngoài đèn, và tên mà đèn đã có. Câu trả lời của nó, chờ tối đa 5 giây, được kể như dữ liệu của ứng dụng, đã làm gọn, và vòng diễn đạt nó không gọi được gì | `{call, app, name, args}` |
| `apps/trigger`, trả lời trên `apps/took` (hợp đồng [0.303](../contract/0.303.md)) | một ứng dụng đang chạy, qua pai-control | `start_app` (`app_phrases.rs`): điều một người nói được trao cho một ứng dụng đang chạy bằng một trong các cụm từ của chính nó (`apps/triggers`, đọc cho mỗi câu), dù họ nhờ bằng lời nào. Ứng dụng nhận câu đó trong 3 giây thì tự nói, và câu trả lời kết thúc mà không thêm lời nào; nếu không nhận thì mô hình được cho biết và nói lại như vậy. Không bao giờ có trong ghi chú của một chương trình | `{turn, line, app, trigger, phrase, at_ms}` |
| `apps/help` (đọc, không hỏi) | pai-control | `app_help`: điều một ứng dụng đã cài nói về chính nó, bằng lời tiếng Anh của nó, được kể như dữ liệu của ứng dụng; vòng diễn đạt nó không gọi được gì | |
| `memory/remember` (riêng tư) | `pai-memory` | điều người nhờ nó nhớ; và mỗi câu nó nghe, cùng điều nó đã nói đáp lại, khi câu trả lời kết thúc (`journal`, ngoài đường trả lời, trên một client riêng để một lần lưu chậm không bao giờ làm chậm các yêu cầu của câu tiếp theo; câu không có lời thì không được giữ, ghi chú của một chương trình, `called.why: computer`, mà không ai nói, và một lượt cần chăm sóc, `care: true`, cũng vậy), thuộc về căn phòng, kèm `speaker`, id của bộ nhớ cho người đã nói khi khuôn mặt của họ được nhận ra. `correct {text, number?}` đặt điều đúng vào chỗ của điều đã giữ mang số đó; khi bộ nhớ không giữ điều nào mang số ấy, điều đúng được giữ như thường | `{op: remember, at_unix_ms, text, speaker?}`, khi sửa thì thêm `replaces` và `shown` (0.239); `{op: append, at_unix_ms, heard, said, speaker?}` |
| `memory/forget` (riêng tư) | `pai-memory` | một điều người nhờ nó quên, theo các từ khóa (contract [0.105](../contract/0.105.md)): lời nói, điều đã giữ và dòng trên các trang của căn phòng có đủ các từ đó bị xóa hẳn, cùng điều đêm đã viết ra từ đó (0.278). Model được dặn chép các từ y như chúng nằm trong câu đã được kể (recall, ghi chú hoặc `closest`), vì memory khớp đúng chữ đã viết: "fall" không bao giờ tìm ra "fell" (#13157). Một dòng `closest` (điều memory còn giữ gần nhất theo ý nghĩa, đi kèm kết quả của một lần quên) là một phỏng đoán. Bên cạnh một lần quên không tìm thấy gì, các từ đã trượt và closest là điều họ đã nêu bằng lời khác, nên model quên nó theo lời riêng của nó (#13157). Bên cạnh một lần quên đã xóa được gì đó, nó là phỏng đoán về điều khác họ muốn nói, và không bao giờ bị quên ngay ở câu nó được đưa ra: lệnh quên nào sẽ xóa nó, theo đúng cách memory khớp từ, thì không được gửi mà trả về `ask_first` cùng dòng đó, và cuộc trò chuyện hỏi họ có phải ý là dòng ấy không; nó có thể bị xóa ở một câu sau của họ, khi họ đã trả lời. Lệnh quên mà các từ nằm trong chính câu của người đó thì không phải phỏng đoán và được gửi, kể cả trong cùng lượt với lần quên có closest đó ("forget the blue Volvo and the red Fiat") (`acts::forgets_offered`; Nova, 29/12: "forget what I said about my car" đã xóa luôn "my husband drives a red Fiat"). Một lần quên chỉ xóa lời đáp của đèn mà giữ câu của người đó (`kept_lines`) vẫn là đã xóa được gì đó. Những câu memory để lại, vì các từ không cho biết chúng có nói về điều đó không (`unsure`, contract 0.105; lời đáp cho câu đó đã bị xóa), được đưa lên đầu các dòng `closest` kèm `next` để hỏi họ, và bị giữ lại như một closest, dù có gì khác đã bị xóa hay không; nếu chỉ tìm thấy những câu đó thì không phải `nothing_found`, nhưng cũng chưa phải đã quên gì: không hỏi việc nào của họ còn đó. Câu đã nhờ không được ghi lại, vì nó nêu tên điều đó. Việc quên không kết thúc lời nhắc, hẹn giờ hay việc đang làm nào. Với mỗi việc của họ còn đó, một câu hỏi nhỏ riêng hỏi xem nó có phải là cho chính điều họ vừa nhờ quên không (`still_on.rs`); việc nào được trả lời có thì nằm trong kết quả dưới tên `still_on`, và cuộc trò chuyện nói cho họ biết nó vẫn còn và hỏi có bỏ luôn không. Không bao giờ có trong lời nhắn của một chương trình, vì không ai nói câu đó | `{op: forget_about, about: [[word]], speaker?}` |
| `memory/forget`, `schedule/call`, `tasks/forget_sessions` (riêng tư), và socket của `pai-setup change` | `pai-memory`, `pai-schedule`, `pai-tasks`, `pai-setup` | mọi điều về người nhờ, sau khi họ đồng ý với câu hỏi duy nhất của đèn (`forget_everything`, hợp đồng [0.297](../contract/0.297.md)): mô hình gọi thì chưa làm gì, chỉ cho nó biết những gì sẽ mất. Lời đồng ý phải của chính người đó, mô hình được hỏi riêng xem một câu có phải lời đồng ý không, và khi có thì `pai-mind` tự cho làm ([0.320](../contract/0.320.md)). Mỗi phần tự trả lời, bộ nhớ trước tiên, và đèn nói điều gì đã mất, điều gì chưa. Các phiên của tác tử, thị trấn và nhật ký hệ thống được giữ lại chỉ mất khi người nhờ là người cài đặt đèn. Khuôn mặt và tên của họ ở lại. Không bao giờ đưa ra cho ghi chú của chương trình | `{op: forget_person, person, said: true}`; `{op: schedule_forget, person}`; `{}`; `{"owner_place": null}`; `{"kept_logs": null}` |
| `skills/run` (loại `skill`), kèm lời đồng ý hoặc từ chối của người | `pai-act`, cho `pai-skills` | một kỹ năng hỏi họ sau khi đã bắt đầu (`asks_then` trong `tools.json`: gập người, rồi hỏi có tự tắt không): nó bắt đầu ngay và mô hình nói chuyện hỏi; khi mô hình, được hỏi riêng, cho rằng một câu của họ là lời đồng ý hay từ chối, bộ óc tự chạy lại kỹ năng đó, kèm `said_yes` (hợp đồng [0.320](../contract/0.320.md), `src/asked_first.rs`) | `args: {said_yes: true}` hoặc `{said_yes: false}` |
| `memory/remember` (riêng tư) | `pai-memory` | ai đã cài đặt đèn, theo lời của chính họ (`ask_who_set_you_up`, hợp đồng [0.366](../contract/0.366.md), `src/set_up.rs`): chỉ khi bộ nhớ nói trên trang của người đang nói rằng có thể chính là họ (`may_have_set_up`), không bao giờ khi trả lời ghi chú của một chương trình. Mô hình gọi thì chưa giữ gì, chỉ để nó hỏi; lời đồng ý hay lời không của chính người đó, được xét như mọi điều đang đợi một lời đồng ý ([0.320](../contract/0.320.md)), rồi mới được giữ. | `{op: set_up, person, yes}` |
| `/var/lib/pai-peek/turns.jsonl` | một tệp, chỉ có trên đèn từng bật chế độ giám sát cũ | các lượt nói mà chương trình giám sát đã bỏ còn giữ, kèm lời: mỗi lượt bị xoá khi đủ bảy ngày như đã hứa, tất cả bị xoá khi có "quên hết", và tệp biến mất cùng lượt cuối (`old_monitor.rs`) |
| `memory/remember` và `memory/forget` (riêng tư) | `pai-memory` | điều một người dặn đèn từ nay về sau, và việc rút lại một điều trong đó (hợp đồng [0.263](../contract/0.263.md)): `from_now_on` và `not_any_more` của mô hình, không bao giờ có khi trả lời ghi chú của một chương trình. Lời dặn là của ai do `pai-mind` ghi, theo khuôn mặt đã nói câu đó, nếu không thì là của cả phòng. Lời dặn được gọi bằng vị trí của nó trong danh sách đã kể. Câu nói như vậy là đã được trả lời, có lời hay không (`acted`). | `{op: asked, at_unix_ms, text, person?, until_unix_ms?}`; `{op: asked_back, id, person?}` |
| `memory/recall` (riêng tư) | `pai-memory` | như trên; và `recall {words?, from?, to?}`, mô hình có thể gọi để nhớ lại khi điều được hỏi không có trong những gì nó được cho biết: chỉ là đọc, theo lời của chính nó, theo ngày (tối đa 14), hoặc cả hai, trong 2 s | |
| `gate/ask_stop` (riêng tư) | `pai-gate` | `stop`, khi mô hình thấy người đó bảo đèn dừng hoặc im, dù nói bằng cách nào (hợp đồng 0.122): `pai-gate` báo cho mọi chương trình trên `act/request`. Được nhờ trước mọi việc khác trong cùng câu trả lời, và nhờ thêm một lần với cùng id nếu không ai xác nhận. Một câu mới hơn ("Okay.") không làm mất nó, vì nó chỉ kết thúc những gì được yêu cầu trước khi câu của nó kết thúc: phần còn lại của câu trả lời của mô hình khi đó chỉ được đọc để tìm lệnh dừng. Câu rút lại nó ("No, go on.") thì có. Không có kết quả nào theo sau và `mind/decision` không ghi hành động nào. Câu mà danh sách của `pai-mind` coi là dừng hoặc tạm dừng không bao giờ tới bộ óc | `{line, said_us}`, lúc câu kết thúc |
| `search/ask` (riêng tư, chỉ nhận trả lời của `pai-search.service`) | `pai-search` (của voice-removals-b, #11876 21/12 12:21) | `web_search`, mô hình có thể gọi trong một câu cho điều nó không tự biết (thời tiết, tin tức, tỉ số): là đọc, không phải hành động, nên không có hành động nào vào quyết định và không chờ kết quả. Câu trả lời nói rằng nó đang tra; điều tìm được nói ở một lượt riêng ([Tra cứu nhanh trên web](#tra-cứu-nhanh-trên-web)). Mô hình được báo tất cả những gì tìm được, tối đa 5 kết quả, mỗi kết quả 1.000 ký tự, hoặc một mã ngắn (`late`, `unavailable`, `failed`, `nothing_found`, `no_query`) và nói ra điều đó. Như của giọng nói, công cụ dặn rằng giá tìm được có thể đã cũ, và giá sản phẩm của Autonomous chỉ lấy từ trang của chính autonomous.ai. Lần tìm thứ hai không bao giờ phải chờ lần đầu: mỗi lần gọi lấy client ra riêng. Không bao giờ thành việc của agent. Câu hỏi không bao giờ được ghi log | `{query}` (tối đa 256 ký tự); trả về `{results: [{title, url, text, date?, score?}]}`. Phía bộ óc của các dòng hợp đồng cho đến khi dòng của hợp đồng có (`search.rs`) |
| `camera/glimpse` (riêng tư, chỉ nhận trả lời của `pai-eyes.service`) | `pai-eyes` | `see` (`see.rs`, contract 0.237), mô hình có thể gọi trong câu của một người cho điều chỉ mắt mới trả lời được (một cái nhãn, vật ai đó giơ lên): một ảnh chụp ngay lúc đó, cạnh dài 640, trong 0,5 s, đưa cho chính mô hình trò chuyện làm câu trả lời của công cụ. Kèm theo: ảnh chụp bao lâu sau lời người nói, rằng không ai nhìn mà biết được một người là nam hay nữ (`somebody`), và `your_head: was moving` khi thân đèn đang làm một động tác. Đầu đèn không quay vì việc này. Nếu trong cùng câu trả lời có `look` hoặc `set_pose` được yêu cầu trước đó ("Bên trái bạn có gì?") thì chờ động tác đó kết thúc trước, tối đa 4 s, và ảnh phải được chụp sau lúc ấy; nếu khi đó đầu vẫn còn quay thì báo `was moving`. Khi không có ảnh: `camera_closed` (nắp trượt hoặc tắt tiếng), `asked_not_to_look` (`watching_desk` đang tắt), `no_picture` hoặc `away`. Lượt nói bắt đầu sớm không chụp ảnh nào trước khi biết câu đó dành cho đèn, và ghi chú của chương trình không có `see`. Ảnh chỉ nằm trong một câu trả lời đó: bản ghi trong ngày có `a picture` thay vào, nhật ký chỉ có kích thước |
| `tasks/targets` (riêng tư, chỉ nhận trả lời của `pai-tasks.service`), và các topic được giữ | `pai-tasks`; `pai-cloud`, phần cài đặt, `pai-gate`, `pai-voice` | `status {of}`, mô hình có thể gọi khi có người hỏi những gì đã được cài đặt (hợp đồng 0.188): là đọc, như tìm kiếm. `computer`: Harness đã đăng nhập chưa, và từng máy tính, `office` trước rồi các máy khác theo số, không bao giờ theo tên máy hay bí danh lấy từ tên đó, cùng các agent trên máy và máy có đang trực tuyến không, và việc mới sẽ được giao cho ai, trong 1,5 s. `usage_reports`: `reports/state`, cùng ai đã dừng và khi nào. `voices`: tên các giọng đèn có, do mind tự biết. `settings`: `speaker/volume` (thư nào cũng có, kèm skill đang giữ âm lượng thấp và đến mấy giờ, lấy từ `output/caps`), `setup/language`, giọng đèn đang nói (`setup/voice`), camera có đang mở không (`gate/senses`), và đèn có được để ý người ta làm gì và đọc nét mặt không (`consent/state`, chỉ từ giọng nói); mục nào không ai báo thì được nêu trong `not_known_just_now`. `yourself`: đèn đang chạy bằng gì, `language_model`, mô hình đang trả lời cuộc nói chuyện này và có phải bằng khóa riêng của một người không, điều mà chính bộ não biết, và `agent_on_you`, agent trên đèn nhận các việc dài hơn (`tasks/engines`, cũng có bên cạnh `computer`). Trang nói về thân đèn (`body.md`) cho biết đèn có cả hai và tự xem tên của chúng. Khi không có trả lời, mô hình được báo bằng lời "not known just now: the part of you that knows doesn't answer"; journal ghi rõ `away`, `late` hay `failed`. `accounts`: `services/linked`, hỏi `pai-services`, chỉ cho câu của một người (`{line}`): tên từng dịch vụ đã liên kết và dịch vụ nào phải liên kết lại; khi không ai biết chắc người hỏi là chủ của chúng thì báo như vậy ([0.191](../contract/0.191.md)) | `{}`; trả về `{targets: [{alias, engine, name, agents, status, installed}], signed_in}` (`status.rs`) |
| `voice/say` (action riêng tư) | `pai-voice` | lời của một khoảnh khắc | `{skill: mind, text, exact, expires_in_ms: 10000, start_before_us: bây giờ + 3 s}` |
| mô hình nhanh | relay | một vòng để trả lời và hành động, thêm một vòng để nói hành động ra sao, trừ khi lời của vòng đầu đã nói điều đó; một vòng cho một khoảnh khắc hoặc một `talk` | xem "Mô hình" |

Mỗi yêu cầu gửi một bên hành động mang id của hành động (`<decision>-a<n>`), nguyên nhân của nó
(câu) và một claim ở mức ưu tiên của người, giữ 10 s trên đồng hồ đơn điệu của máy. Bên hành động
từ chối, không có mặt hoặc không trả lời trong 1,5 s thì mô hình được báo bằng một mã ngắn
(`not_there`, `no_answer`, `not_allowed`, hoặc `why` của nó), và mô hình nói ra điều đó. `not_there` được báo bằng lời, và ngay sau
lời gọi còn kèm rằng hỏi lại lúc này thì câu trả lời vẫn thế: thiếu điều đó, đèn thử xem lịch hai lần và mất 18 giây (29/12). Với lời
gọi của một câu trả lời trước đó thì không nói vậy, vì đến lúc ấy bên đó có thể đã có mặt.

Một hành động mà bên hành động đã nhận chỉ được nói là đã làm xong khi kết quả của nó nói vậy
(`act/progress`, bài kiểm tra 35 trong danh sách của bộ óc, `src/outcomes.rs`). Sau các hành động
của một vòng, bộ óc chờ kết quả của chúng cùng lúc, tổng cộng tối đa 1,5 s (0,3 s cho một động tác,
một tư thế đứng hay một kỹ năng khi người chưa nghe thấy gì: nó kéo dài vài giây, chờ chỉ là im
lặng), rồi báo cho mô hình
`state` của từng hành động: `done` khi là `did`; `failed`, `dropped` hoặc `cut` kèm `ok: false` và
lý do của bên hành động; hoặc `started` khi chưa có kết quả (cái gật đầu còn đang làm, một kỹ năng
dài), được nói là đang làm, không bao giờ là đã xong. Một yêu cầu bị bên hành động từ chối thì không
có kết quả và không được chờ. Trên Linux, kết quả chỉ được nhận từ `pai-body`,
`pai-schedule`, `pai-skills`, `pai-tasks`, `pai-voice` và `pai-world`.

Khi người đó chen ngang lời của bộ óc, câu tiếp theo được trả lời với hiểu biết đó (bài kiểm tra
161 trong danh sách của bộ óc, `src/repair.rs`). Bộ óc giữ các quyết định có lời đã được nói ra,
8 cái mới nhất, mỗi cái trong 20 s. Giọng nói kết thúc những lời đó bằng một kết thúc trên `act/progress`: lần nói
của chính bộ óc, `cut` bởi `person`, hoặc câu trả lời giọng nói đã nói cho một câu, mà pai-world kết
thúc là `cut`. Một lần cắt bởi một yêu cầu cao hơn ghi tên yêu cầu đó, và không phải là chen ngang.
Câu tiếp theo trong vòng 20 s được thêm một ghi chú, một lần: người đó có thể chưa nghe phần còn lại,
điều họ nói bây giờ được ưu tiên, và phần bị cắt chỉ được nhắc lại khi họ hỏi, thật ngắn.

**Nói lại lời vừa rồi** (`say_again`, `src/say_again.rs`). Khi người vừa nghe trọn câu trả lời muốn nghe lại, mô hình gọi hàm này và
bộ óc nói lại đúng từng lời, không hỏi mô hình lần nữa. Nói ngắn hơn, đơn giản hơn, hay chỉ một từ họ nghe chưa rõ thì mô hình tự
nói. Nếu không có lời nào như thế, mô hình được cho biết `nothing_to_repeat`. Khi ai đó đang cần giúp thì không có hàm này.

**Lời bị cắt được giữ lại** (`src/held.rs`), dù bị cắt bởi một câu "chờ" hay bởi điều gì khác. Câu ngay sau đó được cho biết họ đã nghe
gì và chưa nghe gì; mỗi câu sau nữa chỉ được cho biết rằng vẫn còn một phần được giữ. Có nói tiếp ngay bây giờ hay không được hỏi
riêng (`src/rest.rs`), hỏi mô hình được suy nghĩ trước, ngay khi họ vừa ngừng. Các câu này, dù có suy nghĩ trước hay không, đều gửi tới mô hình của cuộc trò chuyện (`--judge talk`, như trên đèn), giống câu hỏi lời nói dành cho ai: ở mô hình riêng của dòng suy nghĩ, các suy nghĩ và hình ảnh của nó xếp hàng phía trước.
Về phần vừa bị cắt ngay trước câu này có hai câu hỏi cùng lúc, mỗi câu trả lời bằng một từ: họ có muốn nghe phần còn lại không, và trước đó họ muốn gì: có gì cần đổi, cần làm hay cần trả lời, muốn nghe lại phần đã nghe, hay không gì cả. Câu thứ nhất cũng được hỏi không suy nghĩ trước: nếu từ đó là "không", câu trả lời của cuộc trò chuyện đã xong và không gọi việc gì có tác dụng lâu dài, thì nói ngay. Câu thứ hai cũng được hỏi như vậy: nếu hai từ đó là "có" và "không gì cả", còn câu trả lời của cuộc trò chuyện đã xong và không gọi hàm nào, thì phần còn lại được nói tiếp ngay, cho người chỉ đang lắng nghe. Trong 23 người muốn nghe lại một câu thì có một người khi ấy nghe câu kế tiếp (29 tháng 12). Nhật ký ghi lại đã đi theo cách nào. Còn lại, trước khi có trả lời thì chưa nói và chưa làm gì, kể cả khi câu trả lời của cuộc trò chuyện đã xong.
Về những phần từ trước đó mà họ đã bảo đèn "chờ" thì chỉ có một câu hỏi. Với câu trả lời mà họ chỉ nói chen vào, khi đã có câu khác tiếp theo thì không hỏi gì nữa: mọi câu trả lời đều phải chờ câu hỏi ấy, mà không ai quay lại (29 và 30/12); cuộc trò chuyện được cho biết rằng câu trả lời ấy bị cắt ở đó và nó không có những lời còn lại. Câu hỏi đó (`src/rest_later.md`), mới nhất trước, kèm mỗi câu trả lời bắt đầu cách đây bao lâu và từ đó đã nói những gì: điều họ nói bây giờ có phải về một trong những câu trả lời ấy không? Ai hỏi lại đúng câu hỏi cũ thì muốn nghe trả lời từ đầu, nên không được nghe phần còn lại cũ. Câu này hỏi mà không suy nghĩ trước: mô hình viết vài lời về điều họ đang nói tới, rồi một từ ở dòng riêng, và từ đó là câu trả lời ngay khi có. Trước phần đó họ muốn gì thì chỉ hỏi khi đó là phần họ muốn. Khi cuộc trò chuyện đã gọi một việc có hiệu lực lâu dài, như hẹn giờ hay đổi cài đặt, thì họ đã yêu cầu điều mới: việc đó không chờ câu hỏi này nữa, và phần còn lại vẫn được giữ. Việc lấy mất điều gì đó, như quên hay hủy, thì vẫn chờ. Mã đăng nhập bị cắt giữa chừng thì không hỏi và không tự nói tiếp. Câu hỏi nào
hỏng vì dịch vụ im lặng thì coi như không có trả lời. Nếu họ chỉ muốn phần còn lại,
bộ óc nói nó đúng như đã viết, cùng các động tác chưa làm, từ đầu câu bị cắt, đúng chỗ giọng nói cũng bắt đầu lại một câu ([hợp đồng 0.476](../contract/0.476.md)), và bỏ câu trả lời kia đi. Nếu họ còn muốn điều khác nữa,
điều đó được trả lời trước, bởi một cuộc trò chuyện được hỏi lại mà không có lời của phần còn lại, rồi mới đến phần còn lại; nhưng nếu câu trả lời ấy kết thúc bằng một câu hỏi cho họ ("Mình gọi ông ấy là gì nhỉ?") thì đến lượt họ nói, và phần còn lại chờ câu tiếp theo. Riêng với câu tiếp theo ấy chỉ hỏi xem họ có quay sang chuyện khác không (`src/rest_turns_away.md`), vì đã biết là họ muốn nghe phần còn lại: nếu trả lời rõ là "không", phần còn lại đến ngay sau câu trả lời; còn lại thì nó là một trong những phần bị cắt từ trước. Nếu câu trả lời vừa thay đổi điều gì đó cho họ rồi hỏi về chính điều đó ("Thế này ổn hơn chưa?") thì không ai phải trả lời, và phần còn lại được nói tiếp. Nếu họ muốn nghe lại phần đã nghe (cuộc trò chuyện tự kể, có đủ lời), nếu là "không", hoặc không có trả lời, nó được giữ cho câu tiếp theo. Khi có người
khác mới vào từ lúc đó, nó chờ đến khi người ấy đi. Phần còn lại là của người được trả lời: ai được biết chắc là người khác thì không
được cho biết và cũng không thể bảo đèn nói tiếp, và nó vẫn được giữ cho người đầu tiên. Khi không ai phân biệt được, nó được
đưa ra, nhưng lời nói với một người đang cần giúp thì chỉ cho câu ngay sau đó. Người khác nói chen vào một câu trả lời như thế
cũng không được cho biết lời của nó. Một yêu cầu mà chưa ai nghe được câu trả lời, vì có người nói tiếp, thì vẫn đang chờ: nó đứng trong
cuộc trò chuyện ngay trước câu mới, kèm ai đã nói và điều gì đã được làm cho nó; nếu là lời của người đang cần giúp thì câu trả lời đó cũng là để giúp họ; lời của người đang cần giúp thì không đưa cho ai khác. Lời bị cắt được bỏ đi khi phần còn lại đã nói xong, khi có một "dừng" sau đó (nói hoặc
nhấn), khi quên, hoặc sau 10 phút. Câu trả lời bị cắt khi còn đang viết chỉ
có phần đã viết: ghi chú chỉ được đưa một lần, và mô hình nói tiếp bằng lời của nó. Một điệu nhảy bị câu "chờ" dừng lại
đi tiếp bằng dấu `[go_on]`, được dạy trong ghi chú đó, từ đầu: đó là động tác mà kết thúc của nó ghi tên lời yêu cầu của `pai-gate` (`by_ask`).

Một câu được xác định là gọi đèn, bằng tên hoặc bằng cách chạm, mà không có lời nào đến được (0.198), cũng
được trả lời. Mô hình được bảo rằng có người đã gọi, rằng không lời nào của họ đến được, và những gì biết về
âm thanh đó; nó nhờ nói lại, hoặc im lặng và đèn chỉ nhìn. Nó không có hàm nào, vì không có gì đọc được để
làm theo, trừ khi một câu cũ hơn đang chờ có lời. Câu chỉ có dòng suy nghĩ cho là nói với đèn thì không ai trả lời.
Câu mà nhận dạng giọng nói thất bại (`words_unknown`) thì mô hình có 3 s cho những lời đầu tiên (`UNHEARD_WITHIN`), quá
thời gian đó thì coi như thất bại và đèn nói điều gì đang trục trặc: trên một đường mạng mà không kết nối nào mở kịp, mô
hình cũng được hỏi qua chính đường đó, và đèn đã chờ 10,1 s cho đến khi client tự bỏ (sl1 trên #13165, 30/12, 1,5 s mỗi
chiều). Mô hình trên đường mạng tốt đã bắt đầu trả lời trước lúc đó; câu đã nghe được lời thì vẫn chờ như cũ.

Bên nào đang nhận bộ óc hôm nay được ghi trên #11876: `pai-body` và `pai-voice` có; `pai-actions`
chưa; `pai-skills` có trong #11808; `pai-memory` chỉ cho gợi lại (#11841). Tác tử (`tasks/run`, cần
người đồng ý ở câu sau) thuộc #11875, không nằm trong danh sách của bộ óc.

## Khi tác nhân chờ câu trả lời

Khi tác nhân trên máy tính cần bạn trả lời để hoàn thành công việc, nó đánh dấu
câu hỏi cho `pai-tasks` ([0.485](../contract/0.485.md)). Đèn đọc câu hỏi và
giải thích điều gì sẽ xảy ra nếu bạn đồng ý. Dấu này không được đọc lên.
Nếu câu hỏi chỉ có trên màn hình máy tính, đèn cho bạn biết cần trả lời ở đó.

## Nó trả lời gì

- **Cửa chat** (`--listen`, mặc định `127.0.0.1:18454`; không còn là đường của giọng nói: bản đánh giá
  dùng nó): `POST /v1/chat/completions`, mô hình
  `lamp-mind`, dạng luồng. Chữ của mô hình được gửi tiếp từng mảnh đúng như viết, nên giọng nói tự
  cắt những từ đầu. Câu trả lời trọn vẹn kết thúc bằng `[DONE]` (kể cả câu chỉ hành động, không có
  lời); câu bị cắt thì không; câu không nói gì và không làm gì nhận 502.
  Khi không lấy được cổng, hoặc hỏng về sau, nhật ký ghi lại và chương trình vẫn chạy tiếp mà không có cửa này.
- **Lệnh dừng chỉ mô hình nghe tiếng dừng nhận ra, trong một âm thanh đã cắt câu trả lời (`cut_answer`) mà không có từ nào,**
  thì không phải lệnh dừng (một tiếng lách cách): hết tạm dừng, câu đó được chốt là không dừng cũng không tạm dừng, và
  câu trả lời được nói tiếp như sau mọi âm thanh như vậy, kể cả khi lệnh tạm dừng đã làm đèn im trước khi
  câu đó bắt đầu. Nếu không đọc được âm thanh, hoặc chỉ có bộ
  nhận dạng hay bỏ sót tiếng "stop" nhỏ đọc được (`words_unknown`), thì đó là một lời bảo dừng, và câu trả lời kết thúc.
- **Câu trả lời** đi ra qua **`act/ask`** từng đoạn, mỗi câu trả lời là một lời nói (`talk`, hợp đồng
  0.153, 0.160), và `pai-act` chuyển từng đoạn cho giọng nói: bộ óc tự bắt đầu khi `pai-mind` chốt câu đó là nói với đèn, với lời mà `hearing/line` có; phán quyết đến trước thì chờ lời của nó. Mỗi
  đoạn là những gì viết thêm từ đoạn trước, nhiều nhất 900 byte, đoạn cuối có `ended`. Giọng nói nói
  chúng trong lượt nó giữ mở cho câu đó, và `act/progress` của lời nói cho biết bao nhiêu đã được nghe.
  Câu mới, một "dừng" hay "chờ", hoặc nút dừng thì kết thúc nó. Khi giọng nói còn báo đang trả lời câu
  đó (`voice/now`), bộ óc vẫn đợi, dù lời nói phải chờ hay kéo dài bao lâu.
  Một câu cũ hơn được chốt muộn thì đợi đến khi không còn câu nào đang được trả lời; câu còn đang đợi ở chính bộ óc thì không ai
  đang trả lời nó, dù giọng nói vẫn giữ chỗ cho nó (`still_answering`).
  Khi có người nói chen vào, giọng nói đứng yên và báo ngay nó dừng ở đâu (`silent` và `heard` trên `voice/now`, hợp đồng
  [0.405](../contract/0.405.md)): câu trả lời kế được bắt đầu từ chỗ ngừng của họ đã biết họ nghe được đến đâu. Nếu họ nói với
  người khác thì câu trả lời trước đi tiếp, và không có gì được giữ lại.
- **Khi không có câu trả lời:** ai đã gọi đèn thì được nghe vì sao, bằng một trong vài câu có sẵn của đèn, bằng ngôn ngữ của chủ:
  mô hình từ chối, quá lâu hay hỏng; hết hạn mức; mất internet; hay lời không thành tiếng được. Có internet lại thì đèn cũng nói,
  nếu có người ở đó và chưa ai nói gì thêm. Khi không có trí óc thì `pai-act` nói, và `pai-speak` giữ sẵn tiếng của các câu ấy
  ([hear-and-speak.md](../hear-and-speak.md#when-there-is-no-answer)). Khi `pai-voice` còn chạy thì nó tự nói như cũ.
- **Lời nói về tự hại** (`care.rs`, crate `pai-care`): trí óc tự kiểm tra lời của mỗi `hearing/line` đã xong, dù bên ghi có đánh dấu
  `harm` hay không, và trả lời ngay, bất kể câu đó nói với ai. Các cụm từ, các câu chỉ nơi giúp đỡ và lúc nào còn nợ câu đó là của
  giọng nói, nay nằm trong crate, nên hai bên kiểm tra như nhau. Khi `voice/care` có bên ghi, giọng nói đọc câu chỉ nơi giúp đỡ.
  Khi không có, câu trả lời của trí óc kết thúc bằng câu đó: sau lời của mô hình, hoặc một mình khi mô hình hỏng, hay khi lời không thành tiếng được. Câu đó chỉ được
  tính là đã nói khi đã nghe trọn; chưa trọn thì câu trả lời kế tiếp kết thúc bằng nó. Trong năm phút không nói lại, trừ khi họ hỏi
  gọi cho ai. Lời của chính đèn vọng lại không phải là của ai cả. Khi một câu trả lời như thế bị cắt và ba giây sau không ai nói gì,
  đèn nói một lần rằng nó vẫn ở đây, kèm câu đó (`still_here`); tắt tiếng thì bỏ qua. `PAI_REGION_FILE` và `PAI_CARE_LINES_FILE` là bản sao hai tệp của
  giọng nói mà unit trao cho, đọc khi trí óc khởi động.
  Trong lượt chăm sóc đó, mô hình không được mời gọi một kỹ năng, việc của tác nhân, hay một hành động theo tên
  riêng; một lời gọi vẫn tới được cũng bị chặn ở đó. Nhìn, một thiết lập (đèn, âm lượng, dừng lại) và ngủ đều có
  hàm riêng của chúng và vẫn còn; một dấu trong lời nói vẫn có thể gọi tên một cảm xúc hay một ánh đèn, không bao
  giờ một hành động. Có một lối ra bên cạnh (lời của PM, 26 Dec, 0.339): một tin nhắn gửi cho người được nêu tên,
  qua kỹ năng mail riêng của đèn, đọc to và chỉ gửi khi họ gật đầu. Khi kỹ năng đó có mặt và là kỹ năng gốc (chưa
  bao giờ là một kỹ năng tự tạo trùng tên), start_skill chỉ được mời cho riêng nó; cửa cũng để lời gọi ấy qua theo
  cùng hai dấu hiệu đó. Nếu không có, start_skill không được mời chút nào và đèn nói thẳng điều đó.
- **`mind/hear`** (riêng tư, unit của giọng nói): `pai_msgs::MindHearRequest`, có kiểm tra. Một ghi chú
  không ai nói: được trả lời ngay, và được diễn đạt như một câu, bằng một lời nói mang id của ghi chú. Với
  `again` thì đó là lúc lần đọc thứ hai của một câu đã nghe kết thúc (khi tách hai mô hình nghe), và câu ấy được trả lời ngay lúc đó, theo
  lời đúng hơn. Có `none_heard` nghĩa là lần đọc ấy không thấy lời nào trong tiếng: câu chỉ do dòng suy nghĩ cho là
  nói với đèn thì không còn là một câu (0.232), trừ câu trong lượt chăm sóc; câu khác giữ lời đọc lần đầu. Phán quyết `call/verdict` cuối cùng của câu ấy rút lại tiếng gọi (`said_to: not_known`). Lời nói về tự hại (`harm` của `hearing/line`) được trả lời ngay, không đợi phán quyết; một ghi chú
  và một câu của người không bao giờ được trả lời chung.
- **`mind/moment`** (riêng tư, `pai-act.service` với user `pai`; ngoài Linux và trong container của đèn ảo thì nhận cả user của chính bộ óc): `{talk, opening,
  deadline_ms}` trả về `{taken, said}`. Xem "Khoảnh khắc" và "Lời của dòng suy nghĩ".
- **`mind/decision`** (sự kiện): `{id, cause, cause_id, acts, said, quiet}`, đúng kiểu
  `MindDecision` của hợp đồng, được kiểm tra trước khi phát. Chỉ tên và thiết lập đóng, không bao
  giờ có lời. Mọi câu nói với đèn đều có một quyết định, kể cả câu bảo dừng, câu bảo chờ và câu bị bỏ qua
  (`Mind::decides_nothing`, [0.349](../contract/0.349.md)). `models` ghi tên các mô hình đã trả lời, mỗi tên một lần
  ([0.422](../contract/0.422.md)). Giọng nói nhìn vào đó trong lúc đợi câu trả lời:
  khi bộ óc nó đã hỏi không còn chạy, hoặc đã khởi động lại, câu trả lời coi như thất bại và người đó được báo ngay.

## Một câu, từng bước

Khi kết luận một câu không dành cho đèn, bộ xét gửi người nghe qua `call/verdict.said_to` ([0.425](../contract/0.425.md)). Kết luận tại chỗ ngắt chỉ được dùng khi vẫn đúng với câu cuối cùng. Câu gọi đèn, bảo dừng hoặc bảo chờ không có trường này.

1. Câu đến từ một trong hai cửa. Câu mới hơn của chính người đang được trả lời dừng câu trả lời cũ ở mảnh kế tiếp. Câu của người khác, hoặc không biết của ai, được trả lời sau câu đó (`behind.rs`, [0.506](../contract/0.506.md)).
   Khi không biết câu mới là của ai và chưa ai nghe được chữ nào của câu trả lời, bộ xét được hỏi ngay ở chỗ ngắt của câu mới: lời ấy có phải phần còn lại của câu trước không (`goes_on.md`)? Nếu phải, cả hai câu nhận chung một câu trả lời. Không ai phải chờ câu hỏi này.
   Câu trả lời mà lời của nó đã được nghe thì đọc nốt vòng của mô hình, tối đa 3 s
   (`PROMISED_WITHIN`), và nhờ các hành động mô hình đã gọi, vì lời của nó đã hứa. Nó không nói
   gì thêm và không hỏi vòng thứ hai. Nếu câu mới hơn rút lại câu trả lời thì các hành động đó
   không được nhờ: bất kỳ từ không nào, hoặc "not", "wait", "actually", "instead" hay "hold"
   (`repair::takes_back`, lỏng hơn lời không của một việc, nên "No, not that." cũng tính).
   Lời đồng ý cho một việc đang chờ (một lá thư sắp gửi) chỉ được chuyển đi khi không còn ai đang nói (kể cả giọng của người khác bắt đầu sau lời đồng ý, [0.531](../contract/0.531.md)), và khi sau nó không có
   lời rút lại nào, dù ai nói và nói với ai: "No, don't!" giữ lá thư lại, câu hỏi vẫn còn mở và đèn hỏi lại (`Whose::no_behind`).
   Lời của một người chắc chắn là người khác chỉ giữ lại được một lần. Đèn chờ người đang nói tối đa 15 s.
2. Góc nhìn thế giới, điều bộ nhớ gợi lại và các cài đặt đang có được đọc cùng lúc.
3. Mô hình được hỏi với nhân cách, khoảnh khắc, điều bộ nhớ gợi lại, và các hành động nó được nhờ. Nhân cách gồm đèn là ai, thân đèn có những gì, rồi đèn nói thế nào (`PERSONA`). Phần đèn là ai lấy từ `deploy/robots/lamp/thought/character.md` của robot, đúng tệp mở đầu dòng suy nghĩ ([thought.md](../thought.md)), nên câu trả lời, một khoảnh khắc và một `talk` đều cùng một nhân cách. Tệp được gắn sẵn khi build: thiếu tệp thì build lỗi. Thân đèn có những gì nằm trong `body.md` của robot, ngay bên cạnh và cũng được gắn sẵn như vậy, để khi có người hỏi thì đèn biết mình có loa, có mắt, có động cơ chứ không đoán; dòng suy nghĩ chưa đọc tệp này. Cách đèn nói là một tính cách, không phải luật (PM lúc 11:54 và 12:21 trên #12464): một đứa trẻ tò mò, câu ngắn, ấm áp, lời thường ngày, hỏi về thứ ngay trước mặt hoặc thứ nó nhớ rồi lắng nghe, được cho thấy qua vài khoảnh khắc mẫu ("Đó là cà phê à?", "Đi nha sĩ thế nào?") thay vì một danh sách điều không được nói. Khi được nhờ làm một việc mà một hàm của nó làm được, nó gọi hàm đó và nói kèm vài lời (tìm trên web tự nói lời của nó, còn việc hủy tìm thấy gì thì chưa biết trước khi xong). Khi có lời bên cạnh lời gọi và hành động làm đúng điều được nhờ thì không có vòng nào sau đó nói lại (`acts::said_already`, bước 6; nếu lời đó chỉ đến từ `say` của các lời gọi, điều này chỉ đúng khi mọi lời gọi trong vòng đều có `say` riêng: hẹn giờ đặt cạnh một động tác không kèm lời vẫn được nói ở vòng sau, #13174; lượt nhìn lại vẫn có thể chạy, và không nói gì): một lời gọi không kèm lời phải chờ hành động và thêm một vòng hỏi cloud nữa mới có từ đầu tiên, 6 trên 8 lần được nhờ làm trên Nova (29 tháng 12). DeepSeek hoàn toàn không viết lời nào bên cạnh một lời gọi (Jade, các câu nhờ t1 đến t12, 29 tháng 12: vòng 1 là lời gọi với 0 từ, vòng 2 mới là lời), nên hàm của mọi skill (`run_skill`, hàm riêng của một skill) có một tham số `say` riêng, giống của tìm trên web (`acts::tools`): skill có thể còn báo hay hỏi gì đó khi chạy, nên đó là điều người nghe trong lúc chờ, giống của một lượt nhìn. Một động tác (`act`, `look`, `set_pose`) không có: khi có, đèn gọi hàm ở chỗ trước đó nó chỉ đánh dấu, và người kể một cảm xúc chỉ nhận được một cái nghiêng mình và hai từ, 12 trên 90 (#13270). Khi mô hình không viết lời nào bên cạnh lời gọi, lời đó được nói lúc hành động bắt đầu, ở đúng chỗ nói lời của tìm trên web (`search::say_of`, lời của từng hành động theo thứ tự), được nghe và giữ như lời của câu trả lời, nên `acts::said_already` bỏ vòng sau đó; skill không bao giờ nhận lời đó, và phần lời gọi được giữ lại để báo hoặc so sánh về sau cũng bỏ nó ra. Hai trong các khoảnh khắc mẫu là một động tác được nhờ ("lắc lư vui vẻ"). Hai khoảnh khắc nữa cho thấy lúc nó chỉ được gọi tên mà không ai hỏi gì: nó quay sang họ và nói "Mm-hm?" hoặc "Yeah?" (26 tháng 12). Chuyện ngoài kia thì nó tra, và khi tra không ra gì, nó thắc mắc cùng người đó ("Ngồi đây không biết được. Trời đang mưa à?"). Việc dài hơi người ta giao (viết ra một bài tổng hợp, tìm hiểu giúp họ một điều cần thời gian, so sánh các lựa chọn thành một bài viết, làm một tệp) là việc của agent: khi có `start_agent_task` thì nó giao việc đi và nói lại điều hàm ấy trả lời. Câu hỏi trả lời được trong một hai câu thì nó tự trả lời. Khi nhân cách không nhắc tới agent ở đâu và lượt tra web được dặn là "ngay", đèn tự tra rồi tự trả lời các việc được giao: chỉ một trên bốn việc đến tay agent (Jade, 29 tháng 12). Nhân cách giống nhau cho mọi câu (#13151), nên nó nói "khi có start_agent_task"; ví dụ về lời giao việc ("Okay, my agent's on it") nằm trong mô tả của chính `start_agent_task`, nên đèn có agent không nhận việc thì không bao giờ được cho thấy cảnh đèn hứa làm việc đó. Lời dặn cho một khoảnh khắc và một `talk` cũng nói bằng lời thường ngày, và giữ một ranh giới: lời khuyên, cùng sức khỏe, cơ thể và vẻ ngoài của người đó, được để ra ngoài.
4. Chữ của nó được gửi đi ngay khi đến. Trước những lời đầu tiên, quyết định được phát
   (`said: true`), vì pai-world gán một câu trả lời cho quyết định được nói trước khi câu đó bắt đầu.
5. Đèn gửi từng yêu cầu theo thứ tự. Nếu việc lưu hoặc cài đặt thất bại hay không được
   trả lời, đèn chưa gửi yêu cầu xoá hoặc huỷ phía sau trong cùng lượt của mô hình
   (`earlier_save_failed`). Mô hình thấy cả hai kết quả rồi mới có thể yêu cầu lại.
   Câu hỏi riêng về những lời dặn đã hết hiệu lực cũng không thể xoá lời dặn đang được giữ lại.
   Với lời nhắc một lần, đặt lời nhắc mới trước khi huỷ lời nhắc cũ. Trong khi
   `forget_everything` chờ xác nhận, chỉ những yêu cầu lưu hoặc xoá phía sau trong cùng
   câu trả lời phải chờ (`forget_pending`). Đèn vẫn có thể tắt ngay. Lệnh dừng vẫn đi trước.
   Khi một câu trả lời gọi nhiều hàm hơn số được làm (`Calls::MOST`, 8), đèn đọc tất cả và làm tám cái đầu; với mỗi cái
   còn lại, mô hình được cho biết là chưa làm (`too_many_at_once`) và gọi lại ở lượt kế nếu người ta vẫn muốn. Một lần lưu
   nằm trong số đó được tính là lưu thất bại, nên yêu cầu xoá phía sau phải chờ. Lệnh dừng thì đứng ở đâu cũng được gửi.
   Việc không có lượt kế (điều đến giờ, một lần nhìn đã hứa) chỉ làm tám cái đầu và không báo gì về phần còn lại.
   Nhật ký ghi số lượng (`10 calls in one answer: the first 8 are done, and it is told that the others aren't`). Cho đến
   30/12/2026, cái thứ chín bị bỏ mà không ai được báo: trong mười lời nhắc cần huỷ còn lại hai, mà đèn nói đã huỷ hết.
   Khi được gọi lại, dù làm xong hay bị từ chối, các câu sau được cho biết đúng kết quả ấy, không còn nghe là "quá nhiều" nữa.
6. Nếu đã hành động, mô hình được hỏi tiếp, được cho biết hành động ra sao và vẫn có các hàm: nó nói kết quả, hoặc làm
   bước kế ("hủy hẹn giờ" thì đọc các hẹn giờ, rồi hủy một cái). Lượt không gọi hàm nào là lượt cuối; mô hình gọi mãi thì
   dừng sau 8 lượt (`MOST_ROUNDS`). Khi có điều người ta đã dặn đèn từ đó về sau, một câu hỏi nhỏ đi bên cạnh câu trả lời:
   câu này có thôi dặn điều đó không (`let_off.rs`, hợp đồng 0.419)? Điều đã thôi được rút lại sau khi câu trả lời đã nói xong,
   bằng yêu cầu của `not_any_more`; "chỉ lần này" không đổi gì. Nếu lời đáp đã nói xong mà câu hỏi nhỏ ấy vẫn chưa có kết quả, nó được hỏi thêm một lần nữa song song, và kết quả thứ hai chỉ được tính khi lần đầu không có kết quả; cả hai lần dùng chung thời gian của một lần, 90 giây. Trước đây không có kết quả bị hiểu là "chưa thôi gì cả": đèn nói "Okay, I'm back." mà điều đã dặn vẫn còn đó (30/12, #13165). Câu kế của cùng người đó, nói khi chưa có kết quả, được hỏi
   chung với câu trước, và chỉ kết quả ấy được tính ("Khoan, chưa đâu."). "Để sau" thì chưa thôi gì cả, và lời nói trước lúc gọi tên đèn không được tính, vì có thể là nói với người khác. Điều được giữ bằng
   `from_now_on` được hỏi lại bên cạnh câu trả lời, và câu trả lời không phải chờ gì: có ai thật sự dặn đèn điều đó không (`asked_for.rs`)? Câu hỏi được cho biết đúng những gì phần xét câu nói được biết: giọng của ai, lúc ấy đèn đang nói gì, và trước đó đã nói gì. Nếu câu trả lời không phải là có hay không, câu hỏi được hỏi thêm một lần nữa. Nếu không, hoặc vẫn không có câu trả lời, điều đó được rút lại, và khi đến lượt mình đèn hỏi người đã nói câu ấy có dặn đèn, từ nay về sau, không; họ nói có thì giữ lại. Cho đến lúc đó, điều ấy đứng sau các điều khác trong câu hỏi xem một câu nói thôi dặn điều gì, nên "nói chuyện lại được rồi" là xong và đèn không hỏi nữa; đèn chờ câu trả lời ấy trước. Không hỏi về điều thay cho một điều cũ, điều chỉ giữa hai người, và câu gõ vào. Trong mười một điều được giữ trong hai ngày có ba điều không ai dặn (28/12, #13006). `remind_when` ("khi nào tôi về thì nhắc tôi gọi ngân hàng") được giữ như một điều dặn làm một lần (hợp đồng 0.433): nó nằm trong danh sách của họ với số của nó, và chỉ `not_any_more` mới bỏ được nó. Khi dịp ấy đến, `pai-thought` cho nói ra, và nhờ bộ nhớ rút lại khi đã có người nghe. Mỗi hành động của một câu trả lời có id riêng, đếm qua các lượt. Từ khi một app trả lời,
   không lượt nào có hàm nữa: lời của app không bao giờ gọi được hàm. Sau một tấm ảnh hay một lần `recall`, không giao việc và
   không đăng nhập máy nào (`tasks::hands_over`): đèn hỏi trước. Một lần gọi hàm viết ra thành chữ (`<｜DSML｜…`)
   không phải lời nói và không bao giờ được đọc lên: câu trả lời coi như hỏng ở đó (`model::Words`).
   Những lời đầu tiên sau hành động được cách với lời trước đó; mọi mảnh khác giữ nguyên như viết.
   Lượt kế bỏ đi khi lời của lượt này đã đến giọng nói trước các hành động và mọi hành
   động đều làm đúng điều được nhờ (`ok`, kết quả `done`, không phải `already`), hoặc là một động tác,
   một tư thế đứng hay một kỹ năng còn đang làm: những lời đó đã là câu trả lời (bản dựng 22/12), và
   động tác không bị nói đến hai lần. Trừ khi chương trình còn điều phải nói (`next`, hay `tell_them` của lịch): một hẹn giờ trùng lời với hẹn giờ khác còn đang chạy, hay được đặt khi đèn chưa biết giờ, thì vẫn được nói ra. Một lần đọc, một lần tìm hay việc chuẩn bị một tác vụ không có kết quả
   như vậy, nên luôn được diễn đạt.
   Một hành động bị từ chối được kể là chưa làm: `state: not_done` cạnh mã `why`
   (hợp đồng 0.226).
7. Nếu hành động sau những lời đầu tiên, quyết định được phát lại, đầy đủ, cùng id. Câu không nói gì
   được quyết định ở cuối, với `quiet` cho biết lý do (`no_words`, `model_failed`, `usage_limit`, `model_empty`,
   `cut`, `superseded`, `acted`).
   Câu của chính đèn thay cho một câu trả lời chưa hề bắt đầu ("Sorry, my thoughts are slow just now") cũng được báo là
   đã bắt đầu như mọi câu trả lời, để giọng nói giữ lượt cho câu đó chứ không cho câu mới hơn đứng sau.

## Khoảnh khắc

Một khoảnh khắc là một `talk` của dòng suy nghĩ (bên dưới), do `pai-act` hỏi khi đến lượt nó qua `mind/moment`. Không kỹ
năng nào còn hỏi nữa: kỹ năng được dòng suy nghĩ chọn thì nói câu của nó bằng một `talk` (hợp đồng
[0.447](../contract/0.447.md)). Bộ óc hỏi bộ nhớ điều nó gợi lại cho câu ấy (tối đa 400 ms, cùng lúc với góc nhìn thế giới và
giờ), diễn đạt nó trong một lần gọi mô hình không công cụ, và nói mệnh đề đầu qua `voice/say`. Nó trả lời
`{taken, said: true}` ngay khi giọng nói đã nhận những lời đó, rồi nói phần còn lại khi đã viết xong. **Hạn là của bên hỏi:**
`deadline_ms` tính từ dấu thời gian bus đóng lên yêu cầu, không phải từ lúc bộ óc đọc nó. Giọng nói nhận lời đầu trong hạn đó,
nếu không thì không nói gì: yêu cầu gửi giọng nói hết hạn cùng lúc, và lời nhận sau hạn thì bị dừng (`cancel`). Mỗi lần một
khoảnh khắc: khoảnh khắc mới hơn, hoặc câu của người, dừng phần còn lại.

**Một `talk`, nhiều nhất một quyết định đã nói.** Bộ óc giữ chỗ một `talk` ngay trước khi lời của nó đến giọng nói, và trả lại nếu giọng nói từ chối hoặc nhận quá muộn (giọng nói không trả lời thì không biết, nên vẫn giữ chỗ: nhiều nhất là một câu không được nói, không bao giờ hai lần); nó nhớ 256 cái mới nhất. Được hỏi lại cho câu nó đã nói, hoặc đang nói, nó trả lời `{taken: [nó], said: false}` và không nói gì: quyết định của nó là `said: false`, `quiet: already_said` (lời chào hai lần trên đèn thử chính, 21/12 14:20).

**Động tác trong lời nói** (hợp đồng 0.94, 0.96 và 0.97; PM 22:46 ngày 23/12 trên #12464). Trong cùng
lần gọi viết lời, mô hình có thể viết tên một động tác hay một ánh sáng trong ngoặc vuông ngay trước cụm
từ đi cùng nó: `[nod] Yeah, I saw that.` (Không dùng ngoặc nhọn: mô hình viết lần gọi hàm của chính nó trong đó.) Nó được cho các động tác có tên (`BodyMoveRequest::NAMED`) và
bốn ánh sáng (`warm`, `dim`, `lift`, `settle`). `marks.rs` lấy từng dấu ra khi chữ đang chảy về, nên lời
được nói, được giữ và được hiện không bao giờ có dấu nào; tên lạ thì bị bỏ. Lời chỉ dẫn viết như
trong kịch bản (`*tilts head*`, `[light warms]`, `<leans in>`) và suy nghĩ trong `<think>` cũng bị bỏ, nhận ra bằng cách
viết, không bao giờ bằng từ ngữ; chữ trong dấu sao ở giữa câu, và tên tác phẩm,
thì chỉ mất dấu sao (`I *love* that`). Ngoặc vuông ở giữa câu mà không phải là dấu thì là một chỗ trống cần điền
(`I noticed it on [day].`), và chữ trong đó được nói ra. Mỗi dấu thành một
`act/request` gửi `pai-act` (`from: talk`) trước lời của nó, với `when` chỉ cụm từ, và giọng nói nhận chỗ
cụm từ bắt đầu (`marks` trên các đoạn của lời nói, nhiều nhất 32). Động tác chạy khi giọng nói bắt đầu cụm từ đó
(`voice/phrase`). Dấu mang đúng tên của yêu cầu động tác (`ANSWER-m1`), nên hai câu trả lời cho cùng một câu nói không bao giờ trùng tên, và khi lời bị cắt thì những cái còn chờ bị bỏ. Cảm xúc cũng đi theo cách đó, bằng chính dấu cho giọng nói biết phải nói những lời ấy thế nào (`ANSWER-f1`, hợp đồng [0.517](../contract/0.517.md)): cảm xúc vẫn tiếp tục thì chỉ được yêu cầu một lần, và cảm xúc đứng sau từ cuối cùng chỉ được tính khi câu nói chưa có cảm xúc nào. Khi không có lời nào, hoặc ở cửa chat,
nơi bên gọi không báo cụm từ nào bắt đầu, nó chạy ngay. Trong một khoảnh khắc hay một `talk`, các
dấu đi cùng lời trên `voice/say`, và động tác được yêu cầu theo cụm từ của nó khi giọng nói đã nhận lời,
nên lời bị giọng nói từ chối thì không có động tác nào chạy. Các hành động nằm trong quyết định. Động tác do người yêu
cầu vẫn là hàm `act`, và mô hình được nghe kết quả của nó. Dấu đầu tiên của một hành động mà chính câu
trả lời đó vừa gọi, và đã được nhận, là hành động ấy: nó không được yêu cầu lần nữa ("[bob] Like this!"). Dấu thứ hai
là thêm một lần nữa ("[bob] And again!"). Dấu ánh sáng đầu tiên cũng vậy: nó chính là ánh sáng mà cùng câu trả lời đó vừa đặt
cho họ. Đứng sau lời gọi thì nó không được yêu cầu; đứng trước, còn chờ cụm từ của mình, thì nó được rút lại. Nằm đè lên ánh sáng
của họ, nó đã che ánh sáng ấy 25 s, warm mức 3 trên orange mức 1. Lời mà một hành động có cách nói riêng ("whispers") vẫn được nói như thế.

**Lời của dòng suy nghĩ** (hợp đồng 0.33, bản dựng 22/12: người nói diễn đạt mọi câu, để đèn chỉ có một giọng). Một yêu cầu `mind/moment` có `talk` (`{id, what, answers}`, từ `pai-act` khi thực hiện hành động `talk` của một bước) nói điều được muốn: `what` là điều cần nói ("chào anh ấy"), không bao giờ là lời. `args` của nó (0.97) là cảm giác của dòng suy nghĩ cùng các động tác và ánh sáng nó nghĩ tới: mô hình được kể chúng dưới dạng dấu mà nó có thể dùng, dời hay bỏ. Với một lời cảnh báo (`hurts`), nó chỉ được cho biết lý do, không có cảm giác, động tác hay ánh sáng: cứ chín lần thì một lần có một động tác vui trong đó (31 tháng 12). Lời cảnh báo cũng được yêu cầu bằng câu riêng (`WARN_ASK`): không bảo mô hình bỏ qua sức khỏe và cơ thể của người ta, cũng không có `[quiet]`, vì có nói hay không đã được cân nhắc ở các cửa. Nó không được cho biết `hurts` nói gì: `hurts` đi cùng mọi điều muốn nói của suy nghĩ ấy, và khi có nó bên cạnh thì Qwen của chúng ta từ chối bảy trong hai mươi điều bình thường (31 tháng 12). `args.looked_up` của nó (0.423) là một lần tra cứu của chính dòng suy nghĩ mà câu này kể: tâm trí đọc các trang qua `thought/found` và kể chúng như kể điều chính nó tra được, không theo `what`, vì số trong đó có thể là của một trang cũ. Không còn trang nào thì `what` được diễn đạt như mọi câu khác. Với câu của chính đèn, nó cũng có thể chỉ viết `[quiet]`: không nói gì (`quiet: unsaid`), và `talk` được trả lời là đã nhận nên không bị hỏi lại. `args.chosen_us` của nó (0.233) là lúc bước chọn nó bắt đầu: điều đã nói từ đó thì dòng suy nghĩ chưa biết. Với câu của chính đèn, mô hình được cho biết lời của cả hai bên từ lúc ấy, hoặc từ câu cuối của người nếu câu ấy đến trước, mỗi câu kèm cách đây bao lâu, và ý ấy đến vào lúc nào giữa chúng. Trong khi nhớ lại và soạn câu nói, đèn kiểm tra xem mình đã nói điều đó chưa. Nếu đã nói rồi, đèn bỏ cả bản nháp lẫn cử chỉ đi kèm (`quiet: already_said`). Lời của người đang cần giúp được bỏ ra, trừ khi biết chắc người đang ở đó đã nói chúng. Bộ óc diễn đạt nó trong một lần gọi không có hàm nào, theo tính cách của đèn, với góc nhìn thế giới, giờ, điều bộ nhớ gợi lại cho `what`, và điều dòng suy nghĩ đang nhận biết. Nó nói qua `voice/say` như lời của một khoảnh khắc, bắt đầu trong hạn hoặc không bao giờ, và trả lời `{taken: [talk.id], said}`. Mỗi `talk.id` chỉ được nói một lần, và một `talk` có `answers` chỉ đến câu mà bộ óc đã trả lời thì được trả lời là đã nhận mà không nói gì (`quiet: already_said`): câu đó đã được trả lời ở đó, và một câu chỉ có một câu trả lời. Có `answers` thì nó trả lời câu đó của người: `pai-act` chỉ hỏi khi `pai-mind` nói câu đó là nói với đèn, bộ óc đọc lời của câu theo id từ chính điều giọng nói báo về câu đó (`hearing/line`, 16 câu có lời mới nhất, bỏ đi khi có lần quên, cả khi chỉ quên một điều (`memory/forgot_one`), và không giữ câu nào nếu không nghe được một trong hai loại quên; câu không có lời ở đó thì chỉ có lời dặn), và quyết định là `cause: line` với id của câu. Không có thì đó là câu của chính đèn: `cause: moment`, mang tên `talk.id`.

**Một điều muốn nói từ trước khi quên** (`moment.rs`). Khi bộ nhớ quên, dòng suy nghĩ buông mọi thứ nó đang giữ, nhưng không buông được một lượt nói đang chờ ở `pai-act` hoặc đang được diễn đạt. `forgot_us` của nó (0.238) cho biết bước ấy đã biết tới lần quên nào: nếu có lần quên mới hơn thì lời ấy không được nói (`forgotten`) và cũng không được hỏi lại; nếu lần quên đến khi đang diễn đạt thì lời ấy bị bỏ trước khi tới giọng nói. Từ lúc đó cũng không còn gì của lượt ấy được gửi tới mô hình nào, dù là câu hỏi nào: mọi câu hỏi của lượt đều đi qua một cánh cửa (`turn_door.rs`). Không áp dụng cho điều ai đó đã nhờ nhắc, cũng không cho một mối nguy mà mắt đèn đã thấy (`hurts`). Lời của một kỹ năng vẫn được nói, chỉ không kèm lý do mà dòng suy nghĩ đã chọn nó (`args.why`). Điều mà suy nghĩ đã thấy khi ấy (`args.seeing`) không được đưa vào câu hỏi nào nữa, kể cả bên cạnh một điều vẫn được nói tiếp.

**Lời của chính đèn khi họ đang nghe điện thoại** (`moment.rs`). Khi mắt đèn thấy ai đó đang gọi điện (`world/doing`, đủ chắc), điều đèn tự muốn nói chờ đến hết cuộc gọi (`on_a_call`), và dòng suy nghĩ giữ nó lại. Chỉ một mối nguy mà mắt đèn vừa thấy mới có thể được nói trước đó: điều muốn nói mang theo điều ấy (`hurts`, hợp đồng 0.578). Khi đó có một câu hỏi về điều muốn nói, cũng là câu hỏi của đêm yên tĩnh: có phải nói ngay bây giờ không, vì trong phòng có điều nguy hiểm (`need-danger.md`)? Không có `hurts` thì không hỏi gì và nó chờ, dù lời ấy là gì: nếu chỉ xét lời thì 4 trên 40 lo lắng nhỏ, như cơn sốt hay tiếng ho, đã chen vào bất cứ cuộc gọi nào (31 tháng 12, #13270). Một câu "có" rõ ràng thì đi tiếp như mọi lời khác, và lời ấy được cân nhắc lại: nếu lời không nói về điều nguy hiểm nào, hay chỉ là một lo lắng nhỏ, thì nó vẫn chờ; nếu không có câu trả lời cho điều đó thì câu "có" đầu tiên vẫn đúng. Nếu "không" thì nó chờ. Câu trả lời cho người ta và câu hỏi về đăng nhập vẫn chờ như trước. **Khi đèn đang nói một câu trả lời cũng vậy:** lời của chính nó chờ đến khi câu trả lời xong (`superseded`), còn mối nguy mà mắt đèn vừa thấy thì không chờ. Giọng nói ngắt câu trả lời để cảnh báo, rồi nói tiếp sau đó ([giọng nói](../programs/pai-speak.md)). Câu hỏi không được cho biết mắt đèn đã thấy gì, ở đây cũng như ở căn phòng trống bên dưới: điều muốn nói có thể là về chuyện khác, và khi có mối nguy bên cạnh thì 30 trên 40 lời nhận xét bình thường bị coi là nguy hiểm (31 tháng 12, #13270). Khi họ đang nghe điện thoại thì lời ấy được nói cả khi không có câu trả lời kịp lúc; khi đèn đang trả lời thì chỉ một câu "có" rõ ràng mới được chen vào. Lời ấy cũng không bị bỏ đi chỉ vì cuộc trò chuyện đã nhận câu họ vừa nói (`the_talks`): điều mắt thấy không phải là câu trả lời cho câu đó, nên điều nguy hiểm được nói riêng, và chỉ những lời không nói về nguy hiểm mới để lại cho cuộc trò chuyện. Ở những chỗ một điều có `hurts` sẽ bị bỏ (vì câu của họ, vì không có ai ở đó, bên cạnh người đang cần giúp, hay trong đêm yên tĩnh), một câu "không" rõ ràng chưa đủ: đèn còn hỏi liệu có ai có thể bị thương không (`may_be_hurt.md`). Hai câu trả lời rõ ràng kết thúc nó với `no_danger`; chỉ có một, hay không có, thì nó được báo theo lý do đã giữ nó lại (không có ai ở đó thì là `no_verdict`), và dòng suy nghĩ vẫn còn để ngỏ. Khi không có gì giữ nó lại, hoặc chỉ có một câu hỏi không ai trả lời, đèn hỏi thêm về những lời đã viết xong, song song với các câu khác, liệu có ai có thể bị thương không: không có câu trả lời thì nó được nói như một lời cảnh báo, không bị câu đầu tiên của ai cắt ngang; với một câu "không" rõ ràng, hay chỉ là một lo ngại nhỏ, thì như một lời nhận xét.

**Lời của chính đèn khi không có ai ở đó** (`is_for.rs`). Một lời mà dòng suy nghĩ tự chọn, không ai yêu cầu, được hỏi trước khi đặt thành câu: ở đây có ai mà lời này dành cho không? Một từ, song song với những gì khác đang được tra cho nó. Câu hỏi được cho biết ai đang ở cùng đèn, những câu cuối và điều nó muốn nói. Chỉ hỏi khi chính thế giới nói không có ai (`here.someone` là false) và không có ai trong khung hình, kể cả ở đầu kia phòng: khi có người trong khung hình, hoặc trong một phút sau khi ai đó không nhìn thấy vừa nói chuyện với nó, việc họ có mặt không cần hỏi; khi mắt không biết được thì cũng không hỏi. Bên cạnh đó là một câu hỏi chỉ về điều muốn nói (`harm.md`): nếu bây giờ không ai nghe thấy, có ai bị thương, hay có gì cháy, ngập hoặc vỡ không? Trả lời có thì nói, vì nguy hiểm là dành cho mọi người. Nếu trả lời là không, lời đó không được nói và không được đặt thành câu, và dòng suy nghĩ được báo "not said: nobody is here it is for" (`nobody_it_is_for`). Nếu không kịp trả lời thì lời đó cũng không được nói, và được báo đúng như vậy (`no_verdict`): khi ấy chưa ai nói rằng không có ai ở đây. Có `hurts` mà không có câu trả lời về mối hại thì lời ấy được nói. Có `hurts` thì hai câu hỏi nữa được gửi song song: điều muốn nói có phải về mối nguy không (`need-danger.md`), và có ai có thể bị thương không (`may_be_hurt.md`); sau một câu "không" về mối hại, hai câu "có" vẫn cho nói. Điều ai đó đã nhờ nhắc, câu trả lời và lời của kỹ năng không bị hỏi. Trước đây đèn chỉ được bảo ở cuối câu hỏi "nói thế nào" rằng nó có thể im lặng, và nó đã đặt thành câu 68 trên 68 lời dành cho chiếc ghế trống; câu hỏi này giữ lại 62 lời (28 tháng 12, #13038).

<<<<<<< f161fd696b9ee89d117a13a539c7f617a199440a
**Lời của chính đèn bên cạnh cuộc trò chuyện của người khác** (`guest.rs`). Một câu được nói với ai thì một giây sau mới biết, khi dòng suy nghĩ có thể đã chọn một lời nhận xét. Trong lúc soạn lời, đèn hỏi song song xem cuộc trò chuyện còn tiếp diễn không và điều định nói có cần nói ngay không. Cả hai câu hỏi đều kèm những lời nghe được từ lần cuối có người nói với đèn (`world/state`, `happened`), người nghe và thời gian đã trôi qua kể từ mỗi câu. Câu hỏi điều ấy có chờ được không còn kèm những gì bức ảnh của ý nghĩ đó cho thấy, nếu yêu cầu mang theo (`seeing`): chỉ theo lời, “hỏi xem anh ấy có ổn không” về một người nằm trên sàn bếp bị coi là chờ được. Điều đó không đi vào câu hỏi nào khác, cũng không vào lời nói. Khi trong tầm nhìn có người mà đèn chưa nói gì từ khi họ đến, một câu hỏi thứ ba được gửi cùng lúc với hai câu kia (`guest-hello.md`): lúc này không nói điều đó với họ thì có lạ không? Nó được cho biết họ đến cách đây bao lâu, ở gần hay phía bên kia phòng, có quay về phía đèn không, có đang tự nói chuyện không; và với mỗi câu nghe được, đó là lời của họ hay không phải của ai trong tầm nhìn, khi mắt đèn biết. Lời chào có lúc của nó, một phút sau thì đã lạc lõng: lời chào nào cũng "có thể đợi", nên trong văn phòng, nơi luôn có người nói chuyện, mọi lời chào đều bị giữ lại. Câu trả lời "có" cho lời chào đi vào cuộc nói chuyện như một lời nhận xét, không bao giờ như lời cảnh báo; nếu đèn đang đợi người khác trả lời thì câu trả lời ấy vẫn được ưu tiên. Khi soạn xong, đèn kiểm tra lại. Nếu lời nói, thời điểm hoặc người nghe thay đổi, đèn hỏi lại cả hai câu, lần này dùng lời đã soạn. Nếu chưa biết trước ý định, đèn cũng dùng lời đã soạn cho câu hỏi thứ hai. Nếu ý định ban đầu có thể chờ và đèn định im lặng vì người khác còn trò chuyện, đèn kiểm tra lời đã soạn thêm một lần trong thời hạn cũ; nếu không kịp có câu trả lời thì điều đã biết vẫn giữ nguyên, và lời ấy đợi đến khi họ nói xong. Chẳng hạn, ý định “nhắc đến cái chảo” có thể thành “Chảo đang bốc cháy!” Đèn bỏ qua bước này nếu đã loại câu bị lặp hoặc đã có thể nói ngay. Không có cuộc trò chuyện thì bỏ qua cả hai câu. Đèn có thể nói khi cuộc trò chuyện đã kết thúc hoặc có việc cần nói ngay. Nếu phải chờ, đèn giữ cả lời lẫn cử chỉ (`quiet: others_are_talking` khi họ còn nói chuyện, `quiet: no_verdict` khi thiếu câu trả lời rõ ràng, kể cả khi không kịp biết đèn đã nhắc chuyện này chưa hoặc có phải lượt của họ không; `model_failed` chỉ còn dành cho mô hình soạn lời). Đèn hỏi riêng về nguy hiểm ngay từ lời nhận xét đầu tiên. Khi câu trả lời là có, lời ấy được nói dù cuộc trò chuyện của họ còn tiếp diễn. Nhưng đèn chỉ nói chen vào lời người khác, như một lời cảnh báo (`warns`), khi cả hai điều cùng đúng: không thể chờ, và có thể có người bị đau hay gặp nguy hiểm. Mỗi điều được hỏi về ý định và, nếu câu trả lời là không, hỏi thêm một lần về lời đã soạn; không có câu trả lời thì coi là cảnh báo. Khi có thể có người bị đau hay gặp nguy hiểm mà lời ấy lại có thể chờ, đèn hỏi thêm về riêng lời đã soạn (`need-danger.md`): một mối nguy mà ai đó trong phòng vừa nói ra vẫn là mối nguy. Mọi lời khác được phép nói thì giọng nói đợi họ ngừng rồi mới nói. Đèn vẫn kiểm tra việc lặp lại nguyên văn và giữ kín chuyện của người cần giúp đỡ. Câu trả lời và lời nhắc theo yêu cầu bỏ qua hai câu hỏi về cuộc trò chuyện. **Một câu của skill mà không ai yêu cầu** cũng qua đúng câu hỏi đó (hợp đồng [0.394](../contract/0.394.md)): `pai-act` hỏi qua `mind/moment` khi đến lượt câu ấy, và lời vẫn là của skill.
=======
**Lời của chính đèn bên cạnh cuộc trò chuyện của người khác** (`guest.rs`). Một câu được nói với ai thì một giây sau mới biết, khi dòng suy nghĩ có thể đã chọn một lời nhận xét. Trong lúc soạn lời, đèn hỏi song song xem cuộc trò chuyện còn tiếp diễn không và điều định nói có cần nói ngay không. Cả hai câu hỏi đều kèm những lời nghe được từ lần cuối có người nói với đèn (`world/state`, `happened`), người nghe và thời gian đã trôi qua kể từ mỗi câu. Câu hỏi điều ấy có chờ được không còn kèm những gì bức ảnh của ý nghĩ đó cho thấy, nếu yêu cầu mang theo (`seeing`): chỉ theo lời, “hỏi xem anh ấy có ổn không” về một người nằm trên sàn bếp bị coi là chờ được. Điều đó không đi vào câu hỏi nào khác, cũng không vào lời nói. Khi trong tầm nhìn có người mà đèn chưa nói gì từ khi họ đến, một câu hỏi thứ ba được gửi cùng lúc với hai câu kia (`guest-hello.md`): lúc này không nói điều đó với họ thì có lạ không? Câu hỏi dựa trên lời đã soạn xong và chỉ hỏi về một người, đúng như tình hình lúc đó: người ở gần trước người ở xa, người im lặng trước người đang nói, rồi đến người mới đến nhất. Nó được cho biết họ đến cách đây bao lâu, ở gần hay phía bên kia phòng, có quay về phía đèn không, lần cuối chính họ nói là khi nào; và với mỗi câu nghe được, đó là lời của họ hay không phải của ai trong tầm nhìn, khi mắt đèn biết. Lời chào có lúc của nó, một phút sau thì đã lạc lõng: lời chào nào cũng "có thể đợi", nên trong văn phòng, nơi luôn có người nói chuyện, mọi lời chào đều bị giữ lại. Câu trả lời "có" cho lời chào đi vào cuộc nói chuyện như một lời nhận xét, không bao giờ như lời cảnh báo; nếu đèn đang đợi người khác trả lời thì câu trả lời ấy vẫn được ưu tiên. Khi soạn xong, đèn kiểm tra lại. Nếu lời nói, thời điểm hoặc người nghe thay đổi, đèn hỏi lại cả hai câu, lần này dùng lời đã soạn. Nếu chưa biết trước ý định, đèn cũng dùng lời đã soạn cho câu hỏi thứ hai. Nếu ý định ban đầu có thể chờ và đèn định im lặng vì người khác còn trò chuyện, đèn kiểm tra lời đã soạn thêm một lần trong thời hạn cũ; nếu không kịp có câu trả lời thì điều đã biết vẫn giữ nguyên, và lời ấy đợi đến khi họ nói xong. Chẳng hạn, ý định “nhắc đến cái chảo” có thể thành “Chảo đang bốc cháy!” Đèn bỏ qua bước này nếu đã loại câu bị lặp hoặc đã có thể nói ngay. Không có cuộc trò chuyện thì bỏ qua cả hai câu. Đèn có thể nói khi cuộc trò chuyện đã kết thúc hoặc có việc cần nói ngay. Nếu phải chờ, đèn giữ cả lời lẫn cử chỉ (`quiet: others_are_talking` khi họ còn nói chuyện, `quiet: no_verdict` khi thiếu câu trả lời rõ ràng, kể cả khi không kịp biết đèn đã nhắc chuyện này chưa hoặc có phải lượt của họ không; `model_failed` chỉ còn dành cho mô hình soạn lời). Đèn hỏi riêng về nguy hiểm ngay từ lời nhận xét đầu tiên. Khi câu trả lời là có, lời ấy được nói dù cuộc trò chuyện của họ còn tiếp diễn. Nhưng đèn chỉ nói chen vào lời người khác, như một lời cảnh báo (`warns`), khi cả hai điều cùng đúng: không thể chờ, và có thể có người bị đau hay gặp nguy hiểm. Mỗi điều được hỏi về ý định và, nếu câu trả lời là không, hỏi thêm một lần về lời đã soạn; không có câu trả lời thì coi là cảnh báo. Khi có thể có người bị đau hay gặp nguy hiểm mà lời ấy lại có thể chờ, đèn hỏi thêm về riêng lời đã soạn (`need-danger.md`): một mối nguy mà ai đó trong phòng vừa nói ra vẫn là mối nguy. Mọi lời khác được phép nói thì giọng nói đợi họ ngừng rồi mới nói. Đèn vẫn kiểm tra việc lặp lại nguyên văn và giữ kín chuyện của người cần giúp đỡ. Câu trả lời và lời nhắc theo yêu cầu bỏ qua hai câu hỏi về cuộc trò chuyện. **Một câu của skill mà không ai yêu cầu** cũng qua đúng câu hỏi đó (hợp đồng [0.394](../contract/0.394.md)): `pai-act` hỏi qua `mind/moment` khi đến lượt câu ấy, và lời vẫn là của skill.
>>>>>>> cb3fa19f8b51ef13b1fe1b2e33811983972b0e99

**Kỹ năng cài thêm cần chủ đèn đồng ý** (`skill_yes.rs`, hợp đồng [0.385](../contract/0.385.md)). Trước khi một kỹ năng ai đó nhờ bắt đầu, bộ óc hỏi `pai-control` xem còn vướng gì (`control/skill_yes`). Nếu cần một lời đồng ý thì chưa có gì bắt đầu, và mô hình nói chuyện được biết kỹ năng ấy sẽ làm gì, bằng lời của `pai-control`. Lời đồng ý của chính chủ đèn, cho tất cả những điều đó, được xét như mọi lời đồng ý khác (`asked_first.rs`), được giữ cho đúng các tệp mà kỹ năng có lúc đó, rồi nó mới bắt đầu. Lời đồng ý của người khác không tính; khi chưa ai biết chủ đèn là ai thì hỏi điều đó trước. Một kỹ năng tự muốn bắt đầu được hỏi một lần, khi chủ đèn có mặt (`control/skills_waiting`, `owed.rs`), và lời đồng ý khi ấy không làm gì bắt đầu cả. Câu hỏi và lời xác nhận đã nghe dùng mã ngắn, ổn định, tạo từ toàn bộ tên kỹ năng và mã băm của các tệp. Tên dài 64 ký tự vẫn dùng được và đèn nhận ra cùng một câu hỏi sau khi khởi động lại. Control vẫn kiểm tra toàn bộ tên và mã băm của các tệp.

**Khi nào việc được đưa ra.** `start_agent_task` chỉ được đưa cho mô hình khi có agent nhận được việc: engine mặc định của
chính đèn đang sẵn sàng (`tasks/engines`), hoặc một máy tính của họ đang trực tuyến và có agent trên đó (`tasks/targets`).
Việc không nêu nơi làm sẽ đến máy mặc định từ xa trước (`goes_to` của `pai-tasks`), nên khi đã đặt máy đó thì engine của
chính đèn không được tính: máy đó nhận việc, hoặc một máy khác đang trực tuyến mà họ có thể nêu tên. `web_search`, `stop_agent_task` và `sign_in_computer` vẫn được đưa ra trong mọi trường hợp (#13122). Vì `start_agent_task` lúc có lúc không,
nó đứng sau các function luôn được đưa ra, nên các function trước nó được gửi giống hệt từng byte, và dịch vụ giữ phần đầu
của yêu cầu đã đọc chỉ phải đọc chúng một lần (#13151).

**Kết quả của một lần dừng** (`tasks::after_stop`). Mã mà `pai-tasks` trả lời đến với cuộc nói chuyện kèm ý nghĩa bằng lời,
trong `next`: việc đã dừng, chưa hề bắt đầu, đã xong từ trước, vẫn chạy ở nơi đèn không dừng được, hoặc chưa ai biết. Mã
chưa có câu riêng được kể là chưa biết đã dừng hay chưa. Việc mà đèn không rõ của ai (`asked_by: somebody`) được nói là
của ai đó, không bao giờ nói là của họ.

**Câu hỏi về khuôn mặt từ một tấm ảnh** (hợp đồng 0.300, `src/photo.rs`). Khi `world/state` nói bên cạnh một người đang ở trước đèn rằng khuôn mặt họ đến từ một tấm ảnh và họ chưa được hỏi (`people[].photo`: `to_ask`), câu hỏi đến lượt phải hỏi, như một lời nhắc đến giờ (`src/owed.rs`). Bộ óc hỏi mắt cái tên lúc thêm (`eyes/who`, `photo_here`), rồi nhờ mô hình nói chỉ riêng việc này: kể về tấm ảnh và cái tên, và hỏi. Nó chờ một câu đang nói, một cuộc gọi, hay một câu hỏi khác đang đợi trả lời. Khi họ đã **nghe** xong, mắt được báo (`photo_asked`); bị cắt hoặc họ đi trước đó thì câu hỏi vẫn còn phải hỏi. **Câu trả lời** được xét như mọi việc cần lời đồng ý (`src/asked_first.rs`, hợp đồng 0.320), và chỉ xét lời của đúng người có khuôn mặt đó. Nếu họ đồng ý, bộ óc cho giữ khuôn mặt (`keep_photo_face`); nếu không, nó cho bỏ đi: mô hình nói chuyện không phải gọi gì. Khi mô hình tự gọi hàm đó, nó được bảo phải hỏi trước.

**Không nhắc lại lần hai** (`asked_before.rs`, hợp đồng [0.380](../contract/0.380.md)). Dòng suy nghĩ cứ vài giây lại muốn nói lại cùng một điều và không được kể về lời của chính nó, nên nó đã hỏi tên một người lạ tám lần trong sáu phút và nói về một chiếc túi 35 lần. Trong khi soạn lời, đèn hỏi xem điều định nói liên quan đến câu nào trước đây và có ai gặp nguy hiểm không. Khi biết câu trước, đèn kiểm tra xem có đúng là cùng chuyện đó và đã có ai đáp lại chưa. Ngay khi có cả lời mới và câu trước, đèn cũng có thể so sánh để biết có gì thay đổi hay đã chuyển chủ đề. Đèn chỉ dùng kết quả so sánh nếu chuyện cũ vẫn còn để ngỏ. Còn để ngỏ và không ai bị gì thì để im, cả cử chỉ đi kèm (trả lời là đã nhận, `quiet: asked_before`), và dòng suy nghĩ được biết rằng nó đã nhắc điều này rồi và họ để ngỏ. Khi có người vừa đến, đèn vẫn hỏi xem có ai gặp nguy hiểm không. Trong vài giây `pai-world` có thể tưởng họ là người vừa rời đi trước đó, chỉ dựa vào thời gian (`people[].track`); khi không còn tưởng vậy nữa, những gì họ đã nghe được tính từ lúc chính họ đến. Không có câu trả lời kịp giờ không có nghĩa là được nói lại: câu ấy chờ. Điều ai đó nhờ nhắc một lần (`asked`, hợp đồng 0.433) thì không bị hỏi những câu này: đó là điều của họ, và câu "tôi sẽ nhắc bạn" của đèn không phải là chuyện bị để ngỏ. Đèn đã tự nhắc họ rồi hay chưa, chẳng hạn trong câu trả lời vừa xong, là một câu hỏi riêng (`reminded.md`): lời hứa sẽ nhắc chưa phải là lời nhắc. Nếu có thì bỏ khỏi danh sách mà không nói nữa; không có câu trả lời thì vẫn nói. Khi có người có thể đang gặp nguy hiểm thì vẫn nói, nếu đó đúng là một mối nguy: không thể chờ (`guest-wait.md`), hoặc tự lời ấy đã nói về một mối nguy (`need-danger.md`); không có câu trả lời thì coi là có. Một lo lắng nhỏ, chẳng hạn về không khí ngột ngạt, chỉ hỏi một lần. Là lo lắng nhỏ thì chỉ giữ lại đúng lần nhắc lại ấy: nói lần đầu, hoặc lời nói về điều mới, thì vẫn như trước, và một mối nguy chỉ có trong lời đã viết xong vẫn là một lời cảnh báo. Đèn cũng nói khi không ai biết được có người gặp nguy hiểm hay không, trừ khi đã biết chắc là câu ấy đã nói rồi và họ để ngỏ. **Đúng những lời đó thì là cùng một điều,** bất kể các câu hỏi trên trả lời ra sao: so với mọi câu trong lần gặp này, không kể cách viết, kể cả câu bị ai đó nói chen vào. Khi đó chỉ một câu hỏi quyết định (`same_words.md`), kèm những gì đã được nói và xảy ra từ đó: có lý do gì để nói lại không? Có người vừa đến để chào, chuyện đó lại xảy ra, hoặc có người có thể bị thương nếu nó im lặng. Câu trả lời "có" cho "có ai có thể bị thương không?" không bỏ qua câu hỏi này. Không có câu trả lời thì lời nhận xét chờ, còn lời cảnh báo vẫn được nói; ngay sau câu của chính nó mà chưa có gì xảy ra thì nó không nói lại và không cần hỏi.

**Dù nói ra hay không, quyết định đều cho biết cả hai** ([0.456](../contract/0.456.md)): `about` là câu trước đó, và `taken_up` là đã có ai đáp lại câu ấy hay chưa.

**Việc mà dòng suy nghĩ đề nghị** (hợp đồng 0.109). Một `talk` có `task` là lời đề nghị một việc cho agent của đèn. Bộ óc nhờ `pai-tasks` chuẩn bị việc đó trong lúc đọc thế giới và bộ nhớ, nên câu trả lời nhanh thì không phải chờ thêm, và mô hình được bảo nói đó là việc gì rồi hỏi. Khi giọng nói đã nhận trọn câu hỏi, lời đề nghị chờ câu đồng ý như mọi việc khác bộ óc đã hỏi: chỉ một câu nói sau đó của một người mới khởi động nó, một câu từ chối rõ ràng bỏ nó đi, và nó hết hạn sau hai phút. Câu hỏi bị cắt ngang không để lại lời đề nghị nào. Khi đang có việc khác chờ đồng ý, khi `pai-tasks` từ chối, hoặc khi nó chưa trả lời lúc còn 2 giây trước hạn của `talk`, thì không có lời đề nghị nào, nên ý của chính đèn không bao giờ thay chỗ việc một người đã nhờ. `talk` vẫn được nói, và mô hình được cho biết agent chưa nhận được việc lúc này. Chỉ một `talk` không có gì ngoài lời đề nghị (`MindTalk::OFFER_TASK`) và không trả lời ai mới không được nói (`quiet: not_offered`).

**Lời nhắc hay hẹn giờ đã đến hạn** (`owed.rs`; hợp đồng 0.177, 0.209) là một `talk` do chính bộ óc
nhờ `pai-act`, ở mức ưu tiên của một người. Lời của nó đến giọng nói dưới dạng `talk`, với số mảnh như một câu trả lời dài bằng thế, nên khi
kết thúc biết được người ta đã nghe bao nhiêu (`heard`). Một câu mới hơn không bỏ nó đi. **Nó chờ người
đang nói và chờ hết câu đang phát, nhưng không chờ câu trả lời nào chưa bắt đầu,** kể cả câu trả lời đã biết việc ấy đến hạn: "trà của tôi
xong chưa?" hỏi đúng lúc ấy thì "Trà xong rồi." được nói trước, câu trả lời theo sau. Câu trả lời đã biết việc ấy mà đang được nói thì được nói hết, vì có thể đã báo rồi. Kết quả của việc đã làm thì vẫn chờ câu trả lời biết về nó. Nhật ký ghi kết quả ấy bị giữ lại ở đâu và sau câu nào (`HeldBack`): `what is due isn't offered yet`, hoặc `gives its turn back`, trước khi có lời hay khi lời đã viết xong, vì `the answer to LINE, which was told of it, goes first` hoặc `the voice has an answer to say first`; quyết định của cả hai vẫn là `superseded`. Trong căn phòng không bao giờ yên, nó chờ nhiều nhất 15 giây, rồi giọng nói nói nó ở quãng ngừng đầu tiên. Bị cắt ngang thì nó được nhờ lại, và trước hết mô hình được
hỏi, theo những từ đã nghe được, liệu người ta đã nhận được tin chưa: "có" thì thôi, còn lại thì vẫn nói. Cũng hỏi như vậy sau một câu trả lời đã biết việc ấy đến hạn ("Xong rồi!"), khi câu ấy đã nói xong. Lời chưa ai nghe từ nào thì lần nhờ sau được nói đúng như đã viết,
dù phải nhờ bao nhiêu lần, trừ khi sau đó có lần quên hoặc đèn bị tắt tiếng. Chỉ viết lại khi điều cần nói đã khác: thêm hoặc bớt một việc,
lời hay người có mặt đã đổi, đã nghe được một phần, hoặc lời chào trong đó đã được nói rồi. Lời đến sau khi hết lượt được giữ cho lượt sau,
lượt ấy chờ nó; hẹn giờ và lời nhắc thì không chờ, được nói bằng câu đơn giản.
Khi dịch vụ giọng nói không liên lạc được (`voice/link`), câu nói đơn giản đã dựng sẵn được nói thay. Khi lời của mô hình không có âm thanh nào ("…") cũng vậy: chưa ai nghe được gì, nên việc ấy vẫn còn phải nói.
Cho đến khi được nghe trọn, lần gọi trả lời một câu của người được cho biết nó đã đến hạn, nên "trà của
tôi xong chưa?" có câu trả lời.

**Điều đang chờ họ trả lời** (`asked_first.rs`, hợp đồng [0.320](../contract/0.320.md)) là một danh sách duy nhất: điều agent hỏi, và điều đèn hỏi trước khi làm.
Mỗi câu của họ được mô hình xét riêng (`they_said.md`): đồng ý, từ chối, muốn khác đi, trả lời, hay chuyện khác. Với việc không thể hoàn lại và với câu hỏi của
agent, sau lời đồng ý còn một câu hỏi riêng nữa (`heard_all.md`): trong việc sắp làm (`Asked::will`) có điều gì họ chưa được cho biết kể từ lần hỏi đầu tiên
không? Nếu có thì không làm gì, và họ được hỏi lại kèm phần còn thiếu.

**Một hàm nói những gì.** Phần mô tả của mọi hàm đứng trước mỗi câu người ta nói, và mô hình cân nhắc tất cả. Vì vậy mỗi
hàm chỉ nói nó để làm gì và giới hạn của các tham số, một lần. Ý nghĩa của câu trả lời được cho biết cùng câu trả lời đó: mã
của một lần dừng đi kèm câu giải thích của nó (`tasks::after_stop`), nên việc vẫn đang chạy không bị kể là đã dừng.
Điều hai hàm cùng có được nói đầy đủ ở hàm đầu, danh sách đã có trong cuộc nói chuyện (các động tác) không nói lại, và danh
sách dài (các giọng) được đọc bằng `status` khi có người hỏi.

**Việc chính đèn làm vào một giờ hẹn** (`yours.rs`; hợp đồng [0.382](../contract/0.382.md)): "bảy giờ thì tra xem tám giờ có gì".
Các hàm đặt hẹn giờ hay lời nhắc có `yours`, dùng khi chính đèn là người làm việc đó. Lời gọi ấy do chính bộ óc gửi tới
`schedule/call` (`set_yours`). Đến giờ (`yours` trên `schedule/due`), lời ấy được trả lời như chính câu nói của họ, với mọi
hàm mà một câu nói có. Nó chỉ bắt đầu khi không ai đang nói và đèn không đang nói gì, nhường cho câu mới hơn, và kết quả
được kể như mọi câu trả lời. Câu ấy có lúc họ nhờ, giờ đã hẹn, giờ hiện tại, và người nhờ có ở đó không. Nếu lúc ấy đèn đang đóng
hay tắt, nó không làm việc đó nữa, mà khi người nhờ có mặt thì nói là đã lỡ, rồi hỏi: đèn mờ lúc mười giờ đêm không phải là điều mong muốn cho sáng hôm sau. `pai-schedule` chỉ được báo khi câu trả lời đã xong và điều tra được đã kể, nên nếu khởi động
lại giữa chừng thì không mất gì: nó được kể là đã lỡ. Nếu mô hình lỗi, nó được nói như một lời nhắc.

## Luật của nó

Kiểm tra trong mã, trước mọi yêu cầu, không bao giờ để cho prompt
([mười hai luật](../brain-v3-rules-in-code.md)):

- **Dừng là dừng cả hành động.** Khi câu trả lời bị cắt (giọng nói gác máy: người nói chen, bảo
  dừng, chạm vào đèn), không hành động nào được nhờ nữa. Khi có câu mới hơn cũng vậy, trừ khi lời
  của câu trả lời đã được nghe trước đó và câu mới hơn không rút lại nó: khi đó
  các hành động mà lời ấy đã hứa vẫn được nhờ (bước 1).
- **Một câu mới hơn đang nói thì giữ các hành động lại**, để người nói "đặt hẹn giờ" hai lần không
  có hai hẹn giờ. Chúng được nhờ ngay khi `call/verdict` đã chốt câu đó không phải nói với đèn
  (theo id của câu), hoặc câu đó kết thúc mà không có lời nào (tiếng ồn trong phòng; `words` của
  `hearing/turn`, hợp đồng 0.78). Chưa có phán quyết thì chúng chờ khi câu còn mở và thêm 4 s sau khi
  nó kết thúc; quá 15 s
  thì vẫn được nhờ. **Một lượt chỉ có động tác, độ cao và lệnh dừng (`move`, `set_pose`, `stop`) không bao giờ chờ**:
  nhờ hai lần thì thân máy chỉ diễn lại, không có gì bị đặt hai lần. **Một lượt tra web (`web_search`) cũng không chờ**:
  câu trả lời nói rằng đèn đang tra, cùng một câu hỏi được hỏi lại bằng đúng những lời đó là chính lượt tra ấy
  (`Mind::looks_already`), và một câu mới hơn đã đang nói khi lượt tra bắt đầu mà có lời, dù là lời rút lại
  hay là phần họ nói tiếp ("ý mình là Hà Nội"), thì bỏ lượt tra trước khi kể điều tìm được, như với các hành động của một câu trả lời:
  câu ấy có lượt tra của riêng nó. Câu bắt đầu sau lượt tra không bỏ gì của nó. Ngày 29/12,
  ba trong bốn lượt tra trên đèn thử đã chờ 1,7 đến 2,8 s sau một câu mới hơn không có lời nào rồi mới hỏi `pai-search`.
- **Bên cạnh một người đang gặp nguy** (hợp đồng 0.339) lời tự nghĩ ra của đèn được viết trọn trước, rồi mô hình được hỏi hai câu cùng lúc: đó có phải là mối nguy trong phòng lúc này không, và nó có kể ai đó đang ra sao hay đã nói gì không. Chỉ "có" rồi "không" mới được nói (có `hurts`, hợp đồng 0.578, thì không có câu trả lời cho câu đầu cũng là "có"); còn lại đều giữ lại (`held`).
- **Điều một người nói khi gặp nguy là của riêng họ.** Khi biết có người khác ở đó, đèn chỉ nói "mình vẫn ở đây"; dòng chỉ nơi có thể gọi được giữ lại tới khi họ ở một mình (`place_for`). Không ai biết có ai ở đó thì dòng ấy vẫn được nói.
- **Lệnh giữ của cổng.** Mỗi hành động được hỏi cổng như hành động của một người (`GateHold::holds`
  với `person` và đầu ra của nó), đọc lại trước mỗi hành động. Mọi hành động trả lời một câu đều là
  của người đó, và không phạm vi nào giữ nó (hợp đồng 0.9, 0.10), nên lượt của một người không bao
  giờ bị giữ một phần.
- **Chỉ cài đặt của chính đèn đến được mô hình**: âm lượng (của `pai-voice`), đèn, hẹn giờ và lời nhắc (của `pai-schedule`). Mọi thứ
  khác `pai-actions` có (gửi, tác vụ, quên, đổi tên) không được đưa và không được nhờ.
- **Chỉ giọng nói đưa câu cho nó.** Trên Linux, cửa chat tìm người gọi đúng như kernel gọi tên (socket
  trong `/proc/net/tcp`, tiến trình giữ nó, cgroup của nó). Người gọi trong bất kỳ dịch vụ systemd
  nào khác nhận 403. Người gọi không thuộc dịch vụ nào (một phiên đăng nhập) cũng nhận 403 ở nơi
  systemd chạy máy, như trên đèn. Nó chỉ được nhận ở nơi không có systemd (container của trình mô
  phỏng, máy của lập trình viên) hoặc với `--login-callers`, cờ mà một bài kiểm thử trên máy có
  systemd truyền vào và unit của đèn không bao giờ truyền. `mind/hear` và `mind/moment` nhận unit theo danh sách người ghi của bus.
- **Không lời nào rời nó ngoài câu trả lời.** Quyết định, nhật ký và mọi topic chỉ mang id, mã, số
  đếm và thời gian. Lỗi của mô hình được ghi bằng mã ngắn của client.
- **Mọi id đều mới qua các lần khởi động lại** (hợp đồng 0.2): `<kind>-<start tag>-<n>`, start tag
  là mili giây đồng hồ thực và pid. Máy chủ bus trả lời call id lặp lại bằng điều nó đã giữ.
- **Đối số của kỹ năng chỉ là dữ kiện**: số, có hay không, tên ngắn. Điều được nhớ là lời chứ không
  phải hành động của bên nào, nên không bao giờ xuất hiện trong quyết định.

## Thời gian của nó

| Cái gì | Thời gian |
|---|---|
| Gợi lại của bộ nhớ trên đường trả lời | tối đa 400 ms (lời gọi bus 350 ms), quá thì trả lời không có nó |
| Mảnh đầu tiên của mô hình | tối đa 8 s, kể cả yêu cầu (mức trần: mục tiêu là lời đầu khoảng 2 s, quyết định 7) |
| Mỗi mảnh sau | tối đa 10 s |
| Bên hành động trả lời một yêu cầu | tối đa 1,5 s |
| Kết quả các hành động của một vòng | chờ cùng lúc, tối đa 1,5 s (động tác: 0,3 s khi chưa nói gì), trước lời nói sau các hành động |
| Một claim | giữ 10 s |
| Lời đầu của khoảnh khắc | sẵn trong `deadline_ms` trừ 150 ms và được giọng nói nhận trong `deadline_ms`, cả hai tính từ dấu thời gian của yêu cầu trên bus (bộ chọn gửi 2.000 ms, trừ thời gian yêu cầu đã chờ trong hàng của nó) |
| Lời của khoảnh khắc bắt đầu | trong 3 s (`start_before_us`), tất cả trong một lần gửi khi phần còn lại được viết xong trong 0,5 s sau phần đầu (`WHOLE_WITHIN`); phần còn lại viết chậm hơn là lần gửi thứ hai, trong 8 s vì phần đầu còn đang phát; giọng nói giữ tối đa 10 s |
| Câu trả lời của dòng suy nghĩ cho lời một người bắt đầu | trong 8 s, ở một quãng ngắt khi trong phòng có người nói. Câu mà giọng nói chưa có lúc nào để nói thì được xin lại, đúng nguyên văn, cho đến khi có người nghe: nó thôi khi có lời mới hơn nói với đèn, khi có người bảo dừng, tắt tiếng hoặc bảo quên, khi không còn ai ở đó, hoặc khi có mặt người mà lúc viết câu ấy chưa ở đó (trong phòng riêng thì vẫn giữ). Trong lúc ấy đèn vẫn được xin nói điều khác |
| Kết nối mô hình | một kết nối HTTP/2, dùng chung cho cuộc nói chuyện và các câu hỏi bên cạnh nó (HTTP/1.1 khi dịch vụ không có loại khác); bỏ đi để mở cái mới khi một lần hỏi trên đó thất bại hoặc không có trả lời; khi đang chờ câu trả lời mà 1 s không có gì đến, ping của HTTP/2 hỏi xem nó còn đó không, và nếu 2 s không có đáp lại thì coi như đã mất: lần hỏi chưa được trả lời được gửi lại một lần trên kết nối mới; đọc đến hết sau `[DONE]` (tối đa 2 s) để được giữ lại; mở lại trước một câu khi góc nhìn thế giới cho thấy có người vừa đến, một cuộc nói chuyện đang mở hoặc một câu đang được nói (từ lời đầu tiên, như giọng nói làm), sau 20 s nhàn rỗi |
| Một yêu cầu ở cửa chat | trọn vẹn trong 5 s, phần đầu tối đa 16 KiB, thân tối đa 256 KiB |

Dòng nhật ký của mỗi câu cho biết nó kết thúc thế nào, lời đầu đi lúc nào và kết thúc lúc nào, tính
bằng ms. Nếu câu trả lời không có lời nào, dòng đó cho biết mô hình đã chọn im lặng (`quiet was chosen`)
hay không viết lời nào (`no word came`).

## Mô hình

Mô hình nhanh mà tuyến thứ hai của giọng nói dùng, lấy từ cùng tệp cài đặt (`--second-config`,
`second.json` của giọng nói): DeepSeek qua relay, tắt suy nghĩ, nhiệt độ 0,3, khi cài đặt chỉ đến
relay; nếu không thì là chat `llm_*` đã cấu hình. Một client chat dạng luồng nhỏ của riêng nó
(reqwest, rustls với ring); không phụ thuộc pai-voice. Cài đặt và khóa được đọc như giọng nói đọc
các tệp riêng của nó (không phải liên kết, thuộc user này hoặc root, không mở cho người khác, nhỏ);
tệp không phân tích được thì được gọi tên theo dòng và cột, không bao giờ kèm nội dung. `http` thường
chỉ đến địa chỉ loopback, cho mô hình theo kịch bản.

**Phần không đổi đứng trước.** Dịch vụ của chính đèn nhận thông điệp hệ thống của cuộc trò chuyện thành hai phần: đèn là ai,
rồi ở phần thứ hai là điều đèn nhớ và những gì đang diễn ra (căn phòng, giờ, điều vừa được nói). Lời của một khoảnh khắc cũng
được gửi như vậy, đèn là ai đứng trước. Dịch vụ đặt các hàm ngay sau
phần thứ nhất và phải đọc lại mọi thứ sau chỗ thay đổi đầu tiên: khi chỉ có một thông điệp, mỗi câu nói nó phải đọc lại cả các
hàm, phần lớn nhất. Điều đèn nhớ nằm ở phần thứ hai, vì nó đổi theo người đang nói và khi ghi chú trong ngày dài thêm. Các hàm
lúc có lúc không giữa các câu (hàm riêng của một ứng dụng, `read_work`, `ask_who_set_you_up`) đứng cuối, sau các hàm không
đổi: ngày 29/12, các hàm lớn thêm từ 25362 lên 25695 byte giữa hai câu làm số token đã biết từ trước ít đi 896. Khi có câu của nhiều người cùng chờ, các hàm làm việc cho một người vẫn ghi
tên những câu ấy, nên chúng cũng đổi. Không từ nào của thông điệp hệ thống bị đổi hay
chuyển chỗ, và `known from before` trong nhật ký cho biết tiết kiệm được bao nhiêu. Dịch vụ riêng của người dùng, vốn có thể
từ chối thông điệp thứ hai, nhận nguyên một thông điệp.

Nhật ký cũng cho biết một câu trả lời đã chờ gì trước lần hỏi mô hình đầu tiên (`Waits`): `pai-mind: waits for LINE: the talk begun 0 ms, the same request 0 ms, their answer 0 ms, the rest 3950 ms, not to be heard 1 ms`, mỗi lần chờ câu trả lời của một câu hỏi khác. Với mỗi lần hỏi, nhật ký ghi khi nào câu trả lời bắt đầu và khi nào trọn vẹn (`begun at 1310 ms, whole at 1980 ms; by qwen/qwen4-35b-a3b (llm)`, sau cùng là mô hình đã trả lời và đường đi của nó, không bao giờ là địa chỉ): khoảng giữa là lúc mô hình viết; câu trả lời quá dài, hoặc kết thúc mà không nói vì sao, là `not whole`. Khi kết nối đứt, đứng yên, hoặc không còn ai chờ thì không có dòng này.

**Máy chủ gần hơn của relay** (`relay/near`, hợp đồng [0.309](../contract/0.309.md), `pai_ipc::near`): khi
`pai-cloud` báo relay có một máy chủ gần hơn cho mô hình trò chuyện, mô hình của đèn được hỏi ở đó, trên
một kết nối riêng, cũng được mở sẵn trước câu nói. Khi ở đó không bắt đầu trả lời trong 2 s
(`NEAR_HEAD_WITHIN`: trên Nova, p90 lúc bắt đầu trả lời của mô hình trò chuyện là 1181 ms; với 4 s, một máy chủ chết
đã giữ phần đầu câu trả lời đến 5812 ms, #13112; lần mở sẵn kết nối vẫn có 4 s, vì nó còn phải kết nối), không kết nối
được, hoặc trả về 5xx hay 401, 403, 404, chính lần hỏi ấy được gửi đến địa chỉ của relay. Nếu nó bỏ dở một câu
trả lời đã bắt đầu thì mất câu đó. Khi không kết nối được
hoặc bị từ chối, nó được để yên cho đến khi relay được hỏi lại. Khi nó ngừng giữa một câu trả lời thì nó giữ
chỗ: nó đã bắt đầu, nên nó vẫn ở đó. Khi nó im lặng thì chỉ cho đến khi nó trả lời lại một câu hỏi: có thể chính mô hình đứng sau cả hai địa chỉ đang im lặng. Các câu hỏi tiếp theo đi thẳng đến địa chỉ của relay, và
song song máy chủ gần hơn được hỏi cùng câu ấy, mỗi lần một câu; nếu nó đã trả lời một câu khác kể từ lúc đó thì không câu nào bỏ qua nó. Chỉ địa chỉ của chính relay được thay: không bao giờ là mô hình của người
dùng, hay một địa chỉ khác mà cài đặt đã ghim.

**Mô hình riêng của người dùng trước** (`--own-keys`, unit đưa các credential của nó, chép từ
`/etc/pai/voice/own`; [own-keys.md](../own-keys.md)): khi thư mục đó có khóa mô hình từ ứng dụng, mọi câu trả lời được hỏi
mô hình của người đó, với đúng các trường mà giọng nói đã dùng. Bản sao của unit
được tạo khi nó khởi động, nên trình giữ khóa khởi động lại nó khi khóa mô hình được đưa hay gỡ, vào lúc
yên tĩnh và ngay trước giọng nói. Mô hình
của đèn trả lời khi không có khóa, khi tệp không đọc được, và khi mô hình của người đó không cho từ
đầu tiên nào: bị từ chối, không hoạt động, câu trả lời rỗng, hoặc không bắt đầu trả lời trong 4 s
(`OWN_HEAD_WITHIN`). Câu trả lời đã bắt đầu thì không bao giờ hỏi lại. Tình trạng của nó là phần
`mind-model` trong sức khỏe của đèn, cảnh báo khi nó lỗi. Nhật ký chỉ nêu tên dịch vụ
và lý do, không bao giờ có khóa, địa chỉ hay lời nói. Dòng suy nghĩ (`pai-thought`) vẫn dùng mô hình
của đèn.

## Chạy nó

    pai-mind --bus-root /run/pai-bus [--listen 127.0.0.1:18454] [--second-config FILE [--key-file FILE]] [--own-keys DIR] [--skills-dir DIR]

Unit của nó, `deploy/product/pai-mind.service`, chạy với user `pai`, không phải root.
`second.json` của giọng nói và khóa của nó trong `/etc/pai/voice` (chỉ root đọc được) đến với nó dưới
dạng credential của unit (`LoadCredential=`, bản sao của systemd mà chỉ user của nó đọc được, tạo khi nó
khởi động): `--second-config` chỉ bản sao của tệp cài đặt và `--key-file` bản sao của khóa, thay cho tệp
mà cài đặt ghi. Khóa mô hình riêng của người dùng cũng đến như vậy, mỗi tệp một credential, để trống khi
người đó chưa đặt. Mọi chương trình kiểm tra nó là ai đều ghi `pai-mind.service` với user `pai`.
Trên đèn mà bộ óc đã chạy với root từ lần khởi động gần nhất, unit trao trước các thư mục của `mind/hear`
và `mind/moment` cho `pai`, vì chỉ chủ của chúng mới được nghe ở đó. Chiều ngược lại không có
bước này: đèn quay về bản dựng có bộ óc chạy với root sẽ không trả lời câu nào cho đến khi khởi động lại,
hoặc, theo cùng quy tắc (chưa thử trên đèn), cho đến khi các thư mục lại thuộc về root: với quyền root và bộ óc
đã dừng, chạy `chown -h root:root` trên `request` và `request/subs` của cả ba, rồi khởi động bộ óc.
Không bản phát hành nào có bộ óc chạy với root; chỉ đèn thử của nhóm mới có thể gặp.
`pai-sim run DIR --brain` khởi động nó
trên đèn ảo ([brain-v3-try.md](../brain-v3-try.md)).

## Câu này có nói với mình không?

Một câu có nói với đèn hay không là một câu hỏi ngắn riêng cho mô hình của dòng suy nghĩ
(`mind/src/for_me.rs`, lời hỏi ở `for_me.md`), ở nhiệt độ 0. `pai-mind` hỏi nó về mỗi câu có lời mà không có tên đèn và không có
bàn tay nào gọi, ngay khi câu nói xong ([call.md](../call.md)). Trong lúc người ta còn đang nói, mô hình của phần trò chuyện
được hỏi đúng câu ấy về những lời đã nghe được, chỉ để đèn sáng lên ([hợp đồng 0.399](../contract/0.399.md)). Nó được cho biết ai đang trong tầm nhìn, người nói quay về đèn
thế nào, những gì đã nói trước đó, cả lời của chính đèn, và câu vừa nói cùng với lời chính đèn đang nói lúc nghe câu ấy
(`voice/saying`, [hợp đồng 0.356](../contract/0.356.md)). Khi đèn đang chờ trả lời (lời cuối của đèn là một câu hỏi
đã nói trọn và từ đó chưa ai nói gì), mô hình của dòng suy nghĩ được hỏi cùng lúc: câu này có trả lời điều đó không (`answers.md`), kèm câu đèn đã hỏi và hỏi cách đây bao lâu. Khi đèn vừa đáp lời ai đó và cuộc trò chuyện vẫn còn mở (`conversation_open` của `world/state`), kể cả sau điều đèn tự nói thêm vào lời đáp ấy, nó được hỏi thay vào đó: câu này có nối tiếp cuộc trò chuyện ấy không (`talks_on.md`), kèm điều người ta đã nói với đèn, lời đáp của đèn và đã cách đây bao lâu: một người bạn thường kể chuyện bằng hơn một câu, và câu thứ hai không có tên đèn. "My cat died this morning." "Oh no. I'm so sorry." "She was sixteen." đã không đến với ai, dù không có ai khác trong tầm nhìn (29/12). Khi cuộc trò chuyện đã khép, những gì theo sau trong ngày phần lớn là tiếng ậm ừ từ một cuộc họp: 24 trên 24 vào ngày 28/12. Lời đèn tự nói ra mà không hỏi gì thì không chờ ai cả. Người nói tiếp theo hoặc đã trả lời, hoặc đã chuyển sang chuyện khác. Nếu
"yes" thì câu ấy là nói với đèn, dù câu hỏi đầu cho là nói với ai khác; câu đã được cho là nói với đèn thì không phải chờ. Khi phải chọn một trong
sáu, mô hình của phần trò chuyện đã cho 16 trên 40 câu trả lời như vậy là nói với người khác (28/12). Giọng nói được gọi là
"voice A" và "voice B", không bao giờ bằng mã hay tên.
Khi trong tiếng của câu có âm giống "stop" hoặc "wait" (`stop/heard`) mà lời không nói rõ, nó được trả lời thêm `stop` hoặc `wait`,
và được cho biết hai từ ấy nghĩa là gì: người ta chỉ muốn đèn dừng, hoặc chỉ muốn đèn chờ. Câu nào muốn nhiều hơn
("Wait, what did she say?") là `lamp`. Nếu lúc ấy đèn đang nói, nó còn được trả lời `own`: đó là giọng của chính đèn vọng lại qua micro.
Với mọi câu khác nghe được lúc đèn đang nói, điều đó được hỏi riêng, cùng lúc với câu hỏi đầu (`own_words.md`): đèn đang nói gì,
lời ấy có phải một câu hỏi không, kể cả khi chưa nói hết, micro nghe được gì. Chỉ câu được cho là
nói với đèn mới chờ câu trả lời này, và nếu là "yes" thì câu ấy thành `own`.
Âm giống "stop" chồng lên giọng của chính đèn mà không nằm trong câu nào thì được hỏi hai câu riêng, cùng lúc. Họ muốn gì ở đèn (`stop_word.md`)?
Câu này chỉ thấy những lời không phải của đèn, tách ra bằng cách so hai văn bản, và có thể trả lời `scrap`: một lời chào hay một mẩu câu không đòi hỏi gì, vì giọng của chính đèn thường bị chép lại thành như vậy. Và đó có phải giọng của chính đèn không (`own_word.md`)? Câu này được
biết chỗ nào khác với lời đèn, và tai có nhận ra ai đang nói lúc ấy không. Cánh tay đứng yên cho đến khi biết kết quả, nên khi câu đầu trả lời rằng không ai muốn gì thì thế là đủ. Mọi trường hợp khác cần cả hai. "Câu ấy nói với đèn" đúng với "Lamp, stop." nhưng không làm đèn dừng.
Khi tai nhận thấy âm thanh có khả năng là tiếng động hơn là tiếng người nói
(`person_sure`, [hợp đồng 0.306](../contract/0.306.md)), mô hình được biết khả năng đó và có thể trả lời `nobody`.
Chẳng hạn, đèn từng nghe tiếng động cơ của mình thành lời. Khi tai nghiêng về tiếng người, hai khả năng ngang nhau
hoặc chưa có kết quả, câu hỏi thông thường vẫn giữ nguyên. Kết quả đến muộn chỉ làm thay đổi câu hỏi nếu nó
bổ sung, loại bỏ hoặc thay đổi mức độ tin rằng âm thanh là tiếng động.

Khi trả lời một câu được coi là nói với đèn mà trong lời không có tên đèn, đèn cũng được cho biết điều đó (`name_note`): nếu
cả câu chỉ là một cái tên hoặc một từ ngắn thì rất có thể người ta đã nói "Lamp" và bị ghi sai; họ không hề nói từ đã ghi. Câu nào nói nhiều hơn thì
hiểu đúng như lời của nó. Ghi chú này chỉ đi cùng câu đang được trả lời, không đi cùng những câu đã nói trước đó. Riêng "Hey Lamp" đã bị ghi thành từ khác 35
trong 37 lần, và khi không được cho biết, đèn cãi lại ("Helen again? That's not me").

`Heard::of` điền nó từ câu nói và `world/state`: mọi lời mà `happened` còn giữ từ trước câu đó. Câu
nói về việc tự làm hại mình (`care`) và lời đáp lại nó cũng được kể, như dòng suy nghĩ vẫn được nghe: thiếu
chúng, câu tiếp theo của cuộc nói chuyện ấy hầu như bị coi là nói với người khác (#12831). Câu `care` do giọng nói
tự nói không có lời ở đó, nên chỉ được kể là đèn đã nói một câu. Một gương mặt bị mất dấu rồi tìm lại vẫn là cùng một giọng. Người nói quay về đèn
thế nào chỉ được kể khi biết gương mặt nào đã nói; không biết thì câu đó là của "somebody".

Mô hình trả lời bằng một từ: `lamp`, `person`, `phone`, `self`, `pet` hoặc `radio`. Từ trọn vẹn đầu tiên
được tính, và chỉ `lamp` là có. Từ khác, lỗi hay câu trả lời bị cắt là không có câu trả lời, khác với
trả lời "không". Nhật ký ghi câu trả lời bằng một mã, kèm mã của câu và thời gian hỏi, không bao giờ ghi lời đã nói:

    pai-call: line h-1.2-3 was said to: Person (asked, 310 ms)

Khi song song có hỏi thêm câu ấy có phải là câu trả lời cho điều đèn đã hỏi không, chính dòng nhật ký đó ghi kết quả: "the judge said
Person, but it answers what the lamp asked", hoặc "it doesn't answer what the lamp asked".

Địa chỉ và mô hình là dòng của chính dòng suy nghĩ trong cửa của robot (`--models`, `/etc/pai/models`), còn khóa là của
bộ óc (`--key-file`). `pai-mind` chạy bằng người dùng `pai`, nên tệp `/etc/pai/models` của chủ đèn phải cho người dùng đó đọc (mode 0644): nếu chỉ root đọc được
thì không có ai để hỏi, và `pai-mind` ghi điều đó vào nhật ký lúc khởi động. Trong khi hỏi, câu trả lời đã được bắt đầu
song song (`mind/src/begun.rs`): chưa nói, chưa làm, chưa giữ gì cho đến khi có câu trả lời là có; nếu không thì bỏ đi. Chỉ bắt đầu trước khi rất có thể người ta đang nói với đèn (`Call::may_be_meant`): đang có cuộc trò chuyện với đèn, nghe thấy (hoặc gần như nghe thấy) tên đèn trong câu, hoặc đã biết câu đó dành cho đèn. Câu khác được hỏi trước là nói với ai, rồi mới bắt đầu trả lời: giữa đám đông, chín phần mười câu trả lời bắt đầu trước là cho người khác và bị bỏ đi (#13122, 29/12). Nhật ký ghi lý do mỗi lần bỏ: `not_called`, `ended`, `answered`, `no_words`, `said_on` (bắt đầu ở một chỗ ngừng, rồi người ấy nói tiếp: một câu trả lời mới được bắt đầu với đủ lời), `asked_again` (lúc ngừng không ai nói được câu ấy có dành cho đèn không, nên hỏi lại với đúng các lời ấy), `a_forget`, `who_said_it`, `something_said`, `the_care_line`, điều về căn phòng đã kể cho mô hình mà nay không còn đúng (`the_light` và `how_it_stands` khi từ lúc đó có người nhờ đổi khác đi, `a_timer`, `the_work`, `a_sign_in`, `a_setting`, `what_was_asked_of_it` (điệu múa có người nhờ đã xong), `a_hand`, `its_privacy`: so theo cách thế giới giữ nó, nên riêng thời gian trôi, những gì đèn tự làm hay ai đang trong tầm nhìn không làm nó đổi: được gọi thì đèn nhổm dậy và sáng lên, và chỉ vì thế mà 6 trên 50 câu trả lời trong một buổi sáng giữa mọi người phải hỏi lại, mỗi câu chừng 0,8 giây (29 tháng 12)), hoặc điều của chính câu ấy mà mô hình sẽ được kể khác đi: `other_words`, `called_otherwise` (lời bây giờ có tên đèn, còn lời lúc bắt đầu thì không; nếu mô hình được kể y như cũ thì câu trả lời đã bắt đầu vẫn dùng. Chiều ngược lại thì giữ: bắt đầu cho "Hey Lamp" thì nó không nói với ai khác, và lần nghe kỹ hơn có thể viết sai chính tên đèn. Từ đứng ở đó có thể là một cái tên hoặc là điều người ta muốn ("Hey, louder!"), nên câu hỏi `SAME_ASK` quyết định, như với mọi lời khác. Đêm 29 tháng 12, mười trên mười lần gọi đánh thức đèn, câu trả lời đã bắt đầu bị bỏ đi, sáu lần vì lý do này, và tiếng đầu tiên đến muộn 1,9 giây), `an_older_line`, `the_last_answer`, `said_over`, `a_face`, `words_as_first_heard`, `care`, `another_line`. Khi chỉ riêng lời khác đi (lần nghe kỹ hơn viết khác, và không phải `called_otherwise`), câu ấy được hỏi lại ngay, và song song mô hình được hỏi một câu nhỏ: hai lời có cùng một yêu cầu không (`SAME_ASK`). Một tiếng có rõ ràng thì câu trả lời đã bắt đầu được dùng (còn câu hỏi họ có muốn nghe phần còn lại không thì được hỏi lại cho lời mới, song song với câu hỏi này chứ không đợi sau nó); mọi trường hợp khác, kể cả tiếng có đến sau những lời đầu của câu trả lời mới, thì câu trả lời mới được nói. Thiếu một trong hai thì câu hỏi không có câu trả lời, và chỉ tên đèn hoặc một cái chạm mới gọi được đèn.
Câu nói về tự làm hại mình cũng được hỏi như mọi câu khác: dòng suy nghĩ đã nghe nó từ cùng mô hình đó rồi, và không gì của nó được giữ lại.

**Lời phán xét thuộc về đúng những lời của nó.** Một câu có hai bản đọc, bản tốt hơn đến sau bản đầu (`again` trên `hearing/line`):

- **Khi lời đọc tốt hơn còn đang đến, câu trả lời của mô hình chưa chốt câu nói.** Mô hình được hỏi ngay về bản đầu. Nếu lời giống nhau thì
  điều nó nói vẫn đứng; nếu khác thì nó được hỏi về lời mới, và câu trả lời trước không tính. Bộ phán xét chờ một tin, không chờ một khoảng thời gian.
- **Nếu lời tốt hơn đã có ở chỗ ngừng cuối,** không ai được hỏi về bản đầu nữa.
- **Tên của đèn trong bản nào cũng là gọi đèn.** Không bản đọc nào về sau lấy lại cái tên, dù là bản tốt hơn hay lời cuối của chính bộ đọc ấy, cũng không lấy lại điều mà một cái chạm hay tiếng dừng đã chốt.
  "Hey, Lamp. I didn't get the job." từng kết thúc thành "Hey, ma'am. …" và không được trả lời. Trong 34 câu chỉ có tên khi còn đang nói, câu nào cũng dành cho đèn,
  mà chín câu bị bỏ qua. Vì thế chữ "Lamp" mà bộ đọc đầu đã viết thì vẫn đứng; "Hey Lam", có thể là tên một người, thì không. Trong 31 lời chào người khác được phát thử, và chừng 20 lời trong một ngày giữa mọi người, không lời nào ban đầu được đọc thành tên đèn rồi cuối cùng lại không có (29 tháng 12). Nếu người khác nói trước cái tên, hoặc lời cuối cũng có tên, thì chính lời cuối cho biết đó là gì.
- **Câu chỉ do mô hình coi là gọi đèn được đọc lại chính vì thế,** nên lời tốt hơn đến sau lời phán xét. Nếu lời khác đi, mô hình được hỏi về
  chúng, song song với câu trả lời được bắt đầu lại, và chưa nói gì trước đó. Nếu là nói với người khác, câu ấy được bỏ như một câu không có lời; lời của người đang cần giúp thì vẫn được trả lời, dù nói với ai.
  Phán quyết nói rằng lần đọc thứ hai đã có (`again: had`) cũng nói luôn điều đó: `called.open` là false và có `said_to`; `quiet` của quyết định là `to_others`.

## Chưa có

- `memory/ahead` trong lời gọi (chờ bộ nhớ xác nhận người của câu lúc trao) và `world/doing` (chờ #11858; chỉ trên đèn).
- `mind/thread` (phía bộ nhớ của cuộc trò chuyện), và các quyết định `repair`: một quyết định của
  chính bộ óc khi một lần chen ngang không để lại lời nào trong căn phòng yên tĩnh (bài kiểm tra 120).
  Lời bị cắt ở đâu thì chưa được báo: giọng nói không nói điều đó trên `act/progress`.
- Người của câu trong nhật ký và trong phần gợi lại: cả hai thuộc về căn phòng cho đến khi bộ óc nêu ai đã nói.

## Tra cứu nhanh trên web

Để lấy thông tin mới, chỉ `pai-mind.service` (pai), `pai-voice.service` (root), `pai-thought.service` (root, cho chính phần suy nghĩ) và `pai-control.service` (pai, cho agent đang làm việc) được phép hỏi `pai-search.service` (pai) qua
dịch vụ riêng tư `search/ask`. Dịch vụ dùng thông tin xác thực chỉ dành cho tìm kiếm từ
`pai-cloud`, gửi đến `127.0.0.1:7741/v1/search/search` qua tiêu đề Bearer. Proxy giữ khóa
relay, gọi DeepSeek, giới hạn tần suất và xử lý phương án dự phòng. Dịch vụ không ghi
câu hỏi hay kết quả vào nhật ký.

**Cuộc trò chuyện nói rằng nó đang tra, và kể điều tìm được khi đã có** (0.240, `looked.rs`). Lời gọi chỉ
bắt đầu việc tra, và mang theo câu người đó nghe trong lúc chờ (`say`): chỉ hỏi mô hình một lần, và không có
"để mình xem" nào mà không tra. Mô tả của hàm từng có một ngày cho mô hình biết câu ấy được nói thay cho nó,
nhưng mô hình của đèn vẫn tự viết lời của mình bên cạnh 28 trong 46 lời gọi (29/12). Câu ấy không được nói khi mô hình đã tự viết lời bên cạnh lời gọi. Khi tra xong,
`pai-mind` xin `pai-act` một lượt nói, như với lời nhắc đến giờ (`asked_by`, id `found-…`). Không tìm thấy gì cũng được nói ra, và cả lý do khi
không có gì về: tra quá lâu, đang có quá nhiều lượt tra, hoặc việc tra bị lỗi.

- **Ngay sau "để mình xem":** khi câu ấy của lời gọi là tất cả những gì câu trả lời nói, điều tìm được không chờ câu ấy
  nói xong. Lượt nói được xin ngay khi lời đã viết xong, `pai-act` cho nó chỗ ngắt kế tiếp, và giọng nói tạo âm thanh cho
  nó trong lúc câu kia còn đang vang. Câu trả lời có lời riêng của mô hình thì được nghe hết trước, vì đó có thể là câu
  trả lời. Trước đây giữa hai câu có một giây im lặng (đèn thật, 27/12, 11 trên 11). Khi điều tìm được đã bắt đầu
  được nghe thấy, kể cả của lần tra thứ hai, bộ óc rút lại phần còn lại của câu ấy (`is_crossed`), vì không còn gì để chờ nữa: "One second." từng được
  nói 22 giây sau, sau cả câu trả lời (29/12).
- **Được hỏi lại trong lúc đang tra**, bởi cùng một người và với cùng truy vấn, thì vẫn là một lần tra: không tìm lần
  thứ hai, và điều tìm được chỉ kể một lần, như câu trả lời cho câu mới hơn của họ. Câu hỏi của người khác, truy vấn
  khác, câu hỏi sau khi bảo dừng, và câu hỏi trong lúc hoặc sau khi nghe câu trả lời đều là một lần tra riêng.
- **Tra lại** (0.250): lượt kể kết quả cũng có `web_search`, và không có hàm nào khác. Khi các trang không có
  câu trả lời, mô hình có thể tra bằng từ khác, và lượt sau được cho biết mọi lần tra trước cùng kết quả của
  chúng. Mỗi trang đi kèm ngày của nó, nếu có. Lượt nói biết câu hỏi đã được hỏi bao lâu trước. Sau một lần
  tra không tới được web thì không tra lại: từ khác cũng không giúp gì. Mô hình được cho biết rằng người đó
  vẫn đang chờ khi các trang quá cũ so với hiện tại hoặc mâu thuẫn nhau, và không cần hỏi họ trước khi tra
  lại: trong một trăm câu hỏi đầu tiên (26 tháng 12) 11 câu trả lời
  xin phép trong khi vẫn thiếu câu trả lời, và 2 lần nó tự tra lại. Nó được cho biết đã nói gì với họ sau mỗi lần
  tra trước: khi không biết điều đó, nó kể nửa câu trả lời chín lần liền cho một câu hỏi.
- **Nói tra nữa thì phải tra** (`keeps_its_word`): "Để mình thử lại." mà không gọi hàm nào là câu cuối cùng họ nghe được, 4
  trên 6 lần (đèn thật, 29/12). Vì vậy, khi một câu trả lời như thế đã nói ra mà không gọi gì, mô hình suy nghĩ trước được hỏi
  liệu lời ấy có kết thúc bằng việc đèn nói sẽ tra thêm một lần không (`says_it_looks.md`). Nếu có, mô hình trò chuyện được xem lời của
  chính nó cùng việc chưa có lần tra nào khác bắt đầu, và có thể tra. Nó giữ 48 trên 48 lời hứa như vậy, và để yên 165 trên 165 câu
  trả lời không hứa gì, 42 câu trong đó được viết ra để làm khó. Không ai phải chờ: mỗi bước có 3 giây (`PROMISED_WITHIN`). Lời
  đã nói vẫn được nghe hết và vào trí nhớ như trước, một lần. Kể lại vì chưa ai nghe thì một lời hứa vẫn là một lần tra (`kept_word`). Nếu nó
  hứa cả ở kết quả tiếp theo, nó được cho biết đã tra bao nhiêu lần, và phần lớn dừng ở đó (nó tra 8 trên 48 lần), như ghi chú của lượt ấy bảo. Không có sau một lượt chăm sóc, vì lời ở đó không đi tới câu hỏi nào khác, và
  không có sau khi bảo dừng, tắt tiếng hay quên.
- **Về nơi này** (0.302): hàm có `here`; khu vực là nơi có người đã đặt trong ứng dụng (`setup/place`).
  Mô hình đặt nó cho câu hỏi về nơi đèn đang đứng, và chỉ được cho biết là đã có khu vực, không biết là khu vực nào.
  `pai-mind` đặt tên khu vực và quốc gia trước các từ cần tra, và lượt kể kết quả đọc được chúng, nên lamp nói
  được nó đã tra ở đâu. Khi chưa đặt thì không có `here`; nếu vẫn được gọi thì không tra gì
  (`no_place`) và nó hỏi họ đó là nơi nào ([owner-place.md](../owner-place.md)).
- **Ngày nằm trong câu tra:** công cụ tìm kiếm không biết hôm nay là ngày nào, và mô hình được cho biết
  điều đó. Khi hỏi "bây giờ" mà không có ngày, nó trả về các trang của tháng 10 và tháng 11.
- **Chờ người đã hỏi:** khi người quen đã hỏi đang ở ngoài tầm nhìn và có người khác ở đó, hoặc không có ai: người đi
  lấy cà phê được kể khi họ trở lại trong tầm nhìn, bằng lời được viết lúc đó. Nếu họ đi giữa hai câu của lời
  kể, phần còn lại được kể khi họ trở lại, và không ai khác nghe thấy.
  Trong phòng riêng thì kể cho người đang có mặt. Người vừa đứng dậy còn được tính là có mặt trong 20 giây (`here.someone`):
  trong lúc đó điều tìm được vẫn được kể. Các câu khác được cho biết có điều đang chờ một người đã rời đi, không cho biết là điều gì.
- **Có người nói trong lúc đó:** câu ấy được trả lời trước, và được cho biết lamp đang tra gì. Lời của câu
  hỏi chỉ dành cho người đã hỏi, trừ khi là phòng riêng.
- **Hai câu hỏi trong một câu nói là hai lượt tra,** mỗi lượt được kể trong một lượt nói riêng. Lượt đang kể biết còn tra gì khác
  cho câu đó (`Looked::ask`).
- **Thế giới được cho biết** (0.315): `looking` của `talk/state` có câu đó, từ khi nào và tra gì (0.417), từ lúc gọi cho đến khi điều tìm được đã được
  kể hoặc đã bỏ. "Để mình xem" là một câu trả lời đã xong, nên nếu không có điều này, dòng suy nghĩ tưởng câu hỏi là việc của nó.
  `kept` (0.475) cho biết điều tìm được đã có và đang chờ người hỏi, người đã rời đi.
- **Mind khởi động lại giữa chừng** (`Mind::take_up`): lượt tra mất theo mind đã bắt đầu nó, còn "để mình xem" vẫn là một lời
  hứa. Vì vậy mind mới đọc `talk/state` cuối cùng để biết đang tra cho câu nào, và người đã hỏi nghe
  `pai_msgs::TURN_LOST`, theo đúng các quy tắc trong danh sách này. Câu hỏi không được giữ lại nên nó không thể tự tra lại. Câu mà
  câu trả lời còn dang dở là việc của `pai-act` ([act.md](../act.md#with-no-mind)).
- **Sau những câu trả lời đi trước nó:** câu "để mình xem", và mọi câu trả lời đã biết về lượt tra, phải nói
  xong rồi mới kể kết quả, kể cả khi web nhanh hơn. **Lời kể được viết trong lúc đó:** mô hình được hỏi ngay khi
  có kết quả, với đúng những gì nó sẽ được biết ở lượt của mình; lời ấy chờ câu "để mình xem" nói xong rồi được nói
  ngay sau đó (`word_ahead`). Nếu trước đó đèn nói thêm điều khác thì viết lại, và không viết trước khi giọng nói
  còn đang giữ lời khác của đèn.
- **Lời gọi thêm một lần tra không phải là câu trả lời:** khi mô hình được cho biết kết quả đầu tiên rồi viết "Các trang không khớp nhau. Để mình
  tra lại." và gọi thêm một lần tra, không lời nào trong đó được nói ra, dù được viết trước hay viết trong lượt của nó. Người ta nghe kết quả của lần
  tra thứ hai, và bộ nhớ không giữ gì của lần đầu. Những lời như thế có trong 7 trên 46 lần tra (đèn thật, 29 tháng 12), nói ra mất 13 đến 20 giây trước câu trả lời.
  Lời về các lần tra sau thì vẫn được nghe; lời của lần đầu cũng vậy nếu từ chữ đầu đến chữ cuối mất hơn nửa giây, vì lúc đó giọng nói đã nhận chúng.
- **Bỏ:** khi có người bảo dừng, tắt tiếng hoặc bảo quên kể từ câu đó, khi một câu mới hơn đã đang nói lúc lượt tra bắt
  đầu và có lời, dù là lời rút lại hay phần họ nói tiếp ("thời tiết thế nào?", "ở Hamburg"): câu ấy thay chỗ câu trả lời kia, như với
  các hành động của nó, chỉ là lượt tra không còn chờ câu đó trước khi bắt đầu (`looks_in_place_of`; câu bắt đầu sau lượt tra không bỏ
  gì của nó), hoặc khi không
  còn ai ở đó mà lamp không biết ai đã hỏi: không ai nói được người đến sau có phải người đó không.
  Sau bốn việc đầu cũng không có lượt tra nào khác được gửi đi, kể cả khi mô hình còn đang viết.
- **Nói một lần:** dòng suy nghĩ có thể tự biết câu trả lời và nói ra trong lúc đang tra web. Điều tìm được chờ đến khi giọng nói đã nói xong câu đó, hoặc đã bỏ nó. Lượt kể điều tìm được được cho biết đèn đã nói gì từ lúc có câu hỏi, đúng phần họ đã nghe được, và có thể thôi không nói nữa (`[quiet]`). Nếu bị ngắt trước khi tới câu trả lời thì vẫn kể. Phần họ chưa nghe không được ghi ở đó: khi đọc thấy nó bên cạnh câu nói, mô hình tưởng là đã nói rồi. Câu bị ngắt mà không ai cho biết họ đã nghe được bao nhiêu thì không được liệt kê (`pai-voice` chỉ cho biết điều đó với một lượt trò chuyện, `pai-speak` với mọi câu): khi đó vẫn kể điều tìm được.
- **Lượt bị bỏ, hoặc không ai nghe thấy:** xin lại. Đã nói rồi bị ngắt, hoặc mô hình chọn không nói: xong.
- **Chỉ đặt lời một lần:** lời đến sau khi lượt đã hết giờ, hoặc chưa ai nghe thấy, được nói nguyên văn ở lượt
  sau, trừ khi từ lúc viết ra chúng đèn đã nói thêm điều khác: khi đó mô hình đặt lời lại. Nếu mô hình lỗi, lamp nói `pai_msgs::TURN_LOST` bằng ngôn ngữ của chủ, và thế là xong.
- **Khi dịch vụ giọng nói không liên lạc được** (`voice/link`): chờ.
- **Không lời nào của ai trên topic mở:** lời xin lượt không nêu câu hỏi hay câu trả lời.

Nhiều lượt tra chạy cùng lúc, lượt chậm không giữ lượt khác. `pai-search` không có giới hạn riêng: bao nhiêu
lượt cùng lúc, của ai trước và lượt chậm dừng khi nào là do proxy quyết định (`X-Lamp-Own`,
[cloud.md](../cloud.md)). Câu trả lời gồm tối đa ba kết quả ngắn hoặc lý do. Xem
[hợp đồng dịch vụ](../brain-v3-contract.md).

Để thay nhà cung cấp tìm kiếm, hãy triển khai `Provider` trong `pai-search` và chọn
bản triển khai đó trong mã khởi động. Nhà cung cấp trả về JSON theo cấu trúc SearXNG
và phải hủy truy vấn khi tác vụ bị bỏ. Dịch vụ áp dụng thời hạn và lọc kết quả cho mọi bên gọi.

**Lần nhìn lại kết thúc ra sao** (`undone.rs`): câu trả lời đã chọn im lặng (`[quiet]`), và không làm gì hoặc chỉ dừng lại, thì không có lần nhìn lại nào: sau một tiếng "stop", lần nhìn lại đã xóa một lời nhắc mà không ai hay (30 tháng 12). Với mỗi câu trả lời, nhật ký ghi người ta có trông vào câu trả lời đó không, và lần nhìn
lại đã kết thúc thế nào: nó gọi hàm nào (chỉ tên hàm), không còn gì để làm, có câu mới hơn, không kịp (3 giây), hay không có lần nhìn lại nào và vì sao.
Câu "Xin lỗi! Thế này đỡ hơn chưa?" cũng được tính là trông vào: nó nói rằng đèn đã đổi gì đó.
Việc lần nhìn lại đã làm thì không nói lại, trừ khi câu trả lời trước đó không có lời nào: lúc đó chưa ai nghe về việc ấy, nên đèn nói ra.
Lần nhìn lại bỏ qua lệnh dừng (`undone::may_follow`), còn một động tác nó gọi thì được làm và `say` của động tác đó không được nói: "Can you nod for me?" nhận "There." mà không gật khi động tác còn bị bỏ qua và dấu của nó bị bỏ (Nova, 30 tháng 12, #13107). Một động tác mà lời đã đánh dấu (`[nod] There.`) thì bị bỏ qua, trừ khi dấu đó bị bỏ hoặc thất bại: lần nhìn lại chỉ được kể những gì đã gọi, và trong cả 7 lần nhìn lại có gọi động tác trong nhật ký của đèn thử ngày 29-30 tháng 12, dấu đã làm động tác đó rồi (Builder 3 trên #13287). Sau những lời không ai trông vào thì không có lần nhìn lại nào; còn sau những lời có người trông vào, một cái gật tự ý đến chậm một giây thường đến mức nào thì chưa đo (10 trên 100 câu thường trước khi có câu hỏi đó, 27 tháng 12).

**Lời từ chối việc đèn tự làm** (`a_no.rs`): "Uống ngụm nước nhé?" "Hôm nay thôi, cảm ơn." "Ừ.", rồi một giờ sau đèn lại hỏi. Lần nhìn lại coi đó
là câu trả lời cho lời mời và không thấy gì để làm. Vì vậy, khi lần nhìn lại không làm gì, hoặc không ai trông vào câu trả lời, đèn hỏi thêm một
câu, chỉ dựa vào lời nói (`a_no.md`): họ bảo để hôm nay thôi, thôi hẳn, làm lại, hay không phải các ý đó? Từ trả lời sẽ tắt kỹ năng
(`turn_skills`). Chỉ hỏi ngay sau lời của chính kỹ năng. Việc bật lại là của cuộc trò chuyện: hỏi ở đây thì câu "Nói lại đi" cũng bị hiểu là bật lại. Riêng một phần của kỹ
năng thì câu hỏi này không phân biệt được; việc đó vẫn thuộc về cuộc trò chuyện.

**Việc kỹ năng hiện không làm được thì đèn không hứa** (`Listed::by_itself_now`): phần nào chỉ một dữ kiện trong `world/state` mới cho biết thì được
ghi là "không có số đo" khi dữ kiện đó vắng mặt. Khi ấy cả kỹ năng được mô tả bằng những gì các phần còn lại làm, không bằng câu của chính nó: được hỏi
nó làm gì, đèn từng nói "tôi để ý cách bạn ngồi, bạn khom lưng thì tôi nhắc", trong khi không có gì đo cách ngồi. Khi có dữ kiện, hoặc khi không phần
nào đến được, câu của kỹ năng giữ nguyên.
