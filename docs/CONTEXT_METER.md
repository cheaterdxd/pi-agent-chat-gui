# F02 — Context meter cạnh composer

Checkpoint ngày **2/12/2026**, live RPC alpha **0.3.0**. **Sẵn sàng review**: mã nguồn, kiểm tra tự động và hai release artifact đã hoàn tất. Native visual/keyboard review chưa hoàn tất vì foreground guard của Windows đã chặn lượt kiểm tra; đây chưa phải nghiệm thu đầy đủ.

## Hành vi

- Chỉ báo **Context** nằm cùng hàng `Message agent`, phía trên ô nhập. Trigger **156 × 24 pt**, dùng radius chung **8 pt**. Hàng caption có chiều cao riêng để giữ không gian chat ở cửa sổ tối thiểu **860 × 620**; không hạ tiêu chí kiểm tra chiều cao transcript. Model và Send tiếp tục cao **32 pt**.
- Hover xem tóm tắt; click hoặc Enter/Space mở **Context & usage** phía trên composer. Popup có vùng cuộn, Escape đóng và trả focus. **Open Run & queue** mở inspector từ cùng popup; inspector không mở mặc định.
- Chi tiết dùng chung ở popup và inspector: context tokens/window/percent; tổng token session; input/output/cache-read/cache-write; chi phí do PI báo. Dữ liệu thiếu hiển thị **Not reported**, không mặc định thành 0.
- Cảnh báo có số và nhãn: **High context usage** từ 80%, **Near context limit** từ 95%, **Context limit reached** từ 100%. Màu amber/đỏ có biến thể light/dark; màu không phải dấu hiệu duy nhất.
- Chỉ arc/progress bar giới hạn ở 0–100%. Chi tiết giữ giá trị do PI báo, kể cả vượt window; nhãn rút gọn thành `Context >999%` khi từ 1000% trở lên.

| Trạng thái | Hiển thị |
| --- | --- |
| Demo, offline, đang kết nối/chuyển kết nối hoặc lỗi | `Context —`, kèm lý do tương ứng; không lộ snapshot cũ |
| PI không báo context window/estimate | `Context —`; vẫn có thể xem tổng session nếu được báo |
| Context object có nhưng estimate thiếu/null | `Context unknown`; giải thích sau compaction phải chờ usage từ assistant mới |
| PI báo đủ tokens/window/percent và percent = 0 | `Context 0.0%`; số 0 là dữ liệu hợp lệ |
| Snapshot đủ dữ liệu | Phần trăm context do PI cung cấp |

## Nguồn số liệu và vòng đời

`get_session_stats.contextUsage` là estimate context hiện tại. `tokens` và `cost` là tổng session; không lấy tổng token chia context window. Trong PI 1.7.0 cài trên máy, tổng session còn gồm usage của tool và compaction/branch summary. `contextUsage` có thể vắng mặt; `tokens` và `percent` trong object này có thể null sau compaction. Đã đối chiếu `getContextUsage()` trong `dist/core/agent-session.js` cùng `docs/rpc-commands.md`, `docs/rpc.md` và `docs/json.md` của bản PI cài đặt.

GUI parse snapshot typed và giữ riêng trường thiếu/null/sai loại. Window phải lớn hơn 0; token là số nguyên không âm; percent/cost phải hữu hạn, không âm. Không tự tính phần trăm khi PI chưa báo đủ estimate. Cost hiển thị USD với năm chữ số thập phân; đây là số PI báo, không phải hóa đơn của provider.

- Refresh ở bootstrap, settled run, model ACK và compaction end. Không thêm timer hay request trong vòng render; không tự gọi model hoặc chạy compaction.
- Process generation hiện có vẫn chặn phản hồi từ tiến trình cũ. Snapshot chỉ hiện khi đúng binding, session đã commit và kết nối đang Ready/Busy/Stopping.
- Usage revision chặn phản hồi stats cũ trong cùng process sau model ACK hoặc compaction; cả phản hồi lỗi đã lỗi thời cũng bị bỏ qua.
- Compaction start/end xóa estimate tokens/percent cũ, giữ window đã biết và tổng session. Stats nhận trong lúc compaction cũng không khôi phục estimate. Kết thúc compaction lấy snapshot mới từ PI.
- Model ACK bỏ snapshot/window cũ và lấy lại stats, state cùng Thinking capabilities. Không lộ window của model trước trong lúc chờ.
- Bootstrap chờ response usage trước khi commit session. Đóng/mở popup hay inspector không gửi prompt, tạo run hoặc sửa draft.

## Kiểm tra đã qua

```powershell
cargo fmt --all -- --check
cargo check --offline
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release --target-dir target/ui-review
cargo build --locked --release
```

**68 passed, 0 failed**; checkpoint F01 trước đó có 56 test. Mười hai test mới gồm:

- Sáu test parse/semantics, missing/null/malformed, zero/biên/vượt limit, clear estimate, layout/popup/phím và contrast.
- Năm live tests về binding/commit, stale/in-flight stats trong compaction, model ACK/window cũ, bootstrap/no render polling và stats đi qua Node process thật khi đổi model.
- Một app test về composer geometry, draft và keyboard behavior. Mở rộng session-transition tests hiện có để kiểm tra snapshot cũ không lộ sang session mới.

Các test egui kiểm tra **860 × 620**, **960 × 680**, **1440 × 900** trong cả hai theme: trigger/popup nằm trong viewport, popup ở trên composer, giữ chat geometry, Escape/Space và link inspector. Draft tiếng Việt được giữ nguyên; không tạo run. Contrast chữ cảnh báo đạt ít nhất **4.5:1** trên paper và canvas. Đây là kiểm tra shape/state tự động, không thay thế native visual/accessibility acceptance.

Node fixture `usage` báo tổng session **800.000** token nhưng context **190.000 / 200.000 = 95%**; đổi model fixture lần lượt trả estimate null, bỏ context/cost rồi trả lại dữ liệu đầy đủ. Test xác nhận refresh qua JSONL thật, không tự điền số thiếu và không tạo message. Fixture không dùng PI, credential, model API hoặc mạng.

## Native review thực tế

Đã kiểm tra không có GUI trước khi mở review artifact. Một cửa sổ live-disconnected được tạo: PID **20680**, HWND **1310824**, title **PI GUI - PI RPC**; process count là **1**. Không bấm Connect, không gửi prompt và không khởi động PI/model.

Lượt capture bị dừng bởi guard: `Review app is not foreground (handle=0, process=Idle). No input or capture performed.` Không gửi input, không chụp screenshot và không vượt foreground policy. Review process đã đóng nhẹ nhàng; process count sau cleanup là **0**. Wrapper fixture chuẩn bị ở `.local/` chưa được kết nối trong GUI. Chỉ test tự động đã dùng chế độ `usage` của `tests/fixtures/fake-pi.mjs` qua process.

Còn kiểm tra native ở cả hai theme và kích thước hẹp: tooltip/popup, Enter/Space/Escape, focus, link inspector, draft và các trạng thái disconnected/demo/connected. Còn real-PI regression cho usage sau compaction/đổi model. Live model/tool evidence ngày 1/12 và native singleton smoke F01 là các checkpoint lịch sử, không phải bằng chứng UI/live cho artifact F02. IME, Narrator/AccessKit, DPI và portable PI vẫn chưa nghiệm thu.

## Release artifact — checkpoint F02 lịch sử

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| `target/release/pi-harness-gui.exe` | 4.874.752 | `9ca0f8820eb77ba8a87b3fe7bfc0f4ecb89d7112b9cb9a2b82a3633976049096` |
| `target/ui-review/release/pi-harness-gui.exe` | 4.874.752 | `28c4c435c0665ef571bb98d0444012dbfd0ac1deb3d7465384fe12983b54b8a9` |

Hai artifact F02 khác checksum; chỉ review artifact được mở ở lượt native nói trên. Hai đường dẫn release và các launcher hiện dùng [F05 — tool timeline](TOOL_TIMELINE.md); các hash/bằng chứng trong bảng là lịch sử F02. Tại F02 tăng **40.448 bytes** so với mỗi artifact F01; không thêm dependency, font, worker hay runtime. Tại F02 không có benchmark CPU/RAM/startup/latency/GPU mới. Bằng chứng native cục bộ ở `.local/context-meter-native.json` không phải artifact được commit.

Xem [kế hoạch ship](FEATURE_SHIP_PLAN.md), [compatibility](COMPATIBILITY.md) và [số đo release](PERFORMANCE.md).
