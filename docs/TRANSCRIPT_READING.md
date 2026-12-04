# F04a — Giữ vị trí đọc trong transcript

**Báo cáo lịch sử F04a:** current source/artifacts đã sang [F05 — tool timeline](TOOL_TIMELINE.md), 124 test qua/1 ignored, 5.095.424 bytes mỗi GUI artifact. [F04b — cache layout và đo release](TRANSCRIPT_PERFORMANCE.md) là checkpoint lịch sử với pinned measurements riêng. Hai F04a binaries bên dưới được archive tại `.local/checkpoints/f04a/{standard,review}/pi-harness-gui.exe` với hash nguyên vẹn; native partial evidence dưới đây chỉ thuộc F04a. Hành vi reading intent vẫn áp dụng.

Checkpoint **2/12/2026**, live RPC alpha **0.3.0**: **sẵn sàng review**, chưa nghiệm thu đầy đủ native UI. Có **106 test qua**, fmt, offline check/strict Clippy và hai locked release builds. Cả hai artifact mới qua native synthetic persistence smoke. Native demo xác nhận Home chuyển sang Reading ở 860×620; lượt cuối bị foreground guard chặn ở bước quay lại session đầu, sau khi đã có input/capture. Không coi đây là native acceptance đầy đủ.

## Hành vi

- **Following** là mặc định: khi có nội dung mới, transcript tiếp tục ở cuối.
- Cuộn lên, kéo scrollbar khỏi cuối hoặc điều hướng lên bằng phím chuyển sang **Reading**. Nội dung mới, tool output lớn thêm hoặc resize không tự bật lại Following.
- Khi Reading, **Auto-follow paused** và nút **Jump to latest** nằm trong một hàng cao 32 pt ngay trên composer. Nút theo radius/focus feedback hiện có; composer và Model/Send giữ geometry cũ.
- Cuộn/điều hướng xuống cuối hoặc kích hoạt Jump bật lại Following. Nếu nội dung vừa hết chỗ cuộn sau resize, offset được clamp nhưng Reading vẫn giữ nguyên đến khi có điều hướng chủ động.
- Click khoảng trống transcript hoặc dùng Tab để focus **Conversation**. PageUp/PageDown đi khoảng 90% viewport; Home/End và Ctrl+Home/Ctrl+End đi đầu/cuối. Các phím này chỉ được consume khi transcript có focus, không chiếm phím composer.
- Jump là native egui button, hỗ trợ Tab/Enter/Space. Khi nút biến mất, focus trở về transcript. Text vẫn selectable/copy được; drag-to-scroll bị tắt để tránh xung đột chọn chữ.
- Mỗi session có vị trí riêng theo stable GUI session ID, không theo index. Vị trí chỉ được nhớ **trong lúc app mở**; khởi động lại trở về Following. GUI storage schema vẫn là version 1.

## Identity và anchors

`src/app/transcript.rs` quản lý intent, offset và tối đa ba anchors mỗi session: item đầu tiên giao viewport, item tiếp theo và item trước đó. Anchor gồm row identity và inset; không giữ cache toàn bộ transcript trong reading state.

Message có GUI-only process-local ID. Streaming delta và authoritative message end giữ ID; history reload giữ ID cho unchanged prefix/suffix. Text trùng nhau không phải global identity; ID này không phải PI entry ID. Tool rows dùng tool-call ID trong phạm vi session; collapsing/copy controls cũng gắn với stable session/message identity.

Khi layout đổi, controller tìm lại row rồi bù offset trước input wheel/scrollbar cùng frame. Nếu row co lại, inset được clamp trong row; row mất dùng neighbor rồi saved-offset fallback. Geometry và content-fit không tự quyết định lại intent. Restore workspace xóa reading state; snapshots không serialize message IDs/anchors/transcripts và không sửa file PI.

Ở checkpoint F04a, renderer vẫn clone và layout toàn bộ messages mỗi frame như trước; checkpoint này không công bố giảm CPU/RAM/latency. [F04b](TRANSCRIPT_PERFORMANCE.md) nay đã bỏ clone và thêm measured-height culling cùng phép đo headless release; chưa indexed virtualization hoặc native performance acceptance.

## Automated verification

Toolchain thực tế: **Rust MSVC 1.100.1**, egui/eframe **0.31.1**, Windows build **26200**. Minimum khai báo Rust **1.89** chưa được kiểm tra riêng.

```powershell
cargo fmt --all -- --check
cargo check --offline --locked
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked
cargo build --offline --locked --release
cargo build --offline --locked --release --target-dir target/ui-review
```

Kết quả suite cuối: **106 passed, 0 failed**. Log cục bộ `.local/transcript-tests.log`. Audit cuối kiểm tra **102 local Markdown links/anchors trong 17 file**, không lỗi; `.local/audit-transcript-artifacts.mjs` xác nhận đúng hash/size, bốn smoke cases mỗi artifact, partial native scope và final test count. Có **12 test mới** so với F03 (94 → 106), bao phủ:

- Following/Reading, append/earlier-message growth; anchor mất/co lại và fallback/clamp.
- Width/sidebar/composer reflow và content-fit vẫn giữ Reading.
- Per-session state sau switch/reorder theo stable ID.
- Transcript-focused Page/Home/End; input từ control khác không đổi intent.
- Downward wheel đến cuối, real egui scrollbar interaction và Jump bằng pointer/phím.
- Jump/composer geometry ở light/dark, 860×620, 960×680 và 1440×900; Shift+Tab/Enter/Space và focus restoration.
- Drag selection và copy tiếng Việt khi nội dung phía dưới tiếp tục đổi.
- Reload prefix/suffix, repeated text và message ID ổn định qua streaming/authoritative end.
- Anchor compensation không hủy wheel input cùng frame; expanded tool output growth giữ later-tool anchor.
- Settled Following/Reading không tự schedule vòng idle repaint. Assertion này không phải benchmark idle CPU.

Persistence exclusion và live history tests hiện có cũng được mở rộng. Headless egui/process-fixture tests không gọi PI/model hoặc đọc/ghi GUI storage thật; Node fixture cần Node trên PATH. Đây không phải native keyboard/IME/accessibility acceptance.

## Native evidence trên artifact mới

### Persistence regression

Chạy tuần tự, có process guard và unique synthetic cwd/data roots:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-gui-persistence.ps1 `
  -Executable .\target\release\pi-harness-gui.exe `
  -Report $env:TEMP\pi-gui-transcript-persistence-standard.json

powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-gui-persistence.ps1 `
  -Executable .\target\ui-review\release\pi-harness-gui.exe `
  -Report $env:TEMP\pi-gui-transcript-persistence-review.json
```

**Cả hai qua đủ bốn case**: fresh start/normal close; stable IDs/cwd/Unicode draft/recovered/settings/reference restore; backup recovery/corrupt-primary preservation; demo isolation. Reports khớp đúng checksum artifact bên dưới, không PI/model, tối đa một GUI và không còn GUI sau cleanup. Script chờ `WaitForInputIdle(8000)`, không phát input hoặc chụp screenshot. Đây là regression file-state trên binary F04a, không thay native review composer/error/close UI hoặc real-PI resume.

### Native demo: có một phần input/capture, chưa hoàn tất

`.local/review-transcript.ps1` dùng `--demo` với synthetic cwd/data root, normal activation và foreground guard trước mỗi action. Một capture ban đầu 1440×940 và các capture 860×620 đã được Windows OCR đọc; agent không có khả năng xem ảnh trực tiếp trong lượt này.

Lượt cuối trong `.local/transcript-ui.json` gắn với **review artifact** bên dưới:

- `native-home-pauses-following` **passed**: click khoảng trống transcript, Home; OCR thấy message đầu, Auto-follow paused và Jump phía trên Message agent.
- Đã chọn session thứ hai và xác nhận nội dung bằng OCR. Trước bước click quay lại session đầu, foreground chuyển sang Explorer; guard từ chối action đó. Trạng thái chung **blocked-by-foreground-policy**; không ép focus hoặc phát input/capture cho bước bị từ chối.
- Input/capture **đã xảy ra ở các bước trước**; không mô tả cả lượt là bị chặn trước input. Owned GUI đóng gracefully, không còn GUI; không PI/model/child backend hoặc GUI storage file. Clipboard được lưu/khôi phục trong script cuối.
- Các lượt thử trước dừng vì window ngoài screen, focus target chưa đúng hoặc chưa xác nhận được click quay về session đầu. Reports chẩn đoán vẫn được giữ trong `.local`; chúng không phải native pass. Harness đã position cửa sổ trong working area, chọn khoảng trống từ OCR và chờ pointer motion trước button input; không sửa production để che các kết quả này. Chưa kết luận nguyên nhân hai lượt click session đầu không được ghi nhận.

Native session-return/anchor, Jump pointer/Enter/Space, PageDown/End, wheel/scrollbar, selection/copy, reflow, tool growth và hai theme vẫn cần hoàn tất. Các bài tương ứng đã có automated coverage, nhưng native partial evidence không đủ nghiệm thu. IME, Narrator/AccessKit, high-DPI, các GPU/clean machine và real-PI regression vẫn mở. F01–F03 giữ acceptance gaps riêng.

## Release artifacts

Đã kiểm tra không có GUI chạy trước khi build. Hai artifact đều **5.060.096 bytes**:

| Artifact | SHA-256 |
| --- | --- |
| `target/release/pi-harness-gui.exe` | `43be49ec5656f58eaab66bbcf53633703ebb6a082756fbdd5deb090c4df2e619` |
| `target/ui-review/release/pi-harness-gui.exe` | `cc59b2a67d4e0fc1f12f852852fc6bbb8a41afa6ff482b54d28cc382ad7d0abb` |

Tại F04a, hai launcher dùng standard artifact trong bảng; hiện launcher dùng [F05](TOOL_TIMELINE.md). Tăng **19.456 bytes** so với mỗi artifact F03; không thêm dependency, font, runtime, worker hay polling timer. Không có benchmark CPU/RAM/startup/latency/GPU mới; readiness/input delays và smoke deadlines không phải số đo hiệu năng.

Các checksum/smoke F01–F03 là evidence lịch sử của đúng checkpoint đó. Không có Git commit hoặc public release tại F04a. Tại checkpoint này tiếp theo là **F04b — transcript dài và đo hiệu năng**, hiện đã [sẵn sàng review](TRANSCRIPT_PERFORMANCE.md), theo [kế hoạch ship](FEATURE_SHIP_PLAN.md); reading position qua restart vẫn ngoài phạm vi hiện tại. Xem [persistence](GUI_PERSISTENCE.md), [compatibility](COMPATIBILITY.md) và [release measurements](PERFORMANCE.md).
