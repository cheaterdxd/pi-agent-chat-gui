# Kế hoạch triển khai PI GUI

**Plan multi-project mới — chưa triển khai:** [A tiếp tục chạy khi chuyển sang B](MULTI_PROJECT_IMPLEMENTATION_PLAN.md) cụ thể hóa discovery thành runtime ownership theo stable session ID, giới hạn hai kết nối đề xuất, navigation/control isolation, shutdown/persistence barriers và các mốc MP0–MP7. Đây là kế hoạch tiếp theo, không phải khả năng concurrent runs đã có của các checkpoint bên dưới.

**Lát cắt composer autocomplete — sẵn sàng user review, chưa nghiệm thu:** `/` command discovery và `@file` session-cwd search đã qua 191 test/1 ignored, strict offline Clippy, fmt, font check và locked release build. Native review trên fake PI, với 1280×800 và 1024×720 ở light/dark, chứng minh suggestion bằng bàn phím/chuột chỉ sửa draft, chọn file gửi context cho fixture và remove reference. Một probe riêng PI 1.7.0 dùng `--offline --no-session`, agent dir tạm cô lập, một synthetic extension và đúng một `get_commands`; metadata tên/mô tả/source đúng, không prompt/model. Final build: 5.478.912 bytes, SHA-256 `dd8955a85bda1267a0e2133f9ecaf0581c480be6cb69762b06fb157144692217`. End-to-end GUI với resources của user, file-context đến PI thật, IME/accessibility/high-DPI, exhaustive popup/focus, filesystem race và user acceptance còn mở. Xem [Composer autocomplete](COMPOSER_AUTOCOMPLETE.md) và receipt local trong `.local/`.

**Bản bổ sung mới nhất sau F08 — sẵn sàng user review:** theo yêu cầu tiếp theo, đã build rename/move session, confirmed GUI-only delete project/session và explicit bounded discovery/import hội thoại PI. Cần PI ngắt hoàn toàn; move/import giữ cwd gốc, không auto Connect/run; title lock persist qua schema 3 với strict migration 1/2. Fmt/strict offline locked Clippy, **164 test pass/1 ignored**, standard release **5.308.928 bytes**, sáu native synthetic persistence và ba native demo rename/move-Cancel/delete-Cancel pointer/keyboard/OCR cases qua. Header/Settings refinements được giữ trong build; chưa có nghiệm thu user cho các bổ sung này. Chi tiết, checksum, review checklist và thiếu sót raw-log F07 được ghi ở [SESSION_MANAGEMENT.md](SESSION_MANAGEMENT.md). Không real-PI import/resume hoặc performance/native visual/IME/accessibility/DPI acceptance mới.

**Lát cắt bổ sung — composer autocomplete:** user approved DoD sau F08/management refinement. `/` sử dụng PI `get_commands`; `@file` tìm theo session cwd và chỉ đọc file khi explicit Send. Bounded offline tests và native review dùng fixture/fake PI, không model. Implementation, safety limits, receipt và acceptance gaps: [COMPOSER_AUTOCOMPLETE.md](COMPOSER_AUTOCOMPLETE.md). **Sẵn sàng user review; chưa nghiệm thu.**

**Hiện tại — plan bổ sung F01–F08 đã hoàn tất, nghiệm thu theo checklist người dùng:** người dùng báo pass toàn bộ 11 bước chạy thử, sau khi được chỉ rõ vị trí Run & queue/Restore. Ghi nhận review thủ công trong phạm vi các bước đó, gồm fallback F08 đã duyệt; xem xác nhận gốc và phạm vi ở [FEATURE_SHIP_PLAN.md](FEATURE_SHIP_PLAN.md). Không coi đây là lượt agent tự chạy lại hoặc bằng chứng mới gắn checksum. Các kiểm tra chuyên sâu về controlled delivery races, full keyboard/focus/selection, stress/performance, Narrator/AccessKit/DPI/platform, portable PI/MSRV vẫn nằm ngoài checklist. Per-item queue IDs/edit/delete vẫn hoãn theo capability PI. Không có thay đổi mã nguồn/build, benchmark, Git commit hoặc public release từ lượt xác nhận này.

**Checkpoint kỹ thuật F08 trước review người dùng:** [queue capability/manual recovery](QUEUE_RECOVERY.md), 141 tests/1 ignored, strict checks/two builds 5.165.568 bytes, mười native persistence và bảy native demo keyboard/pointer/OCR cases qua. Real installed-PI 1.7.0 idle RPC probe riêng qua, không model/tool run. Bằng chứng và manifest archive của checkpoint giữ nguyên.

Trạng thái ngày **1/12/2026**: **live RPC alpha 0.3.0** đã kết nối PI 1.7.0 cài trên máy, gọi model/tool thật, kiểm tra queue/Stop/recovery và chuyển/resume session. Đây là lát cắt đã chạy được của M1–M2; chưa nghiệm thu toàn bộ M0/M1/M2. Xem `LIVE_TEST_REPORT.md`.

## Lát cắt ship bổ sung — 3/12/2026

Người dùng yêu cầu bắt đầu plan và ship từng chức năng trong tám đề xuất. Thứ tự, phạm vi và tiêu chí từng lát cắt được theo dõi ở [FEATURE_SHIP_PLAN.md](FEATURE_SHIP_PLAN.md), bổ sung cho các mốc M0–M6 phía dưới.

**Checkpoint F08 trước review người dùng — queue sẵn sàng review:** PI 1.7.0 báo hai string lanes, whole-queue clear, không item IDs/per-item mutation. Giao diện lane-aware + confirm clear + explicit Restore nối draft; giữ duplicates/order/text, không clear/requeue giả edit, ACK cũ không xóa snapshot mới, manual clear rejection không disconnect. 141 test/1 ignored, strict checks, hai releases và 10 native file-state cases qua. Final artifact có 7 native demo palette/session cases qua; chưa native live-queue/visual acceptance. Real idle-PI RPC probe và source timing review không phải model delivery-race test. Xem [QUEUE_RECOVERY.md](QUEUE_RECOVERY.md).

**F07 — session management sẵn sàng review (đã archive):** stable-ID search/pin/archive/status, schema 2 và strict schema-1 migration giữ backup gốc; 136 test/1 ignored, strict checks/two builds và 10 persistence cases qua ở checkpoint đó. Native demo organization vừa được regression trên final F08 artifact, không hồi tố nghiệm thu F07. Xem [SESSION_MANAGEMENT.md](SESSION_MANAGEMENT.md).

**Checkpoint F06 lịch sử — command palette sẵn sàng review:** Ctrl+K, stable-ID search/recent và actions/model picker dùng chung; Enter/Escape/focus có headless regressions. **130 test qua, 1 ignored**, strict checks và hai locked release builds **5.128.704 bytes** qua; cả hai hash qua bốn native synthetic persistence cases. Native review bị foreground Idle chặn trước resize/input/capture, clipboard untouched và zero GUI sau close. F05 artifacts đã archive, không benchmark mới, schema 1. Xem [COMMAND_PALETTE.md](COMMAND_PALETTE.md). Tại F06, bước tiếp theo là F07 rồi F08; người dùng đã yêu cầu hoàn tất kế hoạch, không có gate xin phép lại từng checkpoint.

**Checkpoint F05 lịch sử — tool timeline đã sẵn sàng review:** hàng đóng hiện tool/file-command/status/PI duration và Copy; input/output theo nhu cầu, missing/non-text/empty result có lời giải thích. Active execution tách khỏi unfinished history; không lấy global Busy làm Running, không invent duration. **124 test qua, 1 benchmark ignored**, fmt/check/strict offline Clippy và hai locked release builds qua; standard/review đều **5.095.424 bytes**, từng hash qua bốn native synthetic persistence cases. Native UI bị LockApp foreground guard chặn trước resize/input/capture; clipboard unavailable/untouched, 0 GUI sau cleanup, chưa native Copy/visual pass. F04b binaries/benchmarks được giữ nguyên; không benchmark mới. Không dependency/font/worker/timer mới, schema vẫn 1, restore disconnected. Chi tiết/checksums ở [TOOL_TIMELINE.md](TOOL_TIMELINE.md). Tiếp theo **F06 — command palette**.

**Checkpoint F04b lịch sử — transcript dài/cache đã sẵn sàng review:** bỏ whole-history clone, bounded active-session measured-height cache/culling, giữ runtime Following/Reading/anchors/Jump và selectable/copy/scoped keys của [F04a](TRANSCRIPT_READING.md). **113 test qua, 1 benchmark ignored**, fmt/check/strict offline Clippy và hai locked release builds qua; standard/review tại F04b đều **5.070.336 bytes**, khác checksum và đều qua bốn case native synthetic persistence regression. Ba headless release runs mỗi bản với 10.000 messages/64 collapsed tools đo median frame P50 **57,196 → 3,6093 ms**; cold/reflow còn khoảng 0,6 s và warm maximum spike 123–152 ms được giữ trong báo cáo. Vẫn duyệt/hash history, chưa indexed virtualization hoặc native latency/GPU acceptance. Không PI/model thật, dependency/font/worker/timer mới; schema vẫn version 1, restore disconnected. Native Home/OCR và foreground-blocked return của F04a thuộc binary cũ; chưa native transcript review mới cho F04b, các acceptance gaps vẫn mở. Chi tiết/checksums ở [TRANSCRIPT_PERFORMANCE.md](TRANSCRIPT_PERFORMANCE.md), hardware/method/results ở [PERFORMANCE.md](PERFORMANCE.md), plaintext/restore ở [GUI_PERSISTENCE.md](GUI_PERSISTENCE.md). Rust 1.100.1 đã dùng; minimum khai báo 1.89 chưa test riêng. Tại F04b, bước kế tiếp là F05.

**Checkpoint F02 lịch sử — context meter sẵn sàng review:** checkpoint lịch sử có snapshot context/token/cost typed, popup/inspector và guards cho model/session/compaction; **68 test**, fmt/offline check/strict Clippy và hai locked release builds đã qua, mỗi artifact khi đó **4.874.752 bytes**. Native visual/keyboard review bị foreground guard chặn; chưa có real-PI regression mới. Chi tiết/checksum lịch sử ở [CONTEXT_METER.md](CONTEXT_METER.md).

**Checkpoint F01 lịch sử — một instance trên Windows sẵn sàng review:** checkpoint trước có 56 test và native smoke cùng/khác executable path đã qua; artifact khi đó là **4.834.304 bytes**. Chi tiết và review draft/task live còn mở ở [SINGLE_INSTANCE.md](SINGLE_INSTANCE.md). Không lấy checkpoint F01 hoặc test egui F02 thay cho nghiệm thu toàn bộ frontend, real-PI regression mới hoặc portable.

Các số liệu artifact và kết quả P0/live bên dưới là checkpoint lịch sử của phần tương ứng.

## Cập nhật sau review và kiểm thử thật

P0 UI preview 0.2 và lượt làm rõ panel đã được bàn giao. Sau đó người dùng yêu cầu **“tiếp tục vào bước kết nối và test thử bằng tương tác thật”**, cho phép triển khai/kiểm thử live RPC. Chế độ mặc định hiện là live với nút Connect rõ ràng; `--demo` giữ preview mô phỏng, không gọi PI. Yêu cầu tiếp tục không thay thế nghiệm thu đầy đủ frontend, accessibility hoặc portable.

Các thay đổi bắt buộc từ review:

- M0 kiểm chứng sớm transcript dài, Markdown, chọn/copy, streaming và chiều cao message thay đổi; M2 có virtualization/cache cơ bản, M5 chỉ tối ưu tiếp.
- M1 gắn `process_generation` cho event nội bộ, serialize chuyển session/restart và chỉ đổi phiên sau xác nhận thành công + nạp state; test cancellation/event tới trễ.
- M1 quyết định ownership cây tiến trình Windows, đánh giá Job Object với launcher shell/PI/MCP; không hỗ trợ detach/chạy nền khi đóng GUI trong bản đầu.
- M1 chốt quota record/RAM/spool, xử lý đĩa đầy và spool lỗi; không âm thầm mất lifecycle hoặc tiếp tục UI ở trạng thái sai.
- M1 có kiểm tra clean build/fmt/clippy/test tự động; native smoke và real-model test là các bài riêng.
- M4 đọc lại config trước ghi, phát hiện xung đột và thay file an toàn; version hóa config GUI; log/spool có retention và thao tác xóa rõ ràng.
- M4 chia hai phần: khám phá/gọi tài nguyên trước; cài/gỡ/sửa cấu hình sau.
- M0 chốt máy đo, fixture có kích thước cụ thể và ngân sách RAM/latency sau baseline. Bản PI nền tảng là bản được kiểm thử thực tế; chỉ chốt portable compatibility khi có artifact PI thật.
Cơ sở: `GUI_PROPOSAL.md` và phạm vi đã được người dùng xác nhận.

## Tiến độ thực tế — P0

- [x] Khởi tạo Git, `.gitignore`, `AGENTS.md` và tài liệu hướng dẫn agent.
- [x] Tinh chỉnh plan theo 6 điểm review và thêm cổng duyệt UI trước RPC.
- [x] Cài Rust/tooling cần thiết, tạo Cargo app egui/eframe và build native release.
- [x] UI mô phỏng: sessions, composer, tool details, follow-up queue, settings, light/dark; không gọi PI.
- [x] Fmt/clippy đạt, 17 unit test đạt; mở executable và kiểm tra screenshot native của preview 0.2.
- [x] Kiểm chứng glyph tiếng Việt và paste/gửi nội dung bằng Ctrl+Enter; chưa kiểm thử IME thực tế.
- [x] Preview 0.2: project chứa nhiều sessions; tạo/sửa project defaults, nhớ session đang xem theo project.
- [x] Settings tách Model providers và Agent profiles (harness profiles); Session setup chứa profile/provider/model/thinking và View details chỉ đọc.
- [x] Làm rõ nhãn vùng: PI GUI, Projects, Sessions, Conversation, Message agent, Run & queue, App settings; queue có cửa sổ riêng khi màn hình hẹp. Xem `UI_DESIGN.md`.
- [x] Profile snapshot riêng theo session; sửa template không đổi session cũ, re-apply chỉ khi idle.
- [x] Người dùng yêu cầu tiếp tục kết nối và test thật sau lượt review/làm rõ giao diện.
- [ ] Nghiệm thu đầy đủ frontend, actual IME, accessibility và DPI.
- [ ] Hoàn thành các spike M0: transcript dài, budget RAM/latency, renderer/hardware và executable PI thật.

Artifact tại checkpoint live ngày 1/12: `target/release/pi-harness-gui.exe`, **0.3.0**, **4,354,048 bytes**, khoảng **4.15 MiB**. Live PI đã được kiểm thử; PI lưu hội thoại, nhưng GUI chưa lưu index/projects/settings/drafts qua lần mở app. Portable chưa được xác nhận. Xem `LIVE_TEST_REPORT.md`, `PERFORMANCE.md` và `COMPATIBILITY.md`.

Preview 0.2 là checkpoint lịch sử: 4,065,792 bytes, khoảng 3.88 MiB; ảnh `screenshots/layout-clarity-*.png`. Mặc định hiện không còn là preview.

### Lát cắt live 0.3 đã kiểm chứng

- [x] Launcher/JSONL worker, request IDs, generation barrier và Windows Job Object cho tiến trình thuộc GUI.
- [x] PI npm 1.7.0 and a configured provider/model were used in the original smoke test; that does not verify generation for other model entries.
- [x] Gửi task tiếng Việt bằng native composer; tool `read` đọc Cargo.toml thật; trả đúng package/version/dependencies và câu kiểm tra.
- [x] Session mới và resume; khôi phục transcript, tool arguments/results và stats.
- [x] Follow-up thật, clear queue trước abort; JSONL xác nhận `aborted`, marker follow-up không chạy. Restore thủ công khớp 86 ký tự, không tự gửi lại.
- [x] Run & queue trên cửa sổ 960×680, disconnect/reconnect; đóng GUI dọn PI thuộc app mà các Node khác vẫn chạy.
- [x] Fmt/strict Clippy, **36 tests**, release build và native smoke trên build cuối. Bộ test offline dùng Node fixture, không gọi model.
- [x] Bản bổ sung sau F08: explicit bounded session discovery/import references, rename/move/confirmed GUI deletion; schema-3 title lock/migration, strict checks/build và synthetic regressions hoàn tất, sẵn sàng user review.
- [ ] Nghiệm thu real-PI import/resume, transcript dài/indexed virtualization, spool và stress timeout/backpressure; chưa phải nghiệm thu đầy đủ M1–M2. GUI-owned draft/metadata persistence có checkpoint riêng; chưa nghiệm thu toàn bộ native UI/real-PI resume sau restart.

Profile/provider forms trong demo chưa áp dụng cho PI thật. Live dùng auth/config/model catalog của PI; read-only tools và bỏ qua project resources không phải OS sandbox.

### Phân cấp cấu hình đã chốt

- **Providers (Settings, dùng chung):** nguồn model, endpoint, cách xác thực và catalog model. Preview chỉ lưu tên biến môi trường, không đọc/ghi secret hoặc thử kết nối.
- **Harness profiles (Settings, template dùng lại):** model/thinking mặc định, tools, skills/prompts, extensions, MCP, instructions và context policy. Cài resource khác với bật resource trong profile; bật tool không phải sandbox.
- **Project:** folder và harness mặc định cho session mới; chứa nhiều sessions. Đổi folder/default không sửa session đã tạo.
- **Session:** bản chụp cấu hình harness cộng model/thinking override riêng, hội thoại/draft/queue riêng. Re-apply profile là thao tác rõ ràng khi idle; không tự ghi đè cấu hình của session mở lại từ PI.
- **Chat UI:** chỉ chọn profile/model/thinking và xem snapshot chỉ đọc; không có quản lý resource trong inspector. Inspector chỉ chứa run/context/queue.
- **Live 0.3:** PI là nguồn trạng thái có hiệu lực; GUI dùng catalog/model/thinking và session stats từ RPC. Các template/provider form demo chưa được áp dụng, không chứng minh backend enforce profile. Adapter cấu hình đầy đủ về sau vẫn phải chỉ rõ trường đổi được qua RPC, trường cần restart/new session và trường không hỗ trợ.
- Metadata project/profile/snapshot thuộc GUI, không ghi lại vào file session PI trực tiếp. Provider config/auth dùng luồng PI đã kiểm chứng; credential không được sao chép vào snapshot.

## 1. Phạm vi đã chốt

- Ứng dụng desktop Windows x64, viết bằng Rust; GUI dùng egui/eframe.
- Người dùng đã có PI trong máy hoặc cung cấp một bản `pi.exe` portable.
- Giao tiếp với PI bằng RPC/JSONL qua stdin/stdout.
- Sản phẩm là giao diện điều khiển agent harness: giao việc, theo dõi tools, điều hướng tác vụ, sessions và cấu hình hệ sinh thái PI.
- Không triển khai editor/IDE, cây file phục vụ chỉnh sửa mã nguồn, trình quản lý Git hoặc terminal nhúng.
- GUI không đóng gói lại PI/Node.js. Runtime của bản PI được chọn do người dùng cung cấp.
- Một agent chạy đồng thời trong bản đầu; lưu và chuyển được nhiều phiên. Điều phối nhiều agent là phạm vi mở rộng.

## 2. Nguyên tắc thực hiện

1. Có vòng giao việc thật chạy được sớm, sau đó mới mở rộng màn hình quản lý.
2. PI là nguồn dữ liệu chính cho trạng thái agent và sessions. GUI giữ cấu hình, bản nháp và cache có thể tái tạo.
3. UI thread chỉ xử lý tương tác và hiển thị. I/O tiến trình, đọc file và parse dữ liệu lớn nằm ở worker.
4. Tách protocol khỏi UI để kiểm thử vòng đời agent và lỗi tiến trình mà không cần gọi model.
5. Dùng một Cargo crate ban đầu; chia module theo trách nhiệm. Chỉ tách crate hoặc thêm async runtime khi có nhu cầu thực tế.
6. Kiểm chứng executable PI thực tế; không giả định mọi phiên bản hỗ trợ cùng command/event.
7. Mọi số liệu dung lượng, RAM và tốc độ phải lấy từ release build; chưa có kết quả đo ở thời điểm lập kế hoạch.

## 3. Kiến trúc và cấu trúc dự kiến

```text
GUI Rust / egui + eframe
  App state + các panel + composer + dialog
                    ↕ command/event nội bộ
Worker và adapter PI
  Launcher → Child process → JSONL transport → RPC client
                    ↕ stdin/stdout
PI đã cài hoặc pi.exe portable
```

Cấu trúc dự kiến, sẽ tạo khi bắt đầu triển khai:

```text
Cargo.toml
Cargo.lock
src/
  main.rs
  app.rs
  domain/       # trạng thái app, session, tác vụ, queue
  pi/           # locator, launcher, transport, RPC types/client
  ui/           # transcript, composer, timeline, sessions, settings, dialogs
  storage/      # settings, drafts, session metadata/cache
  diagnostics/  # log và số liệu có giới hạn dung lượng
tests/
  fixtures/     # RPC records và session samples
  support/      # fake PI để mô phỏng tiến trình trong integration tests
  rpc_process.rs
docs/
  GUI_PROPOSAL.md
  IMPLEMENTATION_PLAN.md
  COMPATIBILITY.md
  PERFORMANCE.md
```

Phụ thuộc ban đầu dự kiến: egui/eframe, serde và serde_json. Dùng thread/channel của thư viện chuẩn cho bridge đầu tiên. Dialog, Markdown và thư viện nền tảng Windows chỉ thêm khi cần. Phiên bản cụ thể và feature đồ họa sẽ được khóa ở M0; commit Cargo.lock cho ứng dụng.

## 4. Các mốc triển khai

### M0 — Kiểm chứng nền tảng và khả năng tích hợp

Mục tiêu: xác nhận stack có thể đạt yêu cầu trước khi xây toàn bộ UI.

- [x] Cài Rust/Cargo MSVC và prerequisites Windows; build native thành công trong phiên hiện tại.
- [ ] Kiểm tra lại toolchain sau restart theo yêu cầu của installer Build Tools.
- [x] P0: khởi tạo cửa sổ egui/eframe với transcript, timeline, projects/sessions, composer, inspector và settings hoạt động bằng dữ liệu mô phỏng.
- [x] P0: cung cấp screenshot và executable preview 0.2.
- [x] P0: sau review giao diện, người dùng yêu cầu tiếp tục kết nối/test thật; full frontend acceptance vẫn mở.
- [ ] Kiểm chứng transcript dài và chọn/copy từ sớm; không chờ M5 để xác nhận khả năng framework.
- [ ] Đo release build tối thiểu; so sánh renderer theo dung lượng, khởi động, RAM và tương thích máy thử; chọn một cấu hình mặc định.
- [ ] Kiểm tra nhập tiếng Việt bằng bộ gõ thực tế, font, chọn/copy văn bản, DPI scaling và clipboard.
- [x] Phát hiện PI từ PATH/đường dẫn nhập; phân loại executable và npm `.cmd`, chạy Node trực tiếp. Portable thật vẫn chưa được thử.
- [ ] Chạy kiểm tra `--version`, `--help` và RPC với timeout; ghi nhận phiên bản và tập lệnh đã kiểm chứng.
- [ ] Kiểm tra một bản `pi.exe` portable thực tế; nếu chưa có thì đánh dấu chưa kiểm chứng và dùng fake PI để phát triển tiếp, không báo đã tương thích.
- [ ] Chốt cách UI thể hiện project trust trước startup. RPC không hiện trust prompt tích hợp: cho dùng chính sách hiện tại của PI, cho phép một lần hoặc bỏ qua tài nguyên dự án; chỉ truyền override khi có lựa chọn tương ứng.

Nghiệm thu: cửa sổ thao tác được; đọc được `get_state` từ PI thật; executable được chọn và cwd hiển thị chính xác; có baseline hiệu năng và ma trận tương thích ban đầu. Kết quả tiếng Việt/văn bản phải đủ tốt trước khi đi sâu vào framework; nếu không đạt thì đánh giá iced bằng cùng bài thử.

### M1 — Bridge tiến trình và RPC tin cậy

Mục tiêu: vận hành PI ổn định, độc lập với các màn hình ứng dụng.

- [x] Launcher nhận đường dẫn tuyệt đối, danh sách arguments và cwd riêng; npm `.cmd` đi qua adapter Node trực tiếp; fixture regression kiểm tra khoảng trắng/Unicode/canonical Windows path.
- [x] Đọc stdout và stderr độc lập; stdout chỉ là protocol, stderr là chẩn đoán.
- [x] JSONL decoder tách theo LF, chấp nhận CRLF, giữ đúng record khi byte/UTF-8 bị chia ở nhiều lần đọc.
- [ ] Phân biệt response, session event và extension UI request. Ghép response theo request ID, không theo thứ tự đến.
- [ ] Có pending-request tracking, deadline theo thao tác, giới hạn kích thước record được cấu hình và lỗi hiển thị rõ; prompt acceptance có timeout riêng với run đang diễn ra.
- [ ] Drain stdout liên tục. Queue/buffer có giới hạn; gom delta và đưa output lớn ra bộ đệm trên đĩa khi cần; không làm mất event kết thúc tool hoặc lifecycle.
- [ ] State tách kết nối tiến trình (`Disconnected/Starting/Ready/Stopping/Exited/Error`) khỏi hoạt động agent (`Idle/Running/Stopping`) và yêu cầu dialog đang chờ.
- [x] Event nội bộ có process generation; chuyển phiên/restart có barrier và serialize, chỉ commit lựa chọn sau bootstrap thành công; fixture kiểm tra cả target thành công/lỗi.
- [ ] Định nghĩa quota RAM/spool/record và xử lý đĩa đầy; ownership cây tiến trình Windows được kiểm thử, không kill tiến trình ngoài app.
- [ ] Thiết lập clean build/fmt/clippy/test tự động và kiểm thử state/domain không cần model.
- [ ] Phân biệt prompt được nhận, được queue hoặc đã được extension xử lý. Kết thúc công việc theo `agent_settled` khi có run; không chờ event đó nếu prompt được xử lý mà không tạo run.
- [x] Shutdown bằng đóng stdin và deadline 4 giây; Windows Job Object chỉ sở hữu cây tiến trình app. Native close/disconnect và fixture descendant cleanup đã được thử; stress parent treo còn mở.
- [ ] Fake PI mô phỏng event streaming, response đảo thứ tự, lỗi, crash, dialog và việc đọc/ghi chậm.

Nghiệm thu: integration tests kiểm chứng launch, request ID, framing, backpressure, timeout và shutdown; UI không bị treo khi PI im lặng hoặc thoát đột ngột. Event/command chưa biết không làm crash app; phiên bản không tương thích được báo rõ.

### M2 — Vòng làm việc cốt lõi

Mục tiêu: người dùng hoàn thành được một tác vụ thật từ GUI.

- [x] Thiết lập lần đầu: chọn PI, thư mục tác vụ và dùng tài khoản/model đã cấu hình trong PI.
- [x] Composer nhiều dòng, bản nháp, gửi prompt và hiển thị trạng thái đã nhận/đang chạy/hoàn tất/lỗi.
- [ ] Hội thoại streaming; Markdown cơ bản, code block dạng chỉ đọc, copy và các tool message phân biệt rõ; virtualization/cache cơ bản ngay từ mốc này.
- [x] Tool timeline: tên, input, trạng thái, thời gian, output và lỗi; thu gọn/mở, khôi phục lại khi resume. Virtualization/output lớn còn mở.
- [ ] Steer, follow-up và hiển thị queue theo dữ liệu PI; không nhầm việc gửi thành công với tác vụ đã hoàn tất.
- [x] Nút Dừng tác vụ clear queue trước abort; nội dung trả về ở Recovered input, restore thủ công, không tự replay. Native và fixture đều đã kiểm tra.
- [ ] Dialog extension cơ bản: chọn, xác nhận, nhập một dòng/nhiều dòng; trả đúng request ID, xử lý hủy và timeout.
- [ ] Khi đổi thư mục hoặc đóng app lúc agent chạy, cho lựa chọn tương ứng; tránh làm mất tác vụ do tự khởi động lại backend.

Nghiệm thu: chạy trọn luồng gửi → tool chạy → steer/follow-up → hoàn tất; dừng không tự tiếp tục queue; hủy dialog không làm PI chờ vô hạn; lỗi provider/tool vẫn hiển thị được trong transcript.

Đây là điểm bàn giao alpha đầu tiên, ưu tiên trước các màn hình cấu hình nâng cao.

### M3 — Sessions, model và context

Mục tiêu: sử dụng liên tục qua nhiều tác vụ và nhiều lần mở app.

- [ ] Đổi model và mức thinking dựa trên danh sách PI trả về; không hardcode khả năng của model.
  - UI ngày 2/12/2026 đã có menu model cạnh Send, tìm kiếm và Thinking theo catalog; kiểm tra reducer/transport bằng fixture đã qua. Nghiệm thu native của menu mới còn mở do desktop không có foreground window; xem `MODEL_PICKER.md`.
- [x] Hiển thị context/token/chi phí PI báo sau settled; chưa có dữ liệu thì hiển thị chưa khả dụng, không tạo số giả.
- [ ] Compact và trạng thái auto-compaction/retry; UI vẫn nhận event trong lúc compact hoặc retry.
- [ ] Tạo, mở lại, đổi tên và chuyển session; nạp lại state/messages sau khi chuyển.
- [ ] Fork và clone bằng RPC đã kiểm chứng; xem cây nhánh dạng chỉ đọc trước. Điều hướng tùy ý đến entry chưa có command được hoãn hoặc cần adapter riêng.
- [ ] Danh sách/tìm session qua index metadata đọc từ session files hoặc đường dẫn đã biết; không giả định có RPC `list_sessions`.
- [ ] Khi đọc session file, xử lý record cuối đang ghi dở, schema chưa biết, file mất hoặc thư mục hết quyền; không sửa trực tiếp file session của PI.
- [x] F03 lưu projects/folders, known session references, draft/recovered input và GUI settings; restore lần commit hoàn chỉnh gần nhất, không tự Connect/gửi prompt/chạy tool. Automated crash/restart và native synthetic storage smoke đã qua; native visual/keyboard và real-PI resume sau restart vẫn mở. Xem [GUI_PERSISTENCE.md](GUI_PERSISTENCE.md).

Nghiệm thu: đóng/mở GUI vẫn tiếp tục đúng phiên và cwd; chuyển phiên không trộn event cũ vào phiên mới; fork/clone giữ đúng lịch sử theo PI; cache/index có thể xóa và tạo lại.

### M4 — Cấu hình harness và hệ sinh thái PI

Kế hoạch bổ sung về Resource Center, command palette, extension UI, attention inbox, tương thích và M4a/M4b: [PI_ECOSYSTEM_PLAN.md](PI_ECOSYSTEM_PLAN.md). **M4a đang triển khai.** Resource Center có scope/origin và status/widget văn bản theo phiên. Run & queue hiển thị dialog đang chờ và lịch sử hoạt động chưa đọc. Probe metadata PI 1.10.0 qua. Native review và kiểm kê đầy đủ còn mở. M4b đã bắt đầu với thêm, gỡ và hoàn tác khai báo thư mục package cục bộ ở phạm vi User hoặc Project.

Mục tiêu: điều khiển cấu hình agent và các tài nguyên đang dùng từ GUI; mọi trạng thái không được xác nhận bởi PI phải giữ là chưa biết.

- [x] **M4a lát cắt đầu:** command palette tìm `get_commands` cho runtime đúng session/generation khi idle, committed và không read-only; chọn lệnh chỉ điền composer trống, không gửi tự động. Resource Center chỉ đọc hiển thị PI command catalog, models/thinking levels và trạng thái Unknown/Disabled cho dữ liệu PI chưa cung cấp. Fake-PI/headless regressions bổ sung; native/provider/PI-resource acceptance chưa làm. Phạm vi và giới hạn: [PI_ECOSYSTEM_PLAN.md](PI_ECOSYSTEM_PLAN.md), [COMMAND_PALETTE.md](COMMAND_PALETTE.md).
- [ ] Hoàn thiện capability inventory theo PI version, bao gồm trạng thái installed/loaded/active/connected chỉ khi có bằng chứng từ API.
- [ ] Extension UI và attention inbox theo đúng owner/session/generation, kể cả status/widget, cancel, timeout, stale reply và không chiếm focus.
- [ ] Skills/packages/MCP: danh sách, nguồn cá nhân/dự án, trạng thái, bật/tắt và cài/gỡ qua CLI/config adapter đã kiểm chứng.
- [ ] Thao tác cấu hình đọc lại trước ghi và phát hiện xung đột, giữ trường không liên quan, ghi/thay file an toàn với backup và lỗi có thể phục hồi; không chỉnh trực tiếp credential store nếu có luồng PI phù hợp.
- [x] F03 GUI schema version 1 có validation/limits, worker/lock/atomic replace/backup và xử lý write failure; version không hỗ trợ giữ nguyên và disable saving, chưa có migration giữa versions.
- [ ] Migration khi có schema mới; log/spool retention/quota và thao tác xóa dữ liệu rõ ràng; native disk-full/power-loss matrix.
- [ ] Bàn giao M4a khám phá/gọi tài nguyên trước, cài/gỡ/sửa cấu hình sau; xem [kế hoạch hệ sinh thái PI bổ sung](PI_ECOSYSTEM_PLAN.md) để biết mốc và tiêu chí nghiệm thu.
- [ ] Đăng nhập provider/MCP dùng luồng PI thực tế hỗ trợ. Nếu cần TTY, dùng cửa sổ CLI ngoài theo thao tác người dùng; không giả lập endpoint login hoặc nhúng terminal.
- [ ] Hoàn thiện notify/status/widget/title và yêu cầu thay nội dung composer của extension; công khai các API TUI không được hỗ trợ.
- [ ] Đính kèm ảnh và file: ảnh theo RPC, file theo cơ chế context rõ ràng; hiển thị cách nội dung được đưa vào prompt, giới hạn dung lượng và lỗi đọc/encoding.
- [ ] Phân biệt project trust với quyền thực thi tool. Chế độ duyệt từng tool chỉ được cung cấp khi có cơ chế chặn thật ở backend/extension; không triển khai bằng trạng thái UI đơn thuần.

Nghiệm thu: gọi được skill/extension, quản lý được một MCP/package theo bản PI đã hỗ trợ; lỗi cài đặt được nhìn thấy và không làm mất cấu hình cũ; các tính năng thiếu backend phải có lý do và trạng thái rõ ràng.

### M5 — Hoàn thiện trải nghiệm và hiệu năng

Mục tiêu: giao diện nhẹ và dùng được trong phiên dài.

- [ ] Bố cục gồm sessions, hội thoại/timeline và panel queue/context/tool details có thể thu gọn.
- [ ] Điều hướng bàn phím, command palette, focus, phím tắt có thể khám phá; dark/light, tiếng Việt và DPI scaling.
- [ ] Hoàn thiện virtualization/cache đã có từ M0–M2: chiều cao message thay đổi, cache Markdown/layout và tách output lớn khỏi widget tree.
- [ ] Gom cập nhật streaming theo nhịp UI; chỉ request repaint khi có input/event/animation cần thiết.
- [x] F04a quản lý cuộn bằng Following/Reading, runtime per-session anchors và Jump; giữ selectable text/copy response. Automated reflow/selection/keyboard checks qua; native review mới có một phần, xem [TRANSCRIPT_READING.md](TRANSCRIPT_READING.md).
- [x] F04b bỏ clone/cache measured layout và đo fixture dài; F05 Copy từng tool output với stable IDs và trạng thái rõ, có offline regression.
- [ ] Tìm nội dung trong phiên; native tool Copy/visual, full indexed virtualization và native long-history latency acceptance.
- [ ] Giới hạn cache, thumbnail và log; thu hồi tài nguyên khi đóng panel hoặc chuyển phiên.
- [ ] Thông báo hoàn tất dựa trên lifecycle thật, không thông báo sớm ở `agent_end`.

Nghiệm thu: fixture 10.000 message và output lớn vẫn cuộn/tìm sử dụng được; input không bị đói khi stream nhanh; idle không có vòng repaint liên tục; CPU/RAM được ghi theo cùng kịch bản đo.

### M6 — Phát hành portable và kiểm thử chấp nhận

Mục tiêu: có artifact dùng được trên máy đích với PI của người dùng.

- [x] Release build Windows x64 cục bộ với dependencies khóa, glow/OpenGL và size-optimized profile; clean-machine/matrix vẫn chưa nghiệm thu.
- [ ] Phát hành GUI executable cùng asset cần thiết; kiểm tra thực tế yêu cầu CRT/đồ họa/font trên máy thử sạch.
- [ ] Kiểm thử hai trường hợp: PI đã cài, và chỉ có bản PI portable đã chọn; GUI không phụ thuộc Node.js hoặc WebView2 để chạy giao diện.
- [ ] Thử thư mục có khoảng trắng/Unicode, đường dẫn không ghi được, PI bị di chuyển/xóa, config lỗi và mất kết nối provider.
- [x] F03 mặc định GUI data tại `%LOCALAPPDATA%\PI-GUI\gui`; explicit absolute `--gui-data-dir` cần quyền ghi và chỉ đổi GUI metadata, không tự di chuyển cấu hình/session PI. Không suy ra đã tương thích portable PI.
- [ ] Tài liệu mở app lần đầu, chọn PI, quyền/trust, vị trí dữ liệu, khôi phục và các giới hạn đã biết.
- [ ] Ghi phiên bản GUI, bản PI đã kiểm thử, checksum artifact và báo cáo hiệu năng; cập nhật GUI không ghi đè executable PI của người dùng.

Nghiệm thu: người dùng giải nén/mở GUI, chọn PI và chạy được tác vụ mà không có dev server hoặc bộ công cụ phát triển. Chỉ công bố tương thích portable sau khi kiểm thử executable thật.

## 5. Ma trận tích hợp cần bám theo

| Nhóm | Giao diện PI dùng trước | Phần GUI bổ sung |
|---|---|---|
| Startup/state | `--mode rpc`, `get_state`, `get_messages` | Locator, launcher, trust choice, state machine |
| Prompt/control | `prompt`, `steer`, `follow_up`, `clear_queue`, `abort` | Composer, queue, draft và semantics nút Dừng |
| Model/thinking | `get_available_models`, `set_model`, `get_available_thinking_levels`, `set_thinking_level` | Selector dựa trên dữ liệu trả về |
| Context/stats | `get_session_stats`, `compact`, `set_auto_compaction`, retry commands | Hiển thị dữ liệu sẵn có và tiến trình |
| Sessions | `new_session`, `switch_session`, `set_session_name`, `fork`, `clone`, `get_entries`, `get_tree` | Metadata index, tìm kiếm, restoration |
| Skills/extensions | `get_commands`, `prompt`, extension UI records | Palette, dialogs, status/widgets |
| Packages/MCP/auth | CLI/config của executable đã kiểm chứng | Adapter riêng; không giả định có RPC chung |

Đây là tập tham chiếu từ tài liệu PI 1.7.0 trên máy; `--help`, docs và hành vi executable được chọn vẫn phải được đối chiếu khi triển khai.

## 6. Tiêu chí chất lượng và đo lường

| Hạng mục | Mục tiêu/điều kiện |
|---|---|
| Dung lượng GUI release | Mục tiêu thử nghiệm ≤ 15 MiB gồm asset/font; báo cả kích thước nén và giải nén; không tính PI do người dùng cung cấp |
| Khởi động cửa sổ thao tác được | Mục tiêu ≤ 2 giây trên máy chuẩn SSD; đo riêng thời gian PI sẵn sàng |
| RAM | Chốt ngân sách sau M0; đo GUI riêng, PI riêng và MCP riêng; ghi thêm chi phí đồ họa |
| Idle | Repaint theo event; đo CPU nền khi không có công việc |
| Hội thoại dài | Kiểm thử 10.000 message với chiều cao thay đổi và tool output lớn |
| Độ tin cậy | Không mất lifecycle event; lỗi/crash không gây tự chạy lại tác vụ |
| Portable | Kiểm chứng bản PI cụ thể và dependencies trên môi trường sạch |

Các ngưỡng là mục tiêu để kiểm chứng, chưa phải cam kết đạt hoặc kết quả benchmark. `PERFORMANCE.md` phải ghi OS/hardware, toolchain, renderer, profile build, bản PI, MCP bật/tắt và kịch bản đo để có thể so sánh.

Các lệnh kiểm tra dự kiến sau khi có mã nguồn:

```text
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release --target x86_64-pc-windows-msvc
```

Unit/integration tests tập trung vào JSONL, request matching, reducer/state, queue-stop, launch/shutdown và session parsing. Kiểm thử UI native dùng thao tác desktop/Windows phù hợp; Playwright không trực tiếp điều khiển widget egui. Fixture offline hiện là `tests/fixtures/fake-pi.mjs`, cần Node trên PATH nhưng không gọi PI/provider/network; đây là phụ thuộc của bộ test phát triển, không phải runtime GUI được đóng gói. Smoke test gọi model thật là bài riêng dùng cấu hình model sẵn có.

## 7. Thứ tự bàn giao

1. **Technical preview:** hoàn tất M0–M1, có kết nối PI thật và báo cáo baseline.
2. **Alpha dùng được:** hoàn tất M2, chạy trọn vòng giao việc và điều khiển agent.
3. **Beta hằng ngày:** hoàn tất M3–M4, có sessions và phần lớn thao tác harness.
4. **Bản 1.0 portable:** hoàn tất M5–M6, có số liệu đo và ma trận tương thích công khai.

Checkpoint lịch sử F06: F01–F06 của live RPC alpha 0.3.0 sẵn sàng review, chưa nghiệm thu đầy đủ native UI. F06 có 130 test/1 ignored và hai artifacts 5.128.704 bytes; xem COMMAND_PALETTE.md. F05 có 124 test qua/1 ignored, strict checks và hai artifacts 5.095.424 bytes qua đủ native synthetic persistence theo hash riêng. Native UI bị LockApp chặn trước input/capture, clipboard không đổi; Copy/visual vẫn mở. F04b CPU/wall/working-set numbers và F04a Home/OCR là evidence lịch sử của pinned/archived artifacts, không thành benchmark/native acceptance F05. Cold/reflow/worst-frame/latency, real-PI resume và IME/accessibility/DPI gaps vẫn mở. Các checkbox chưa đánh dấu vẫn là công việc/nghiệm thu mở; alpha không có nghĩa M0–M2 hoàn tất. Tiếp theo F07 rồi F08 theo authorization hoàn tất F01–F08; session discovery/import và reliability còn lại vẫn mở. `--demo` không gọi PI/model hoặc đọc/ghi live workspace; schema 1, restore disconnected; chưa Git commit/public release/portable artifact.
