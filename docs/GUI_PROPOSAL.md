# Đề xuất GUI cho PI agent

Trạng thái: tài liệu đề xuất/định hướng kiến trúc. Checkpoint thực tế ngày 1/12/2026 là live RPC alpha 0.3.0, đã kết nối PI cài trên máy và kiểm thử model/tool thật. Xem `IMPLEMENTATION_PLAN.md` và `LIVE_TEST_REPORT.md`; đề xuất bên dưới không phải xác nhận mọi tính năng đã hoàn tất.
Ngày khảo sát: 2026-12-01.
Phạm vi ban đầu: Windows x64; thiết kế có thể mở rộng sang macOS/Linux.
Hiện trạng: đã khởi tạo Cargo app egui/eframe với dữ liệu mô phỏng; PI cài trên máy được khảo sát là 1.7.0.
Yêu cầu đã làm rõ: GUI cho agent theo hướng harness; máy đã có PI hoặc người dùng cung cấp `pi.exe` portable. Phạm vi sản phẩm không gồm editor, IDE hay trình quản lý Git.

## 1. Hướng đề xuất

Đề xuất sau khi làm rõ phạm vi: **Rust + egui/eframe**, điều khiển **PI qua RPC/JSONL**. Prototype UI đã triển khai theo hướng này; benchmark hệ thống và kết nối PI thật vẫn chưa hoàn thành.

`egui` là thư viện GUI Rust; `eframe` cung cấp khung ứng dụng desktop, cửa sổ và tích hợp rendering. Bản desktop có thể vẽ giao diện trực tiếp mà không cần WebView hay JavaScript frontend. `eframe` vẫn có phụ thuộc về cửa sổ, đồ họa và clipboard; Rust không tự bảo đảm executable nhỏ hoặc RAM thấp. [2][7]

PI tiếp tục thực hiện gọi model, chạy tool, quản lý context và ghi session. GUI tập trung vào giao việc, điều khiển vòng chạy agent, quan sát tools, quản lý phiên và cấu hình harness. RPC phù hợp với client viết bằng ngôn ngữ khác như Rust. [3]

Luồng chính:

```text
Một tiến trình GUI Rust
  egui/eframe: hội thoại, điều khiển, timeline, cấu hình
       ↕ state và channel nội bộ
  Worker Rust: vòng đời PI, đọc/ghi RPC, xử lý event
       ↕ JSONL qua stdin/stdout
  PI đã cài hoặc pi.exe portable: agent và hệ sinh thái
```

Hai cách chọn PI:

- **PI đã cài:** tìm lệnh PI trong PATH hoặc cho chọn đường dẫn; xử lý đúng launcher Windows như `.cmd` nếu có.
- **PI portable:** cho chọn `pi.exe`; có thể phát hiện executable cạnh GUI theo quy tắc rõ ràng. Khởi chạy bằng đường dẫn tuyệt đối và giữ cwd của tác vụ.

GUI kiểm tra phiên bản và khả năng RPC của executable thực tế. GUI không đóng gói lại PI/Node.js; runtime của PI do bản PI người dùng chọn đảm nhiệm. Đường dẫn chương trình và nơi lưu sessions/config là hai thiết lập riêng; chọn executable portable không tự đồng nghĩa mọi dữ liệu cũng được lưu portable.

## 2. Đánh giá các hướng triển khai

| Hướng | Điểm phù hợp | Đánh đổi | Đánh giá cho dự án |
|---|---|---|---|
| Rust + egui/eframe + PI RPC | UI và bridge cùng Rust; desktop rendering trực tiếp; phù hợp panel điều khiển và timeline | Markdown, chọn văn bản dài, bố cục hội thoại và nhập tiếng Việt phải kiểm thử kỹ; cần tối ưu scrollback | Ưu tiên cho prototype |
| Rust + iced + PI RPC | UI Rust với mô hình reactive, hỗ trợ tác vụ async và nhiều renderer | Cần so sánh công sức xây UI, dung lượng và hành vi văn bản trong prototype thực tế | Phương án Rust thay thế |
| Tauri + Svelte + PI RPC | Backend đã là Rust; UI HTML/CSS thuận tiện cho hội thoại phong phú | Giao diện chạy trong WebView; có thêm frontend JavaScript và bridge IPC | Giữ làm phương án khi ưu tiên giao diện web |

`egui` và `iced` đều có thể làm ứng dụng desktop Rust; Tauri kết hợp Rust với WebView. So sánh trên là đánh giá độ phù hợp với phạm vi sản phẩm, chưa phải kết quả benchmark. [1][2][7][8]

Rust chủ yếu giúp kiểm soát phần GUI, parse event, state và tiến trình. Thay ngôn ngữ của GUI không làm model trả lời nhanh hơn hoặc tự tăng tốc tool mà PI gọi. Độ mượt còn phụ thuộc virtualized transcript, cache layout/Markdown, tần suất repaint và backpressure.

## 3. Định nghĩa bản đầu đủ tính năng

Bản 1.0 cần hoàn thành được vòng làm việc: chọn PI và thư mục tác vụ → chọn model/cấu hình → giao việc → theo dõi tool → điều chỉnh hoặc dừng → xem kết quả → tiếp tục phiên sau.

| Nhóm | Chức năng cần có | Cách tích hợp và giới hạn |
|---|---|---|
| Projects và sessions | Project có folder/default harness và chứa nhiều sessions; nhớ phiên đang xem theo project | Session giữ cwd và hội thoại/draft/queue riêng; đổi project default chỉ áp dụng session mới |
| Hội thoại | Streaming Markdown, code block, copy, tìm trong phiên, kéo thả ảnh và file | RPC prompt hỗ trợ text/ảnh; file cần cơ chế đính kèm riêng, giới hạn kích thước và hiển thị rõ nội dung đưa vào context |
| Điều khiển agent | Dừng, gửi hướng dẫn giữa tác vụ, xếp việc tiếp theo, xem và xóa queue | `abort`, `steer`, `follow_up`, `clear_queue` |
| Tool timeline | Xem tool nào đang chạy, tham số, kết quả, thời lượng, lỗi và output mở rộng | Dựng UI từ event; transcript đầy đủ vẫn do PI lưu |
| Model và context | Chọn provider/model, mức thinking được hỗ trợ, token, chi phí, mức dùng context, compact | RPC model/thinking/stats/compaction; dữ liệu không có phải hiện trạng thái chưa xác định |
| Sessions | Tạo, tiếp tục, đổi tên, tìm, fork, clone và xem cây nhánh | Một phần có RPC; danh sách phiên và điều hướng nhánh cần adapter được kiểm thử |
| Tương tác extension | Hộp chọn, xác nhận, nhập một dòng/nhiều dòng, thông báo, status và widget văn bản | Theo giao thức extension UI của RPC; API `editor` là hộp nhập nhiều dòng, không phải tính năng IDE |
| Skills và prompts | Tìm lệnh, gọi skill, phân biệt nguồn cá nhân/dự án, mở file hướng dẫn | `get_commands` và `prompt`; màn hình quản lý cài gói cần backend riêng |
| MCP và packages | Danh sách, trạng thái, bật/tắt, cài/gỡ và hiển thị log; hỗ trợ đăng nhập khi cần | Wrapper cho CLI/config tương ứng; không giả định mọi slash command TUI đều chạy qua RPC |
| Providers và Harness profiles | Settings riêng cho endpoint/auth/model catalog và template model/tools/skills/extensions/MCP/instructions; project chọn default, session giữ snapshot + model override | Chat chỉ có selectors và Applied config chỉ đọc; sửa template không âm thầm thay session cũ; kích hoạt thật phải theo khả năng PI |
| Khôi phục và chẩn đoán | Tự lưu nháp, nhận biết PI thoát, khởi động lại, mở lại session, log đã che thông tin nhạy cảm | Khôi phục từ session PI; tác vụ đang chạy không được coi là tiếp tục chính xác sau crash |
| Desktop và khả năng sử dụng | Command palette, phím tắt, focus bàn phím, dark/light, thông báo hoàn tất, nhớ bố cục | Native dialog và UI; thông báo theo trạng thái thực của agent |

Các RPC được nêu ở bảng có trong tài liệu PI 1.7.0 đã đọc. Những phần ghi backend/adapter là công việc GUI phải bổ sung. [3][4][5][6]

## 4. Giới hạn tương thích phải thể hiện rõ

- RPC chuyển được `select`, `confirm`, `input`, `editor`, thông báo và widget văn bản. `ctx.ui.custom()` và một số chức năng gắn trực tiếp với terminal bị giới hạn hoặc không hoạt động. Cần ma trận extension đã kiểm thử, tránh quảng bá tương thích toàn bộ. [5]
- `get_commands` có extension commands, skills và prompt templates, nhưng không phải danh sách đầy đủ lệnh TUI. Những màn hình như cấu hình, đăng nhập và quản lý package cần luồng GUI/CLI riêng. [4]
- Cây session có thể đọc bằng RPC. Chuyển đến một entry bất kỳ không nên được hứa chỉ từ lệnh `get_tree`; cần adapter hoặc kiểm tra API SDK phù hợp. [4][6]
- Tích hợp hiện tại ưu tiên executable và RPC để dùng được cả PI đã cài và PI portable. Cần ma trận tương thích theo phiên bản executable; chưa giả định mọi bản `pi.exe` có cùng tập lệnh.
- Project trust và hộp thoại xác nhận không phải sandbox hệ điều hành. Nếu sản phẩm có chế độ duyệt tool, nó phải chặn thực sự ở backend/extension, không chỉ là nút trong UI. [9]

## 5. Cách giữ app gọn

- Build GUI Rust desktop với tập feature cần thiết; lựa chọn renderer theo kết quả đo và tương thích Windows, không mặc định bật mọi backend đồ họa.
- Bắt đầu bằng worker đọc/ghi tiến trình và channel; chỉ thêm async runtime nếu bài toán thực tế cần. Không block UI thread bằng I/O hoặc chờ tool.
- Transcript chỉ layout phần cần hiển thị; cache Markdown/layout, tải output dài theo yêu cầu và gom cập nhật streaming.
- Repaint theo input hoặc event. Với egui/eframe, tránh vòng lặp yêu cầu repaint liên tục khi idle. Tài liệu egui lưu ý layout scrollback lớn có thể tốn CPU. [2]
- Session không chạy chỉ giữ metadata. Mặc định giới hạn một agent chạy đồng thời; không kết thúc ngầm phiên đang có tác vụ.
- PI giữ session JSONL. GUI chỉ lưu cấu hình giao diện và cache/index có thể tái tạo; giới hạn buffer event/output trong RAM.
- MCP và browser được tính riêng khi đo tài nguyên; kiểm tra hành vi kết nối theo cấu hình PI thực tế.
- Cập nhật GUI có phiên bản riêng. Người dùng tiếp tục kiểm soát executable PI và package đang dùng.

## 6. Ngân sách hiệu năng để kiểm chứng

Các con số sau là mục tiêu cho prototype, không phải kết quả đo:

| Hạng mục | Mục tiêu ban đầu | Phạm vi đo |
|---|---|---|
| GUI executable bản release | Thử nghiệm mục tiêu ≤ 15 MiB | Tính cả asset/font đi kèm; ghi rõ kích thước nén và giải nén; không gồm PI do người dùng cung cấp |
| RAM phần GUI | Đặt ngưỡng sau prototype renderer đầu tiên | Đo cả chi phí đồ họa; không lấy con số từ quảng cáo framework |
| RAM toàn bộ agent | Báo cáo riêng GUI, PI và MCP | Phụ thuộc bản PI và tools người dùng chọn; chưa cam kết ngưỡng tổng |
| Hiện cửa sổ có thể thao tác | ≤ 2 giây | Máy chuẩn dùng SSD; tách thời gian PI sẵn sàng |
| Idle | Không repaint liên tục; CPU gần mức nền trên máy chuẩn | Kiểm thử khi không có tác vụ và khi session còn mở |
| Phiên dài | 10.000 message vẫn cuộn và tìm dùng được | Dùng virtualization/phân trang và fixture kiểm thử |
| Streaming | Không giật khi tool output tăng nhanh | Đo độ trễ input, số lần render, giới hạn buffer và backpressure |

Phải báo cáo dung lượng GUI và runtime PI một cách tách bạch. Với GUI egui/eframe desktop, WebView2 không nằm trong kiến trúc được đề xuất; runtime của PI portable phụ thuộc executable người dùng chọn. Chưa xác minh hoặc benchmark một bản `pi.exe` cụ thể.

Các mục tiêu cần được kiểm chứng bằng release build; dependencies, renderer, font và tối ưu linker đều ảnh hưởng kết quả.

## 7. Bố cục giao diện đề xuất

Áp dụng định hướng của skill frontend-design: phần lớn diện tích dành cho tác vụ đang làm, tín hiệu màu dùng cho trạng thái có ý nghĩa, typography dễ đọc, hạn chế trang trí.

- Trái: Projects và danh sách nhiều sessions trong project đang chọn.
- Giữa: chọn harness/provider/model/thinking, Applied config chỉ đọc; hội thoại, tool timeline và composer.
- Phải: panel tùy chọn cho run/context/cost/queue; không chứa quản lý resources.
- Thanh trạng thái: PI đang dùng, trạng thái agent và thông báo preview rõ ràng.
- Settings riêng cho General, Projects, Providers và Harness profiles. Quản lý resource/install/config không đặt trong một chat session.

Token thị giác ban đầu, có thể thay đổi sau mockup: nền `#F5F7FA`, bề mặt `#FFFFFF`, chữ `#17202A`, đường phân cách `#DCE2E8`, nhấn `#2357B6`, thành công `#247346`; dùng Segoe UI trên Windows và system font ở nền tảng khác. Code dùng font monospace hệ thống. Ưu tiên chữ tiếng Việt, focus bàn phím rõ và chuyển động theo tùy chọn giảm hiệu ứng.

## 8. Lộ trình

Kế hoạch chi tiết, checklist triển khai và tiêu chí nghiệm thu từng mốc: [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md).

1. **Kiểm chứng nền tảng Rust:** dựng cửa sổ egui/eframe, worker RPC và chọn executable; thử PI đã cài và một bản portable thực tế; đo release binary, RAM/CPU; kiểm tra tiếng Việt, chọn/copy văn bản và transcript dài.
2. **Vòng làm việc hằng ngày:** chat, thư mục tác vụ, model, ảnh/file, tool timeline, session, queue, context/chi phí, tìm kiếm và xử lý lỗi.
3. **Hoàn thiện harness GUI:** cấu hình tools/resources, skills/packages/MCP, extension compatibility, quản lý vòng đời tiến trình và phát hành portable.
4. **Mở rộng theo workflow:** nhiều agent đồng thời, cấu hình tác vụ tái sử dụng, theo dõi tác vụ nền hoặc truy cập từ xa khi có yêu cầu cụ thể.

Chức năng điều phối nhiều agent phải phân biệt rõ phần PI thực sự cung cấp với orchestration do GUI bổ sung.

## 9. Những kiểm tra quyết định kiến trúc

- Bridge JSONL tách record bằng LF, đối chiếu request ID, đọc stdout liên tục và tách stderr. Kiểm thử chunk bị chia giữa UTF-8/JSON và chuỗi chứa Unicode U+2028/U+2029. [3]
- Phân biệt prompt được nhận với công việc hoàn tất; dùng `agent_settled`, không chỉ `agent_end`. [3]
- Dừng phiên có queue phải có chính sách rõ, tránh tiếp tục việc ngoài ý định sau khi bấm dừng. [4]
- Hộp thoại extension phải trả đúng ID khi xác nhận hoặc hủy; không để agent bị treo ở trạng thái chờ. [5]
- Trust phải có lựa chọn rõ khi mở dự án; không mặc định truyền `--approve` cho mọi thư mục. [9]
- Config được cập nhật có kiểm tra, giữ trường không liên quan; thông tin xác thực không được đưa vào frontend logs hoặc transcript chẩn đoán.
- Markdown/model output được coi là dữ liệu; đường dẫn và hyperlink chỉ được mở qua thao tác rõ ràng của người dùng.
- Kiểm tra version/capabilities, Windows path có khoảng trắng/Unicode, launcher `.cmd`, executable portable, cwd, tiến trình thoát bất ngờ và khởi động lại sau cập nhật.
- Kiểm tra nhập tiếng Việt bằng bộ gõ thực tế, font có đủ ký tự, DPI scaling, clipboard và việc chọn văn bản qua các khối hội thoại.

## 10. Nguồn đã đọc

Tài liệu PI được đọc từ bản cài 1.7.0 trên máy; các URL bên dưới là nguồn chính chủ để đối chiếu. README chính thức của egui, eframe và iced đã được tải và đọc thêm khi cập nhật hướng Rust. Không dùng số liệu benchmark quảng cáo làm kết quả cho ứng dụng này.

1. Tauri Architecture: `https://v2.tauri.app/concept/architecture/`
2. egui README, gồm immediate mode, rendering, repaint và scrollback: `https://github.com/emilk/egui`
3. PI RPC: `https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/rpc.md`
4. PI RPC Commands: `https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/rpc-commands.md`
5. PI RPC Extension UI: `https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/rpc-extension-ui.md`
6. PI Sessions and Context: `https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/sessions.md`
7. eframe README: `https://github.com/emilk/egui/tree/main/crates/eframe`
8. iced README: `https://github.com/iced-rs/iced`
9. PI Security: `https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/security.md`
