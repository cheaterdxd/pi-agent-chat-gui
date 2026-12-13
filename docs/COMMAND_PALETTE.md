# F06 — Command palette

Checkpoint **3/12/2026**, alpha **0.3.0**: **sẵn sàng review**, chưa nghiệm thu native keyboard/visual. **130 test qua, 1 benchmark ignored**, fmt/check/strict offline Clippy và hai locked release builds qua. Không PI/model call mới.

M4a implementation note (current working tree): PI commands from `get_commands` are now searchable in Ctrl+K when the selected connection is committed, idle, non-read-only and owned by the selected session. Results include source/description. Choosing one fills an otherwise-empty text composer; it does not send. Existing draft or image/file pending state is preserved. A Resource center tab presents only observed command/model/thinking metadata and explicit unknown/disabled states; it does not enumerate installed/loaded packages, extensions, skills or MCP. Install/remove/config writes remain out of scope. Added offline fake-PI/headless coverage checks source classes, owner/generation, stale selection, busy/read-only/dialog guards, draft safety and that selection does not send. No native keyboard/visual, real installed-user resources, provider/model or extension-dialog acceptance is claimed. See [PI_ECOSYSTEM_PLAN.md](PI_ECOSYSTEM_PLAN.md) and [COMPATIBILITY.md](COMPATIBILITY.md).

The F06 notes below describe the earlier GUI-only checkpoint: at that checkpoint PI slash commands were not in the palette. Historical test counts, binaries and native-review result are not evidence for this M4a addition.

## Dùng

**Ctrl+K** mở/đóng Commands từ chat hoặc composer. Gõ để tìm session, project hoặc action; tìm theo từng từ, không phân biệt hoa thường, hỗ trợ Unicode. Truy vấn trống hiện tối đa tám recent sessions trong runtime và các action thường dùng. Không thêm nút thường trực. Arrow Up/Down đổi lựa chọn; Enter mở, Escape/backdrop đóng và khôi phục focus sau khi modal biến mất. Kết quả rỗng không thực thi action khi Enter. Enter được tiêu thụ trước composer; không gửi prompt.

Session/project mở qua `select_session`; New session qua `new_session`; Settings dùng cửa sổ hiện có; Choose model & thinking mở picker hiện có cạnh Send. Run & queue và Toggle sidebar dùng trạng thái hiện có. Guard đang chạy/transition/persistence không bị bỏ qua. Selection và recent dùng stable session/project ID, không vector index. Recent, query và focus chỉ ở runtime; schema vẫn 1. Không scan file dự án, không đọc PI history hoặc gọi RPC khi gõ. PI slash commands chưa nằm trong palette.

## Kiểm chứng

Sáu test mới: shortcut/search/Escape giữ draft và composer focus; Unicode filter/stable ID qua reorder; model/settings actions; project/new-session và busy rejection; bounded recent/search ngoài recent; arrow navigation/geometry ở 600×520, 860×620, 1440×900 và cả hai theme. Đây là headless egui, không chứng minh native focus/IME/accessibility hoặc appearance.

Log: `.local/command-palette-tests.log`: **130 passed, 0 failed, 1 ignored**. F05 binaries và manifest được giữ nguyên tại `.local/checkpoints/f05/`. Không dependency/font/worker/timer mới, không benchmark mới. Rust 1.100.1 đã dùng; minimum khai báo 1.89 chưa được test riêng.

| Artifact F06 | Bytes | SHA-256 |
| --- | ---: | --- |
| `.local/checkpoints/f06/standard/pi-harness-gui.exe` | 5.128.704 | `9b60a560c26aacaa7eb6181331e1a60c2cf4bfeb1cd5a797206ab5c5f8e134fa` |
| `.local/checkpoints/f06/review/pi-harness-gui.exe` | 5.128.704 | `3619325a0305d7166f308c55ad47ccd5cc2bc43841e165b1258ad4a084853909` |

Mỗi bản +33.280 bytes so với F05. Cả hai hash qua bốn native synthetic persistence cases: fresh/normal close; restart stable IDs/cwd/Unicode drafts/settings; backup recovery/corrupt preservation; demo isolation. Reports `.local/command-palette-persistence-standard.json`, `.local/command-palette-persistence-review.json`: no PI/model, max một GUI, zero remaining. File-state smoke không thay keyboard/visual acceptance.

`.local/review-command-palette.ps1` sở hữu review process/demo/cwd riêng, kiểm readiness/path/commandline/no-child/foreground trước mỗi action và graceful close. `.local/command-palette-ui.json`: **blocked-by-foreground-policy**, foreground `handle=0, process=Idle`; chưa resize/input/capture, không đọc/ghi clipboard, no PI/model/demo storage, zero remaining GUI. Chưa có native Ctrl+K/Enter/Escape hay screenshot acceptance. Candidate ban đầu có nút Commands đã bị bỏ trước checkpoint; reports/binaries ban đầu giữ riêng ở `.local/command-palette-initial/`, không dùng làm evidence cho hai hash cuối.

Tiếp theo [F07 — quản lý session](FEATURE_SHIP_PLAN.md#f07--quản-lý-session), rồi F08 theo authorization tiếp tục toàn bộ kế hoạch. F01–F06 sẵn sàng review, chưa chuyển sang đã nghiệm thu. Không Git commit hoặc public release.
