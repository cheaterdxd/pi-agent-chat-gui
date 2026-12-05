# Discovery: làm nhiều project cùng lúc trong PI GUI

Trạng thái: **brainstorm và đề xuất ưu tiên**, chưa phải tính năng đã triển khai hoặc roadmap đã chốt. Mốc đối chiếu source: `a5aed1a`.

Ưu tiên chạy A trong khi chuyển sang B đã được cụ thể hóa thành [kế hoạch triển khai multi-project](MULTI_PROJECT_IMPLEMENTATION_PLAN.md): ownership, phạm vi hai kết nối đề xuất, các lát cắt triển khai và tiêu chí kiểm thử. Đây vẫn là plan, chưa có thay đổi multi-runtime trong source.

## Mục tiêu và giả định

Đối tượng giả định: dev cá nhân làm 2–5 repository, luân phiên giữa sản phẩm chính, thư viện và công việc khách hàng; đôi khi frontend/backend thuộc cùng một sản phẩm. Mục tiêu là tận dụng lúc agent đang làm, quay lại đúng ngữ cảnh và nhận ra việc cần xử lý mà không phải mở từng project.

Kết quả mong muốn:

- A đang chạy, vẫn đọc/soạn/gửi việc ở B; lỗi hoặc Stop của A không làm gián đoạn B.
- Nhìn được project nào đang chạy, cần trả lời, gặp lỗi hoặc vừa có kết quả.
- Chuyển việc nhanh, giữ draft/vị trí đọc và nhận biết đúng working folder trước khi Send.
- Quay lại công việc sau vài giờ/ngày mà không phải đọc lại toàn bộ transcript.

Đây là giả thuyết sản phẩm, chưa có phỏng vấn hoặc số đo mới để chứng minh mức độ phổ biến hay lợi ích.

## Nền tảng hiện có và khoảng trống

App đã có project/session, draft riêng, lưu reference, import, pin/archive, Ctrl+K, trạng thái unseen/error và vị trí đọc runtime. Không đề xuất lại những chức năng đó như tính năng mới.

Điểm nghẽn hiện tại: [HarnessApp](../src/app.rs) giữ một `Live` và một `running`; `select_session()` chặn đổi session/project khi có run. [Live](../src/app/live.rs) chứa binding, queue recovery, model, pending requests và extension dialog cho kết nối duy nhất. [Bridge](../src/pi/transport.rs) đã có process generation và bounded mailbox cho từng process, nhưng chưa có điều phối nhiều runtime.

Vì vậy, nhiều tab hoặc thêm cửa sổ đơn thuần chưa giải quyết được chạy đồng thời. Cần tách session đang xem khỏi session sở hữu runtime trước khi mở nhiều run. Khả năng nhiều PI process cùng dùng installation/auth/config cũng cần kiểm chứng riêng.

## Cây cơ hội

```text
Dev làm hiệu quả trên nhiều project
├─ Tận dụng lúc agent đang xử lý
│  ├─ Chạy độc lập ở hai project
│  └─ Chuyển xem/soạn mà không dừng run
├─ Biết việc nào cần con người
│  ├─ Hộp cần chú ý xuyên project
│  └─ Trạng thái tổng quan từ lifecycle thật
├─ Quay lại đúng công việc
│  ├─ Thanh project đang làm
│  ├─ Ghi chú tiếp tục
│  └─ Bộ project theo công việc
└─ Điều phối các repo liên quan
   ├─ Bàn giao context có chọn lọc
   └─ Liên kết việc phụ thuộc, người dùng tự quyết định gửi
```

## 15 ý tưởng từ ba góc nhìn

### Product Manager

| ID | Ý tưởng | Giá trị cần kiểm chứng |
| --- | --- | --- |
| P1 | **Chạy song song theo project**: bắt đầu với hai run ở hai working folder độc lập, mỗi run do người dùng gửi rõ ràng. | Giảm thời gian chờ khi xen kẽ công việc. |
| P2 | **Bộ project theo công việc**: lưu nhóm frontend/API/docs và session xem gần nhất để mở lại một lượt. | Giảm công chọn lại project cho một sản phẩm hoặc khách hàng. |
| P3 | **Ghi chú tiếp tục**: mỗi session có ghi chú ngắn về việc đã làm, bước tiếp theo và điều đang vướng. | Giảm công nhớ lại khi đổi việc hoặc quay lại hôm sau. |
| P4 | **Liên kết việc phụ thuộc**: đánh dấu việc ở B cần kết quả của A; mở kết quả/soạn draft cho B sau khi A có kết quả. | Giảm bỏ sót phối hợp giữa repo; gửi vẫn do người dùng quyết định. |
| P5 | **Usage theo project**: tổng hợp token/cost do PI báo và đặt ngưỡng nhắc riêng. | Giúp phân bổ sử dụng theo khách hàng/sản phẩm; không hứa hard spending cap. |

### Product Designer

| ID | Ý tưởng | Trải nghiệm đề xuất |
| --- | --- | --- |
| D1 | **Thanh project đang làm** | Ghim một số project vào thanh chuyển nhanh; mỗi mục có tên, run/attention badge và session gần nhất, dùng được bằng bàn phím. |
| D2 | **Hộp cần chú ý** | Một nơi xem project có extension dialog đang chờ, lỗi hoặc run vừa settled; click mở đúng session. |
| D3 | **Đích gửi luôn rõ** | Composer ghi tên project/session và cho xem cwd thật; màu chỉ bổ trợ vì session được move vẫn giữ cwd gốc. |
| D4 | **Hai chat cạnh nhau** | Cửa sổ rộng có thể đọc A bên cạnh B; mỗi composer ghi rõ đích, cửa sổ hẹp trở lại một chat. |
| D5 | **Bàn giao context có chọn lọc** | Chọn đoạn kết quả ở A, xem trước rồi thêm vào draft B kèm nguồn; không tự gửi hoặc chép cả transcript. |

### Software Engineer

| ID | Ý tưởng | Khả năng kỹ thuật / điều cần xác minh |
| --- | --- | --- |
| E1 | **Bộ quản lý runtime có giới hạn** | Mỗi session kết nối có runtime riêng; bắt đầu giới hạn hai, cô lập request/event/crash và thao tác Stop. Là nền tảng cho P1. |
| E2 | **Giữ kết nối idle trong lúc app mở** | Chuyển xem session không phải restart process đã kết nối; có giới hạn tổng runtime và không thu hồi process đang chạy. Restart app vẫn disconnected. |
| E3 | **Phát hiện trùng working folder** | So sánh cwd đã canonicalize giữa các runtime và chỉ rõ khi hai run dùng cùng folder; không xem đây là bảo đảm tránh xung đột filesystem. |
| E4 | **Mặc định kết nối theo project** | Lưu lựa chọn launch được GUI hỗ trợ và ưu tiên model để áp dụng có chủ đích khi kết nối; model/catalog/config thực tế vẫn do PI xác nhận. |
| E5 | **Ngân sách event/RAM toàn app** | Chia lượt xử lý event giữa các runtime, có giới hạn tổng mailbox/cache để project stream mạnh không làm project khác hoặc composer bị đói tài nguyên. |

## Năm ưu tiên

Đây là đánh giá định tính dựa trên mục tiêu và source hiện tại. Effort thể hiện tương quan, không phải ước lượng ngày công. Thứ tự có xét dependency: P1 tốn công nhất nhưng mở khóa giá trị chính của yêu cầu.

### 1. Chạy song song theo project — P1 + E1/E5

**Mô tả:** A tiếp tục chạy khi người dùng mở B và chủ động gửi task thứ hai; bản đầu giới hạn hai run ở hai working folder độc lập.

**Vì sao chọn:** giải quyết trực tiếp nút thắt hiện có. Giá trị nằm ở giữ nguyên run khi chuyển việc, vượt ra ngoài quản lý nhiều reference/session đã có.

**Tác động / effort:** rất cao / lớn. Cần thay đổi ownership của live state và event routing, không chỉ UI.

**Giả định cần kiểm chứng:** người dùng thường có hai việc độc lập; installation/provider cho phép hai process/run; chi phí và tài nguyên vẫn chấp nhận được. Cần kiểm tra các PI operations có ghi cấu hình dùng chung trước khi coi model/setup giữa hai runtime là độc lập hoàn toàn.

**Thử nghiệm:** trước hết dùng hai fake PI process để kiểm tra stream xen kẽ, timeout, extension dialog, queue/Stop, crash và close. Sau đó mới làm bài PI thật có chủ đích trên hai project thử để đánh giá lợi ích và khả năng tương thích. Chưa có kết quả thử nghiệm này.

### 2. Hộp cần chú ý xuyên project — D2

**Mô tả:** một danh sách gọn tập trung extension dialog đang chờ, lỗi và kết quả mới từ tất cả runtime trong app.

**Vì sao chọn:** khi có nhiều run, khó biết cần quay về đâu. Tổng hợp trạng thái theo hành động cần làm hữu ích hơn chỉ đếm số agent đang chạy; mở rộng unseen/error hiện có ra toàn workspace.

**Tác động / effort:** cao / vừa, phụ thuộc event routing của nhiều runtime.

**Giả định cần kiểm chứng:** người dùng thích một danh sách tập trung; thông báo chỉ theo sự kiện đáng chú ý đủ để không gây nhiễu. Chỉ dùng trạng thái PI thực sự báo: extension dialog là một dạng đang chờ đã biết, không đoán mọi tình huống “cần bạn”.

**Thử nghiệm:** prototype ba project với một dialog, một error và một settled run; đo có tìm đúng việc cần xử lý và mở đúng session không. Gộp thông báo lặp và không chiếm focus khi người dùng đang gõ. Có thể thêm OS notification tùy chọn sau khi luồng trong app tốt.

### 3. Thanh project đang làm, rõ đích gửi — D1 + D3

**Mô tả:** chuyển nhanh giữa các project/session gần đây, giữ draft/vị trí đọc, trong khi composer luôn ghi rõ nơi sẽ nhận prompt.

**Vì sao chọn:** đây là thao tác lặp thường xuyên nhất. Tận dụng Ctrl+K và stable session IDs đã có, đồng thời giải quyết nguy cơ gửi nhầm khi nhiều run hoạt động.

**Tác động / effort:** cao / vừa. Có thể prototype sớm; khả năng chuyển trong lúc chạy cần nền tảng ưu tiên 1.

**Giả định cần kiểm chứng:** dev có một nhóm nhỏ project dùng thường xuyên; thanh này nhanh hơn project dropdown hiện tại và vẫn gọn ở cửa sổ hẹp. Phím chuyển nhanh phải tránh xung đột editor/IME.

**Thử nghiệm:** thực hiện chuỗi A → B → C → A với draft riêng và một run đang stream; ghi số thao tác, thời gian tìm đúng session và lỗi nhận biết đích so với UI hiện tại. Không tự chuyển focus theo thông báo.

### 4. Ghi chú tiếp tục — P3

**Mô tả:** ghi chú do người dùng sửa, gồm “đã làm / làm tiếp / đang vướng”, gắn với session và dễ đọc khi quay lại.

**Vì sao chọn:** giải quyết quên ngữ cảnh ngay cả khi các project không liên quan nhau. Chi phí tương đối thấp và không phải tạo thêm model call để tóm tắt.

**Tác động / effort:** vừa đến cao / nhỏ đến vừa. Nếu persist thành field mới thì cần schema/migration/recovery như mọi metadata mới; ghi chú là plaintext.

**Giả định cần kiểm chứng:** người dùng chịu cập nhật ghi chú ngắn và thấy nó hữu ích hơn title/draft hiện có. Ghi chú không được tự chèn vào prompt hoặc trình bày như bộ nhớ agent đã nhận.

**Thử nghiệm:** quay lại ba session sau một ngày, so sánh thời gian xác định bước tiếp theo khi có/không ghi chú. Bắt đầu bằng nhập thủ công; đề xuất summary bằng model chỉ xét nếu thao tác này thực sự cần.

### 5. Bộ project theo công việc — P2

**Mô tả:** lưu bộ “Sản phẩm X” gồm các project/session liên quan để mở lại danh sách làm việc trong một thao tác.

**Vì sao chọn:** bổ sung một lớp tổ chức giữa toàn workspace và project riêng lẻ, phù hợp dev dùng nhiều repo cho một sản phẩm hoặc luân phiên khách hàng.

**Tác động / effort:** vừa / vừa. Trọng tâm là membership và điều hướng; không cần split view trong bản đầu.

**Giả định cần kiểm chứng:** các project thường được dùng thành nhóm ổn định; đủ người thấy nhóm thủ công có ích hơn recent/pin.

**Thử nghiệm:** hai bộ gồm ba repo mỗi bộ; mở lại bộ sau restart và kiểm tra có trở về đúng project/session không. Chỉ khôi phục cách sắp xếp/reference; Connect và Send vẫn là thao tác riêng. Nếu persist metadata mới, cần migration/recovery tests.

## Đề xuất MVP và trình tự

**MVP gồm ưu tiên 1–3:**

1. Mở project A và gửi task.
2. Chuyển sang B trong khi A còn chạy; đọc/soạn/gửi task B.
3. Nhìn thấy cả hai trạng thái; A có lỗi/dialog/kết quả mới thì xuất hiện trong hộp cần chú ý.
4. Mở đúng A để xử lý; Stop A chỉ tác động queue/run A, B tiếp tục.
5. Đóng app thì giải quyết các run của GUI theo lifecycle rõ ràng; mở lại disconnected và không replay.

Có thể dựng prototype điều hướng/inbox trước để đánh giá UX, nhưng không phát hành chúng với lời hứa multi-run trước khi runtime độc lập hoạt động. Sau MVP mới bổ sung ghi chú và bộ project. Nếu công việc chủ yếu là frontend/backend liên kết chặt, nâng D5 bàn giao context lên trước bộ project; nếu hầu hết repo độc lập, giữ thứ tự trên.

## Điểm kỹ thuật cần giữ khi chuyển thành spec

- Tách `viewed_session_id` khỏi registry runtime keyed bằng stable session ID. Thông điệp và actions phải mang runtime/session identity cùng process generation; không route theo `active` hiện tại. Request ID chỉ có nghĩa trong đúng runtime.
- Mỗi runtime giữ pending requests, model/thinking, usage, queue, dialog và recovery của nó. Không mở cùng một PI session file trong hai process; các alias/path cần được xét khi kiểm tra trùng.
- `agent_settled` tiếp tục sở hữu run completion. Stop vẫn clear queue trước abort trong đúng runtime; ACK cũ không xóa snapshot mới.
- Nhiều mailbox riêng chưa đủ: cần giới hạn tổng tài nguyên và lượt xử lý để UI luôn đáp ứng. Đo hiệu năng với multi-stream trước khi công bố số run được hỗ trợ.
- Restore vẫn disconnected, không tự launch, retry hoặc replay. Process chỉ chạy khi app còn mở trong đề xuất đầu; detached/background daemon là quyết định riêng.
- PI tiếp tục sở hữu transcript, auth, provider config và execution. GUI lưu supported metadata/settings/drafts; metadata mới cần schema và migration phù hợp.
- Cwd session có thể khác project group sau Move; composer hiển thị đích thực. Một project khác tên cũng có thể trỏ cùng folder. Worktree/checkout trùng và process ngoài GUI khiến cảnh báo folder không thể là sandbox hoặc bảo đảm cô lập.

## Ý tưởng giữ lại cho vòng sau

D5 bàn giao context rất đáng thử cho nhiều repo của cùng sản phẩm; thao tác phải xem trước, thêm vào draft đích mà không ghi đè và Send riêng. D4 split view tốn diện tích và tăng rủi ro focus nên đợi chứng minh nhu cầu đọc đồng thời. P4 dependency chỉ nên là liên kết/nhắc thủ công trước khi bàn đến orchestration. P5 usage chỉ trình bày số PI báo, phân biệt thiếu dữ liệu và tránh đếm trùng stats cumulative của cùng session.

Không có phỏng vấn, provider probe, performance measurement hoặc thay đổi runtime/UI trong lượt brainstorm này. Các thí nghiệm và MVP phía trên là bước đề xuất tiếp theo.
