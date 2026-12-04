# F01 — Một instance trên Windows

Checkpoint cục bộ ngày **2/12/2026**, trên live RPC alpha **0.3.0**. **Mã nguồn, kiểm tra offline, release build và native smoke đã hoàn tất; sẵn sàng review.** Đây là checkpoint phát triển, chưa phải một bản phát hành công khai hoặc nghiệm thu toàn bộ alpha.

## Hành vi

- Mỗi tài khoản trong cùng phiên đăng nhập Windows có một PI GUI. `--demo` và live dùng chung phạm vi khóa; các thư mục chứa executable khác nhau cũng dùng chung khóa.
- Lần mở đầu giữ khóa cho đến khi eframe và app kết thúc. Lần mở sau yêu cầu hiện/khôi phục cửa sổ chính, rồi thoát trước khi tạo eframe, `HarnessApp` hoặc trạng thái/backend PI.
- Mở bản live khi demo đang chạy chỉ đưa về demo. Không chuyển mode/cwd/session, truyền prompt, nhấn Send, nối PI hoặc phát lại tác vụ.
- Nếu primary còn đang khởi tạo/đóng, secondary thử lại tối đa **3 giây**, mỗi lần cách nhau tối đa **25 ms**. Nếu chưa tìm được cửa sổ, hiển thị lỗi startup rồi thoát; không tự tạo primary thứ hai.
- Nếu primary thoát trong thời gian chờ, secondary có thể nhận khóa và khởi tạo bình thường. Khóa bị bỏ lại sau crash được nhận lại; không có lock file cần xóa thủ công.
- App gọi API đưa cửa sổ lên trước theo quyền Windows cấp. Khi bị từ chối, yêu cầu thông báo trên taskbar; không giả lập phím/chuột, nối input queues hoặc bật always-on-top.

## Phạm vi mã nguồn

- `src/single_instance.rs`: API startup và fallback ngoài Windows.
- `src/single_instance/windows.rs`: Win32 named mutex, định danh cửa sổ và activation.
- `src/single_instance/windows/tests.rs`: kiểm tra chéo tiến trình bằng unit-test executable và cửa sổ ẩn có phạm vi riêng.
- `src/main.rs`: lấy khóa trước mọi cấu trúc GUI/backend, giữ guard qua `eframe::run_native`.
- `src/app.rs`: giữ registration và bỏ property trong `App::on_exit`, trước khi eframe hủy cửa sổ. Đây là thay đổi lifecycle; không đổi bố cục hay nội dung chat.

Khóa dùng namespace `Local` và SID từ Windows process token, không lấy username từ môi trường hoặc đường dẫn executable. Cửa sổ được gắn một property riêng với giá trị PID. Khi tìm/activation, kiểm tra property và PID; không chỉ dựa vào title. Registration chỉ áp dụng cho cửa sổ thuộc tiến trình hiện tại.

Không có worker, socket, IPC server, file hay poll nền phục vụ tính năng này. Vòng đợi chỉ chạy trước startup của secondary. Bổ sung feature User32 cho `windows-sys = 0.61.2` và khai báo trực tiếp `raw-window-handle = 0.6.2` để lấy HWND được eframe cung cấp; crate này đã có trong dependency graph. Không thêm runtime hoặc framework GUI.

## Kiểm tra offline

Các lệnh sau đã qua trên Windows MSVC:

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release --target-dir target/ui-review
cargo build --locked --release
```

**56 passed, 0 failed**: 48 test có trước và 8 test trong module single-instance. Test mới gồm child probe và các trường hợp:

- Chủ khóa loại trừ tiến trình khác; thả khóa cho phép tiến trình mới nhận.
- Child thoát bằng `process::exit`, bỏ qua destructor; một handle vẫn giữ kernel object để kiểm tra phục hồi abandoned mutex thực sự.
- Startup đầu nhận khóa trước khi có cửa sổ/backend.
- Secondary tìm đúng cửa sổ đã đăng ký giữa các cửa sổ có title giống nhau, rồi bỏ qua tạo app.
- Primary giữ khóa nhưng chưa có cửa sổ: timeout hữu hạn, không tạo app mới.
- User scope ổn định và có độ dài hợp lệ; marker có PID sai bị bỏ qua; bỏ registration gỡ property.

Các test dùng tên khóa riêng, child có deadline/cleanup, cửa sổ không có `WS_VISIBLE`; không chạm khóa production, không đổi foreground, không mở GUI review, không gọi PI/provider.

## Native smoke trên release

Script tái lập: `scripts/test-single-instance.ps1`. Script từ chối chạy nếu đã có PI GUI, chỉ mở primary `--demo` do chính nó sở hữu và đóng nhẹ nhàng sau bài thử. Không có keyboard/mouse injection, screenshot hoặc thao tác trên phiên live đang mở. Các bước minimize/activation phải qua foreground guard; nếu desktop không cho phép thì kết quả là `partial`, không phải `passed`.

Đã chạy thành công:

1. Cùng review executable cho primary và secondary.
2. Review executable với secondary là bản sao ở thư mục khác.
3. Standard release làm primary và review release khác checksum làm secondary:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-single-instance.ps1 `
  -Executable .\target\release\pi-harness-gui.exe `
  -SecondaryExecutable .\target\ui-review\release\pi-harness-gui.exe
```

Kết quả lượt cuối được lưu tại `.local/single-instance-native.json` (artifact cục bộ, không commit):

| Kiểm tra | Kết quả thực tế |
| --- | --- |
| Khởi động GUI và property khớp PID | Đạt |
| Secondary mặc định live mở lại primary demo | Thoát 0; primary giữ nguyên PID/HWND |
| Số GUI sau secondary | Một primary; demo không có backend/child process |
| Thu nhỏ primary rồi mở secondary demo | Primary được khôi phục |
| Foreground | Trở lại đúng primary trong lượt kiểm tra này |
| Đóng primary rồi mở lại | Nhận khóa và đăng ký cửa sổ được |
| Cleanup | Không còn PI GUI sau bài thử |

Lượt đầu script đọc `MainWindowHandle` ngay khi cửa sổ xuất hiện và bắt gặp property chưa sẵn sàng. Script đã được sửa để chờ đúng property/PID với deadline, rồi mới đánh giá app-ready. Không sửa app để bỏ qua kiểm tra và không tắt foreground guard. Các lượt chạy nêu trên dùng script đã sửa.

## Artifact đã build tại checkpoint F01

Các đường dẫn release hiện đã được cập nhật sang [F05 — tool timeline](TOOL_TIMELINE.md). Số đo, checksum và native smoke trong báo cáo này thuộc artifact F01 dưới đây; không phải bằng chứng native singleton cho binary các checkpoint sau.

Cả hai artifact F01 đều **4.834.304 bytes**, tăng **8.704 bytes** so với compact-icon checkpoint. Hai lần build tạo checksum khác nhau; không coi chúng là cùng một binary.

| Artifact | SHA-256 |
| --- | --- |
| `target/release/pi-harness-gui.exe` | `4be95fb8f647facd12418472c7c1affc3df7d812902b1ba8a23e4c62eed9bcd2` |
| `target/ui-review/release/pi-harness-gui.exe` | `bf489a5ede9ed3bd1df39c3fe3b9ee990399d47a160b88660da5174cf570a287` |

Tại checkpoint F01, `scripts/run.ps1` và `scripts/run-preview.ps1` dùng standard release nói trên; hiện hai script dùng [artifact F05](TOOL_TIMELINE.md). Tại F01 không có benchmark CPU/RAM/startup/latency mới; thời gian chờ của script không phải số đo hiệu năng sản phẩm.

## Giới hạn và review còn mở

- Chỉ Windows có bảo đảm singleton ở checkpoint này; ngoài Windows giữ đường startup cũ. Chưa nghiệm thu macOS/Linux.
- Build cũ chưa tham gia protocol không thể bị khóa ngược. Trước lần nâng cấp đầu, đóng GUI cũ sau khi xử lý xong tác vụ; không dùng cách kill hàng loạt hoặc ngắt task để ép nâng cấp.
- Chưa kiểm tra nhiều Windows login/desktop, trộn quyền admin và quyền thường, stress mở hàng loạt hoặc primary treo lâu. Nếu không truy cập được khóa, app báo lỗi thay vì bỏ qua bảo vệ.
- Native smoke dùng demo và không nhập draft. Chưa chạy lại bài phiên live có draft/task thật cho F01; không lấy smoke này làm bằng chứng cho bảo toàn mọi trạng thái nội dung, tương tác model mới hay portable PI.
- Nghiệm thu icon/model picker, IME, accessibility và DPI vẫn là các bài riêng. Native smoke F01 chỉ chứng minh lifecycle cửa sổ/instance trong phạm vi trên.

[F02 — context meter cạnh composer](CONTEXT_METER.md), [F03 — lưu draft và metadata GUI](GUI_PERSISTENCE.md) và [F04a — transcript reading](TRANSCRIPT_READING.md) đã sẵn sàng review ở các checkpoint sau. [F04b — transcript cache và đo release](TRANSCRIPT_PERFORMANCE.md) cũng đã sẵn sàng review; [F05 — tool timeline](TOOL_TIMELINE.md) cũng sẵn sàng review; F01–F05 vẫn chưa nghiệm thu đầy đủ native UI/live regression. Chức năng kế tiếp trong [kế hoạch ship](FEATURE_SHIP_PLAN.md) là **F06 — command palette**.
