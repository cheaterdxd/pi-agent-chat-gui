# Kế hoạch ship từng chức năng — PI GUI

Ngày chốt: **2/12/2026**. Người dùng đồng ý triển khai tuần tự tám đề xuất sau khi đối chiếu repo pi-gui. Đây là các lát cắt bổ sung cho [kế hoạch tổng thể](IMPLEMENTATION_PLAN.md), giữ Rust/egui và PI RPC.

## Bổ sung sau kế hoạch tám chức năng

Người dùng tiếp tục yêu cầu build quản lý project/session đầy đủ hơn: rename/move session, confirmed GUI-only delete session/project và import hội thoại PI có sẵn. Bản bổ sung đã có source/checks/release, **sẵn sàng user review**, chưa nằm trong xác nhận F01–F08 phía dưới. Schema 3 giữ title lock và strict migrate schema 1/2; thao tác structural/import chỉ khi PI ngắt hoàn toàn. Xem [phạm vi, artifact, evidence, raw-log limitation và checklist mới](SESSION_MANAGEMENT.md). Response header và Settings refinement trước đó có trong build mới, vẫn cần review riêng.

**Lát cắt bổ sung — composer autocomplete (sẵn sàng review, chưa nghiệm thu):** `/` dùng PI `get_commands`; `@file` tìm theo session cwd và chỉ đọc nội dung khi bấm Send. 191 test/1 ignored, strict checks, locked release và native fixture review đã qua. Probe riêng installed PI 1.7.0 chạy offline/không session với agent-dir tạm và synthetic extension; `get_commands` metadata đúng, không prompt/model. End-to-end GUI với PI/resources của user và native IME/accessibility/DPI còn mở. Final hash/giới hạn ở [COMPOSER_AUTOCOMPLETE.md](COMPOSER_AUTOCOMPLETE.md) và receipt local.

**Lát cắt bổ sung — dán ảnh vào composer (sẵn sàng review, chưa nghiệm thu):** Ctrl+V/nút ảnh chuẩn bị PNG ở worker, thumbnail/remove, gửi actual `prompt.images` cho idle New task, hỗ trợ chỉ ảnh và giữ ảnh chưa được chấp nhận khi rejection/crash để retry thủ công. Ảnh draft chỉ ở RAM; schema vẫn 3. 207 test/1 ignored, fmt/strict Clippy/locked release/font check qua. Native launch/close qua nhưng LockApp chặn trước input/clipboard/capture; native clipboard và real-provider image acceptance còn mở. Xem [COMPOSER_IMAGES.md](COMPOSER_IMAGES.md) để biết giới hạn và final artifact.

## Cách bàn giao

- Mỗi chức năng có phạm vi, tiêu chí nghiệm thu, kiểm thử và checkpoint riêng. Trạng thái phân biệt: **chờ**, **đang làm**, **sẵn sàng review** và **đã nghiệm thu**.
- Hoàn tất mã nguồn, các kiểm tra liên quan và release artifact trước khi bàn giao checkpoint. Ghi rõ các bước native chưa thể kiểm tra; test egui/headless không thay thế kiểm tra Windows thật.
- Giữ một GUI trong native review. Kiểm tra tiến trình trước khi mở; không đóng cửa sổ có tác vụ đang chạy hoặc dùng bản build mới để ghi đè executable đang được mở.
- PI tiếp tục quản lý auth/config/catalog, queue và file hội thoại. GUI chỉ lưu dữ liệu của GUI. Khôi phục dữ liệu không tự gửi lại yêu cầu hay tiếp tục task.
- Mỗi thay đổi phải giữ LF framing, request ID, process generation, session transition barrier, bounded transport, `agent_settled`, clear queue trước abort và cleanup tiến trình thuộc GUI.
- Kiểm tra chung trước mỗi checkpoint: fmt, strict Clippy, bộ test offline và release build khóa dependencies. Bổ sung kiểm tra hành vi đúng với thay đổi; ghi checksum artifact và phạm vi native review.
- Ước lượng công sức không phải cam kết thời gian; hiệu năng chỉ được công bố sau khi đo. Không dùng số liệu build cũ làm bằng chứng cho build mới.

## Xác nhận chạy thử của người dùng

Người dùng xác nhận trong hội thoại: **“ổn hết rồi, thấy pass toàn bộ á”**, sau checklist 11 bước và hướng dẫn bổ sung cách mở Run & queue/Restore. Ghi nhận **F01–F08 đã hoàn tất và được nghiệm thu trong phạm vi checklist này**, bao gồm nhánh fallback F08 đã duyệt.

Phạm vi được người dùng báo pass: mở app và gõ tiếng Việt; một instance với draft; command palette; kết nối/model PI; read tool/Copy/Context; paused reading/resize/Jump; queue/Cancel/clear/recovery/Restore/Stop; search/pin/archive/chuyển session; lưu draft/metadata và mở lại disconnected/resume; light/dark, cửa sổ hẹp và khả năng sử dụng composer.

Đây là **kết quả chạy thử thủ công do người dùng báo cáo**, không phải lượt agent vừa chạy lại và không có log/screenshot bổ sung để xác minh độc lập. Bằng chứng tự động/native gắn checksum trước review được giữ nguyên. Không suy rộng sang delivery race có kiểm soát, full keyboard/focus/selection coverage, stress/performance, Narrator/AccessKit, nhiều mức DPI/GPU/máy, portable PI hoặc MSRV. Các checkbox kiểm tra chuyên sâu chưa được bao phủ vẫn giữ nguyên; per-item queue mutation vẫn hoãn do backend.

## Thứ tự ship

| ID | Chức năng | Giá trị chính | Phụ thuộc | Trạng thái |
| --- | --- | --- | --- | --- |
| F01 | Một instance trên Windows | Mở lại app đưa về cửa sổ hiện tại, tránh GUI/PI trùng | API Windows hiện có | **Đã nghiệm thu theo checklist** |
| F02 | Context meter cạnh composer | Thấy nhanh context/usage từ PI, mở chi tiết theo nhu cầu | `get_session_stats` đã có | **Đã nghiệm thu theo checklist** |
| F03 | Lưu draft và metadata GUI | Tiếp tục công việc qua lần đóng/mở app | Storage có version, worker và cơ chế ghi/phục hồi an toàn | **Đã nghiệm thu theo checklist** |
| F04 | Vị trí đọc và transcript dài | Giữ ngữ cảnh đọc, giảm công việc dựng hội thoại dài | ID ổn định, cache/đo layout, fixture dài | **Đã nghiệm thu theo checklist** |
| F05 | Tool timeline rõ thông tin | Nhìn nhanh file/lệnh/lỗi, copy kết quả cần thiết | Tool state hiện có | **Đã nghiệm thu theo checklist** |
| F06 | Command palette | Điều hướng nhanh, giảm thao tác chuột | App actions; dữ liệu session hiện có | **Đã nghiệm thu theo checklist** |
| F07 | Tìm, ghim, lưu trữ và trạng thái session | Dễ tìm lại công việc, sidebar gọn | F03 cho metadata bền vững | **Đã nghiệm thu theo checklist** |
| F08 | Queue theo khả năng RPC, phục hồi thủ công | Điều chỉnh có chủ đích khi backend thiếu per-item edit | Spike PI 1.7.0: không có item IDs/edit/delete | **Đã nghiệm thu theo checklist — fallback đã duyệt** |

**Checkpoint trước review người dùng — 3/12/2026 (lịch sử):** F01–F08 đã hoàn tất ở mức implementation/sẵn sàng review. F08 thực hiện nhánh backend chưa đủ: không giao per-item edit giả. 141 test/1 ignored, strict checks, hai final artifacts, 10 native persistence cases và 7 native demo keyboard/pointer/OCR cases qua; isolated idle-PI RPC probe riêng qua, không model/tool run. Các native/live/visual/accessibility acceptance gaps vẫn mở. Xem [QUEUE_RECOVERY.md](QUEUE_RECOVERY.md).

## F01 — Một instance trên Windows

**Chức năng:** một GUI cho mỗi người dùng trong phiên đăng nhập Windows. Mở lại từ cùng executable hoặc một bản build khác đều tìm cửa sổ đang chạy; khôi phục nếu thu nhỏ và yêu cầu đưa lên trước. Live và `--demo` cùng dùng khóa; mở lại không đổi chế độ, session hay gửi prompt vào cửa sổ cũ.

**Thiết kế:** khóa Windows có phạm vi người dùng, nhận diện đúng cửa sổ của primary, kiểm tra khóa trước khi tạo eframe/app/PI. Không cần server, file trạng thái, vòng poll khi idle hay tiến trình phụ. Thao tác chờ primary khởi tạo có giới hạn và chỉ nằm trên đường startup của lần mở thứ hai. Khóa được giải phóng khi thoát và phục hồi được sau crash. Windows quyết định quyền foreground.

**Tiêu chí:**

- [x] Mở lần đầu tạo được một primary; lần mở sau không tạo app/PI mới.
- [x] Khóa loại trừ chéo tiến trình; secondary chờ cửa sổ sẵn sàng với thời hạn rõ ràng.
- [x] Đóng/crash primary cho phép lần mở tiếp theo hoạt động; không có lock file tồn đọng.
- [x] Nhận diện đúng cửa sổ, không phụ thuộc chỉ vào title; test marker sai PID và title trùng.
- [x] Thử khóa chéo tiến trình và phục hồi sau crash bằng test offline.
- [x] Native: cùng/khác đường dẫn build, giữ PID/HWND, secondary live không tạo backend khi primary demo; khôi phục thu nhỏ/foreground và đóng/mở lại.
- [x] Ghi rõ giới hạn nền tảng và chuyển tiếp từ build cũ chưa có singleton.
- [ ] Review bổ sung với draft/session có nội dung và tác vụ live thật; native smoke F01 chưa bao phủ bài này.

**Checkpoint F01 (lịch sử):** `target/release/pi-harness-gui.exe`, **4.834.304 bytes**, **56 test**; fmt, strict Clippy, locked release và native smoke đã qua. Standard release và review release đã được thử chung. Bằng chứng, checksum và giới hạn ở [SINGLE_INSTANCE.md](SINGLE_INSTANCE.md). Baseline compact-icon trước đó là 48 test; hai đường dẫn release hiện đã được cập nhật sang [F05](TOOL_TIMELINE.md).

## F02 — Context meter cạnh composer

**Chức năng:** chỉ báo context ngắn gọn cạnh composer; tooltip/popup hiển thị token, context window và chi phí do PI báo. Mở thông tin chi tiết từ cùng vị trí. Không mở Run & queue mặc định.

**Lợi ích:** người dùng quan sát dung lượng hội thoại trong lúc soạn yêu cầu, dùng số liệu đã có thay vì thêm request nền liên tục.

**Tiêu chí:**

- [x] Dùng dữ liệu `get_session_stats.contextUsage`, tách tổng token/cost toàn session.
- [x] Phân biệt chưa kết nối/chưa có số liệu và context unknown sau compaction; không biến null thành 0 hoặc lộ snapshot của session/model trước.
- [x] Màu cảnh báo có nhãn/số; contrast được kiểm tra ở cả hai theme.
- [x] Test composer ở 860×620, 960×680, 1440×900; giữ Model/Send cao 32 pt, radius chung 8 pt, draft và chat geometry. Trigger caption cao 24 pt.
- [x] Test số liệu hợp lệ/thiếu/null/biên, stale response, model/session/compaction, bootstrap và không poll khi render; thêm Node fixture qua process thật.
- [ ] Native visual/keyboard review: cửa sổ mở được nhưng foreground guard chặn trước input/capture; đã đóng review process. Chưa có real-PI usage regression mới.

**Checkpoint F02 (lịch sử):** **68 test** qua, fmt/offline check/strict Clippy và hai locked release builds qua. Standard/review khi đó đều **4.874.752 bytes**, khác checksum; hai đường dẫn hiện dùng [F05](TOOL_TIMELINE.md). Bằng chứng và giới hạn ở [CONTEXT_METER.md](CONTEXT_METER.md); không coi test egui hoặc lịch sử live/F01 là nghiệm thu native F02.

## F03 — Lưu draft và metadata GUI

**Chức năng:** lưu projects, session index/path đã biết, GUI settings và draft riêng từng session. Debounce trong lúc gõ; flush trước đổi session và thoát. Khôi phục bản lưu gần nhất sau mở lại/crash; giữ thông báo lỗi đọc/ghi rõ ràng.

**Lợi ích:** tiếp tục công việc qua nhiều lần mở app, tránh viết lại prompt dài và tạo nền tảng cho ghim/lưu trữ session.

**Tiêu chí:**

- [x] Schema version 1, stable project/session IDs; `%LOCALAPPDATA%\PI-GUI\gui` và absolute `--gui-data-dir` được công khai. Draft/recovered/backup là plaintext, demo không đọc/ghi storage.
- [x] Một I/O worker, bounded latest-snapshot mailbox, revision/ACK guards, file lock, backup/temp/atomic replace và external-edit checks; lỗi giữ draft và bản commit trước.
- [x] Windows sharing denial/retry và concurrent readers; automated close-after-typing, delayed ACK, continuous-typing deadline và retry/keep-open/close-without-waiting đã qua.
- [x] Không lưu PI history/queue/usage/credentials/catalog/runtime state; restore all-or-nothing, disconnected và không replay; PI file thiếu không tạo conversation thay thế.
- [x] Automated process-crash/restart/recovery; native file-state smoke trên cả hai final artifacts giữ đúng cwd, IDs, Unicode draft/recovered/settings/reference; đủ bốn case, không PI/model, không GUI còn lại.
- [ ] Native visual/keyboard: kiểm tra nội dung composer, session switch, save/error/close UI và real-PI resume sau restart. Foreground guard chặn trước input/capture; chưa nghiệm thu IME/accessibility/DPI hoặc power-loss durability.

**Checkpoint F03 (lịch sử):** **94 test**, fmt, strict offline Clippy và hai locked release builds qua trên source cuối, mỗi artifact **5.040.640 bytes**. Native synthetic persistence smoke qua trên cả standard/review, checksum riêng; không có benchmark mới. Rust 1.100.1 đã được dùng; minimum khai báo 1.89 chưa được test riêng. Chi tiết restore/recovery, plaintext storage, checksum và giới hạn ở [GUI_PERSISTENCE.md](GUI_PERSISTENCE.md). F03 vẫn sẵn sàng review; hai đường dẫn release hiện dùng [F05](TOOL_TIMELINE.md).

## F04 — Vị trí đọc và transcript dài

**Chức năng:** intent Following/Reading, giữ anchor khi người dùng đọc phía trên; Jump to latest và vị trí riêng theo stable session ID trong lúc app mở. Resize/nội dung mới không tự bật lại Following. Không lưu reading state/message IDs qua restart. F04b bỏ clone toàn bộ messages, cache chiều cao hữu hạn và giữ native widgets trong vùng thấy/overscan.

**Lợi ích:** đọc lại nội dung trong lúc agent streaming và giảm chi phí UI khi lịch sử lớn.

**Tiêu chí:**

- [x] Checkpoint F04a: runtime Following/Reading, bounded anchors, stable message/tool/session identity, Jump và session restoration; automated selection/copy/focus/geometry checks qua.
- [x] F04a: 12 test mới, tổng 106; fmt/offline check/strict Clippy, hai locked release builds và bốn case native persistence regression trên mỗi artifact qua.
- [ ] F04a native acceptance: Home/paused-reading OCR đã qua ở 860×620; session return bị foreground guard chặn sau partial input/capture. Các click return trước chưa xác nhận được. Hoàn tất Jump/phím, wheel/selection/reflow/tool growth, session return và hai theme; chưa có direct visual/IME/accessibility/DPI hoặc real-PI regression.
- [x] Checkpoint F04b: fixture 10.000 variable-height messages, 64 collapsed tools/18,24 MB output; active-session cache tối đa 16.384 metadata entries, không text/galleys/disk.
- [x] Đo CPU/working set/frame wall time headless release trước/sau cùng fixture, ba fresh processes mỗi bản; ghi hardware, P50/P95/max và cold/reflow limits. Không phải native GPU/startup/input latency.
- [x] Offline JSONL burst 512 delta/64 tool giữ đủ lifecycle, authoritative end và composer text events; long-history idle không tự tạo repaint loop.
- [ ] Native continuous-stream/input-latency/selection/keyboard/visual acceptance và ngân sách cold/reflow: hiện cold/reflow còn khoảng 0,6 s, warm có spike 123–152 ms. Functional fixture không thay bài native này.

**Checkpoint F04a (lịch sử):** **106 test**, standard/review đều **5.060.096 bytes**, khác checksum; hai artifact đã qua native synthetic persistence regression, không PI/model hoặc GUI còn lại. Native reading evidence chỉ một phần; chưa nghiệm thu đầy đủ. Không thêm dependency/font/worker/timer hoặc benchmark mới; vẫn clone/layout toàn transcript. Chi tiết implementation, hashes và evidence ở [TRANSCRIPT_READING.md](TRANSCRIPT_READING.md).

**Checkpoint F04b (lịch sử):** **113 test qua, 1 benchmark ignored**, fmt/check/strict offline Clippy và hai locked release builds qua. Hai artifact khi đó **5.070.336 bytes** đều qua bốn case native synthetic persistence, không PI/model hoặc GUI còn lại. Frame P50 headless median ba runs **57,196 → 3,6093 ms**, streaming P95 **60,4946 → 4,3765 ms**; báo cáo giữ cả worst-frame regression và cold/reflow limits. Vẫn duyệt/hash toàn history, chưa indexed virtualization hoặc native performance acceptance. Chi tiết/checksums ở [TRANSCRIPT_PERFORMANCE.md](TRANSCRIPT_PERFORMANCE.md), hardware/method/results ở [PERFORMANCE.md](PERFORMANCE.md). F05 nay cũng đã [sẵn sàng review](TOOL_TIMELINE.md); F01–F05 chưa chuyển sang đã nghiệm thu.

## F05 — Tool timeline rõ thông tin

**Chức năng:** tóm tắt tool/file hoặc lệnh/trạng thái/thời gian trên một hàng; mở input/output theo nhu cầu; Copy từng kết quả; lỗi dễ thấy khi thu gọn.

**Lợi ích:** hiểu agent đang làm gì và tìm kết quả cần xem với ít thao tác hơn.

**Tiêu chí:**

- [x] Tận dụng timeline thu gọn hiện có, stable session/tool ID và data PI; demo dùng cùng renderer, ghi rõ mô phỏng.
- [x] Output dài không clone/layout để vẽ hàng đóng; summary hữu hạn tạo lúc ingestion.
- [x] Copy đúng nguyên text hiện tại; Unicode/file/lệnh dài, error/missing/non-text/empty result rõ; missing duration khác 0, không ước lượng.
- [x] Offline JSONL live/history reload, light/dark, pointer/Enter/Space/Copy/focus và cửa sổ hẹp qua headless tests; history thiếu result không thành Running ở lượt mới.
- [ ] Native tool disclosure/Copy/selection/clipping/contrast/hai theme và real-PI resume/stop/error: review attempt bị LockApp foreground guard chặn trước input/capture; clipboard không truy cập được và không bị đổi.

**Checkpoint F05 — 3/12/2026:** **124 test qua, 1 benchmark ignored**, fmt/check/strict offline Clippy và hai locked release builds qua. Hai artifact **5.095.424 bytes** đều qua bốn native synthetic persistence cases theo hash riêng; không PI/model hoặc GUI còn lại. Bảo toàn F04b binaries/benchmark evidence; không benchmark mới hoặc native UI acceptance. Schema vẫn 1, restore disconnected; không dependency/font/worker/timer mới. Chi tiết/checksums/gaps ở [TOOL_TIMELINE.md](TOOL_TIMELINE.md). Tiếp theo **F06 — command palette**; chưa Git commit/public release.

## F06 — Command palette

**Chức năng:** Ctrl+K tìm/chuyển session/project, tạo session và mở Settings/model picker; truy vấn trống hiển thị recent và các action thường dùng.

**Lợi ích:** điều hướng nhanh khi nhiều công việc mà không tăng số nút thường trực.

**Tiêu chí:**

- [x] Dùng chung app actions và model picker hiện tại, không tạo nguồn trạng thái cấu hình thứ hai.
- [x] Điều hướng bằng phím, Enter/Escape, focus và tìm không phân biệt hoa thường; không gửi nhầm prompt — headless tests qua.
- [x] Không quét file dự án trên mỗi lần gõ. PI slash commands từ `get_commands` là nhóm riêng nếu bổ sung sau.
- [x] Test chọn đúng mục khi filter/reorder, empty result và phiên chuyển bị từ chối trong lúc chạy.
- [ ] Native keyboard/visual/IME/accessibility: foreground guard chặn trước input/capture.

**Checkpoint F06 — 3/12/2026:** 130 test qua/1 ignored; strict checks, hai release artifacts **5.128.704 bytes** và tám native persistence cases qua. F05 binaries/manifest đã archive. Native review bị foreground `Idle` chặn trước resize/input/capture; clipboard không truy cập, zero GUI sau close. Schema 1, không dependency/font/worker/timer/benchmark mới; chưa acceptance/Git commit/public release. Chi tiết/checksums ở [COMMAND_PALETTE.md](COMMAND_PALETTE.md). Tiếp theo F07.

## F07 — Quản lý session

**Chức năng:** tìm session, ghim, lưu trữ và trạng thái running/error/unseen. Lưu trữ là metadata GUI; vẫn tìm/mở lại được hội thoại PI.

**Lợi ích:** sidebar gọn và tìm lại công việc đúng ngữ cảnh qua nhiều lần mở app.

**Tiêu chí:**

- [x] Dựa trên F03 và nhóm project đã có; không xóa/sửa trực tiếp hội thoại PI.
- [x] Pin/archive/search giữ đúng ID sau reorder/restart; session file mất có thông báo phục hồi.
- [x] Trạng thái từ lifecycle thật, không hàm ý chạy nhiều agent đồng thời.
- [x] Chuyển session tiếp tục giữ generation/barrier và không trộn draft/event.

**Checkpoint F07 — 3/12/2026:** 136 test/1 ignored, strict checks, hai artifacts 5.163.008 bytes và mười native persistence cases qua. Schema 2 migrate strict từ schema 1, giữ backup gốc; pin/archive persist, unseen/error/query runtime. Native visual/keyboard chưa thực hiện cho F07, không benchmark/PI/model mới. Chi tiết/checksums ở [SESSION_MANAGEMENT.md](SESSION_MANAGEMENT.md); tiếp tục F08.

## F08 — Sửa tin trong queue

**Chức năng mong muốn:** chọn tin còn chờ để sửa trong composer, hủy sửa, xóa hoặc chuyển sang steer khi phù hợp.

**Lợi ích:** điều chỉnh yêu cầu chưa xử lý mà vẫn hiểu rõ thứ tự thực hiện.

**Tiêu chí:**

- [x] Spike trước: xác nhận bản PI/RPC hỗ trợ gì, cách định danh tin và thời điểm tin được lấy khỏi queue. PI 1.7.0 không có item IDs/edit/delete; idle RPC probe thực thi, delivery timing đọc source, chưa chạy model delivery race.
- [x] Không giả định API SDK của repo tham khảo tồn tại trong RPC. Không dùng clear/requeue để âm thầm giả lập sửa từng tin.
- [ ] **Chưa áp dụng do backend thiếu capability:** khi đủ backend, edit/cancel/delete không làm mất draft mới, không lặp tin, giữ mode/thứ tự, xử lý race với `agent_settled` và Stop. Không đánh dấu per-item mutation đã triển khai; dùng nhánh fallback bên dưới.
- [x] Nếu backend chưa đủ: ghi giới hạn cụ thể và bàn giao phương án phục hồi thủ công có chủ đích; UI chỉ hiện thao tác thực sự hỗ trợ. Hai lane giữ duplicates/order/text; confirm clear-both, recover chỉ text trả về, Restore nối draft và không tự gửi. ACK cũ không xóa snapshot mới, manual clear rejection không disconnect.

**Checkpoint F08 — 3/12/2026:** 141 test/1 ignored, strict checks, hai artifacts 5.165.568 bytes và mười native persistence cases qua. Real installed-PI idle RPC probe xác nhận 33 command types, pending 3→0, unsupported edit/delete, không model/tool run. Bảy native demo keyboard/pointer/OCR regression cases qua trên final F08 hash; không clipboard/PI/model hoặc GUI còn lại. Chưa native live-queue/visual/IME/accessibility acceptance, không benchmark mới. Chi tiết/checksums ở [QUEUE_RECOVERY.md](QUEUE_RECOVERY.md). F07 đã archive; không Git commit/public release.

## Nhật ký checkpoint

- **3/12/2026 — F08 sẵn sàng review:** capability spike và fallback whole-queue/manual recovery hoàn tất; 141 test/1 ignored, strict checks/two builds, 10 persistence và 7 native demo cases qua. Real idle-PI RPC được ghi riêng với không model/tool run. F01–F08 đã có checkpoint; không tự chuyển thành full acceptance. Không per-item edit giả, không replay, không benchmark/public release mới.

- **3/12/2026 — F06 sẵn sàng review:** Ctrl+K, metadata search, stable selection/recent, actions/picker dùng chung. 130 test/1 ignored, strict checks, hai release artifacts 5.128.704 bytes và tám native persistence cases qua. Native guard chặn trước input/capture; không PI/model/clipboard/remaining GUI. F05 archived, không benchmark mới; tiếp tục F07–F08 theo yêu cầu hoàn tất kế hoạch.

- **2/12/2026 — bắt đầu:** chốt tám chức năng và tiêu chí; triển khai F01 trước.
- **2/12/2026 — F01 sẵn sàng review:** code, 56 test, strict checks, hai release artifact và native smoke đã qua. Giữ version alpha 0.3.0. Còn review draft/task live theo phạm vi ghi ở báo cáo. Tại checkpoint này F02 chưa triển khai.
- **2/12/2026 — F02 sẵn sàng review:** context meter/popup/inspector, snapshot typed và lifecycle guards; 68 test, strict checks và hai release artifact đã qua. Native cửa sổ mở/đóng được nhưng foreground guard chặn visual/keyboard review; chưa có model call mới. Giữ version alpha 0.3.0; tại checkpoint này tiếp theo là F03.
- **2/12/2026 — F03 sẵn sàng review:** storage version 1, stable IDs, worker/ACK guards và restore disconnected; 94 test, fmt/strict offline Clippy và cả hai locked release builds qua trên source cuối. Hai artifact 5.040.640 bytes đều qua bốn case native synthetic persistence smoke; no PI/model, 0 GUI sau cleanup. Smoke chờ native message loop trước close; patch production chẩn đoán đã bị loại bỏ. Native visual/keyboard tiếp tục bị foreground guard chặn trước input/capture. Đã đồng bộ tài liệu; giữ alpha 0.3.0, chưa Git commit/public release. Tại checkpoint này tiếp theo F04a; F01/F02/F03 chưa được chuyển sang đã nghiệm thu.
- **2/12/2026 — F04a sẵn sàng review:** runtime Following/Reading, bounded per-session anchors, stable message/tool identity và Jump; 106 test, fmt/offline check/strict Clippy và hai locked offline release builds qua. Hai artifact 5.060.096 bytes đều qua bốn case native synthetic persistence regression. Native demo Home/paused-reading được OCR xác nhận; bước return session cuối bị foreground guard chặn sau partial input/capture, các click return trước chưa xác nhận. Không bypass hoặc sửa production cho harness; 0 GUI sau cleanup, không PI/model. Tại F04a, F04b/benchmark chưa bắt đầu; F01–F04a chưa được chuyển sang đã nghiệm thu. Giữ alpha 0.3.0, chưa Git commit/public release.
- **2/12/2026 UTC (3/12 UTC+07) — F04b sẵn sàng review:** bỏ full-history clone, bounded measured-height culling và regression 10.000 messages/64 tools. 113 test qua, một ignored benchmark, strict checks và hai release artifacts 5.070.336 bytes qua; cả hai native persistence smokes khớp hash mới, không PI/model/GUI còn lại. Ba headless release runs mỗi bản ghi CPU/wall/working set; warm/stream cải thiện nhưng cold/reflow và warm maximum spikes vẫn còn, không công bố native latency/GPU acceptance. F04a binaries được archive và evidence giữ riêng. Native transcript review chưa được gia hạn cho F04b. Giữ alpha 0.3.0, schema 1; chưa Git commit/public release hoặc full acceptance. Tại F04b, bước kế tiếp là F05.
- **3/12/2026 — F05 sẵn sàng review:** compact tool/file-command/status/PI-duration, Copy chính xác từng output và active-vs-history state. 124 test/1 ignored, strict checks, hai release artifacts 5.095.424 bytes và tám native persistence cases qua; no PI/model/remaining GUI. Guard chặn native UI trước input/capture vì LockApp; clipboard unavailable/untouched, không có native Copy/visual pass. F04b artifacts/benchmarks được giữ nguyên; không performance claim mới. Schema 1, alpha 0.3.0, chưa full acceptance/Git commit/public release. Tiếp theo F06.
