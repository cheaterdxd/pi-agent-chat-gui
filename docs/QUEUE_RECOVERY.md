# F08 — Queue capability and manual recovery

**Sau review người dùng:** người dùng báo pass toàn bộ checklist 11 bước, gồm queue/clear/recovery/Restore/Stop; đã chỉ thêm vị trí biểu tượng Run & queue và nút Restore trước khi nhận xác nhận. F01–F08 được ghi nhận hoàn tất/nghiệm thu trong phạm vi checklist, với fallback F08 đã duyệt. Đây là user-reported manual review, không bổ sung log/screenshot, lượt agent chạy lại hoặc bằng chứng mới gắn checksum; không suy rộng sang controlled delivery races/full accessibility/platform acceptance. Xem xác nhận gốc và phạm vi ở [FEATURE_SHIP_PLAN.md](FEATURE_SHIP_PLAN.md). Các mục checkpoint/bằng chứng/giới hạn bên dưới phản ánh thời điểm trước review người dùng và được giữ nguyên.

Checkpoint kỹ thuật trước review người dùng **3/12/2026**, alpha **0.3.0**: **sẵn sàng review theo nhánh backend chưa hỗ trợ sửa từng tin**. F01–F08 đã có implementation/checkpoint trong phạm vi được duyệt; chưa chuyển thành nghiệm thu đầy đủ UI hoặc M0–M2. Đây là lát cắt cuối của [feature ship plan](FEATURE_SHIP_PLAN.md).

## Khả năng PI đã xác minh

Installed **PI 1.7.0** có 33 RPC command types. `steer` và `follow_up` nhận text; `queue_update` báo hai arrays string `steering` và `followUp`. Không có item ID, API edit/delete/move từng item hoặc định danh ổn định để loại bỏ race khi tin được giao cho agent.

Đã đối chiếu RPC types/mode, agent-session và tài liệu trong package cài trên máy. Probe thật trả `Unknown command: edit_queue` và `Unknown command: delete_queued_message`; pending count vẫn 3. `clear_queue` trả đúng hai steering duplicates `Duplicate 😀` và follow-up `Afterwards\r\n  exact`, sau đó pending count 0. Hai delivery modes PI báo là `one-at-a-time`; GUI không đổi chúng.

Nguồn/evidence:

- [Probe script](../scripts/probe-queue-capabilities.mjs); report `.local/queue-capabilities.json`, gồm package/source SHA-256, responses, events và exit code 0.
- **Đây là real installed-PI RPC**, trong cwd/agent directory riêng, offline, `--no-session`, không prompt/model/tool run hoặc thay đổi user config. Không được mô tả toàn bộ F08 là “không gọi PI”.
- Probe chỉ thực thi idle queues. Thời điểm delivery được đọc từ source: steering sau tool calls hiện tại, trước LLM call kế tiếp; follow-up khi không còn tool calls/steering. Chưa chạy delivery races bằng model thật.
- Không suy diễn API SDK của repo tham khảo thành RPC. Sửa/xóa/chuyển từng pending item tiếp tục hoãn tới khi backend có capability và identity phù hợp. Không silent clear/requeue.

Probe từ chối ghi đè report. Muốn kiểm tra một package/bản PI khác, chọn report mới, ví dụ:

```powershell
node scripts/probe-queue-capabilities.mjs "C:/path/to/@earendil-works/pi-coding-agent" .local/queue-capabilities-next.json
```

## Hành vi được bàn giao

**Run & queue** hiển thị lane **Steering / Follow-up** và text selectable/wrapping. Snapshot giữ thứ tự trong từng lane, duplicates, Unicode, CRLF và whitespace PI báo; không hứa một FIFO chung giữa hai lane. Thiếu lane hoặc có item không phải string thì bỏ toàn bộ snapshot malformed, giữ snapshot tốt trước đó. Đây là runtime display state, không tạo backend ID và không persist queue.

Để điều chỉnh bằng tay:

1. Chọn **Clear all & recover…** rồi đọc xác nhận. **Cancel** không gửi RPC. Thao tác clear tác động cả hai lane, không gọi abort; input đã được giao cho agent không thể thu hồi.
2. **Clear all & recover** gửi một `clear_queue`; chặn clear lặp khi đang chờ ACK, trong Stop hoặc session transition/loading/closing. Chỉ text PI thực sự trả về được thêm vào **Recovered input**. Không chép snapshot cũ sang recovery để đoán item nào đã được loại bỏ.
3. Snapshot hiện hành do `queue_update` sở hữu. ACK clear cũ không xóa một snapshot mới hơn đã tới trước ACK. Không optimistic clear, không tự gửi lại text.
4. **Restore to composer** lấy một recovered entry và nối vào draft hiện có, thêm một newline phân cách nếu draft không rỗng. Nội dung entry không bị trim hoặc deduplicate. Người dùng sửa text, chọn send mode và gửi rõ ràng. Recovery không đổi send mode hoặc khởi chạy task; entry trùng nhau vẫn là các entry riêng.

Recovered input vẫn dùng F03/schema 2 hiện có: lưu **text** trong GUI workspace, không giữ backend item ID/lane để replay. Lane chỉ thuộc snapshot đang pending; sau restore cần chọn mode có chủ đích. Composer send giữ quy tắc trim đầu/cuối đã có; tính “exact” ở queue/recovery là text đã gửi/PI trả, không hứa khôi phục whitespace mà composer đã trim trước khi gửi.

Clear thủ công bị PI từ chối chỉ báo lỗi, giữ run, queue và draft; không disconnect vì riêng lỗi command này. Clear trong **Stop** vẫn phải thành công trước abort. Không gửi abort sau clear rejection. Abort ACK không kết thúc run; `agent_settled` tiếp tục sở hữu settlement. Request IDs, generation và session-binding/barrier hiện có được giữ.

## Kiểm tra cuối

Trên Rust **1.100.1**, MSVC/Windows; minimum khai báo 1.89 chưa test riêng:

```text
cargo fmt --all -- --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked
cargo build --offline --locked --release
cargo build --offline --locked --release --target-dir target/ui-review
```

**141 passed, 0 failed, 1 ignored**. Ignored test là benchmark release 10.000 messages có chủ đích. Không benchmark mới trong F08. Không đổi dependency, font, workspace schema, worker hoặc thêm polling timer.

Năm regression tests mới so với F07 bao phủ:

- Typed snapshots: đủ hai lane, lane order, duplicates, exact Unicode/whitespace và reject malformed all-or-nothing.
- Real bridge + fake PI: clear giữ duplicates/CRLF, không stop run/replay, không ghi đè draft mới, chặn clear lặp, restore chỉ nối draft; Stop vẫn clear trước abort.
- Reducer race: tin đã giao không được “recover” từ cache, snapshot mới sống qua ACK cũ/duplicate ACK, routing theo bound session trong transition.
- Clear rejection: giữ pending text/recovery/draft; clear thủ công không disconnect; Stop không abort sau lỗi clear.
- Headless UI hai theme, rộng 280 pt: confirmation/Cancel thật, không gửi request khi cancel, chặn trong Stop/transition. Không thay native queue UI acceptance.

[Queue parser](../src/pi/queue.rs), [live reducer/UI/tests](../src/app/live.rs); log `.local/queue-recovery-tests.log`. Failed logs ban đầu được giữ riêng: một expected value chưa tính composer trim, một fixture dùng sai error key, và regression trước khi sửa clear rejection. Không dùng chúng làm evidence pass.

## Native checks trên đúng artifact cuối

- **10 native file-state cases**, 5 mỗi executable: fresh close/ACK; restart stable IDs/drafts/settings/pin/archive; backup recovery; schema-1 migration giữ original backup; demo isolation. Synthetic data/cwd riêng, không PI/model/input/capture/clipboard, max 1 GUI, còn 0 sau close. Reports `.local/queue-recovery-persistence-{standard,review}.json`.
- `.local/queue-recovery-ui.json`: **4 cases passed-keyboard-ocr** tại 860×620 — search/archive labels hiện diện; Ctrl+K mở palette; Enter ở no-results không đóng; search Settings mở action hiện có. Có Escape giữa các lượt. **Không test live queue controls.**
- `.local/queue-recovery-session-ui.json`: **3 cases passed-pointer-keyboard-ocr** tại 860×620 — tìm/xóa search; pin/archive; unpin/restore. Native demo memory-only, không PI/model/clipboard hoặc kiểm tra persisted metadata bằng UI.
- Mỗi lượt native UI kiểm tra owned path/PID/command line/no-child/readiness và foreground trước action, close nhẹ nhàng, không kill, không GUI/storage demo còn lại. Không bypass Windows foreground policy.
- Hai lần session harness ban đầu chưa đạt được giữ ở `.local/queue-recovery-session-ui-{initial-harness-failure,line-ocr-failure}.json`: wrapper chưa truyền x/y và OCR gộp hai nút. Đã sửa harness bằng word bounds, rồi chạy lại trên artifact cuối. Không sửa production từ click chưa xác nhận.

Các screenshots/OCR ở dataRoot của report; chưa có đánh giá trực tiếp appearance/contrast/fine clipping. OCR **không** thay thế nghiệm thu visual. Live queue pointer/keyboard/Copy, real-model delivery races, IME/Narrator/AccessKit/DPI, native transcript/Copy/focus đầy đủ và real-PI cross-restart vẫn mở. Các native pass mới thuộc **F08 executable**, không hồi tố thành pass trên F06/F07 binaries đã archive.

Candidate trước fix clear-error và evidence của nó nằm ở `.local/queue-recovery-before-clear-error-fix/`; không dùng thay artifact cuối.

## Artifacts và bàn giao

| Flavor | Executable hiện tại | Bytes | SHA-256 |
| --- | --- | ---: | --- |
| Standard | `target/release/pi-harness-gui.exe` | 5,165,568 | `e9c1bf7b5082b70c6620da97c3b334cbf6c3d221ee18fd0fa883d95cd794b610` |
| Review | `target/ui-review/release/pi-harness-gui.exe` | 5,165,568 | `ac9af0974ebf9f295daa404065050e9a08053185d4c4bca575258853957c9596` |

Mỗi bản tăng 2.560 bytes so với F07; đây là kích thước file, không phải performance measurement. F07 binaries/manifest đã giữ tại `.local/checkpoints/f07/`. F08 binaries/manifest được archive tại `.local/checkpoints/f08/` sau audit.

Audit `.local/queue-recovery-artifacts.json` kiểm tra hashes, 141/1 test log, 10 native persistence cases, cả hai native UI reports và real idle-PI probe riêng. Manifest ghi source/docs/helper hashes **tại final audit**, không phải build provenance được attestation. Không model/tool run hoặc benchmark mới. Không Git commit/public release.

**Kế hoạch tám chức năng đã hoàn tất ở mức sẵn sàng review**, với F08 theo fallback đã duyệt. Việc edit/delete từng backend item và những acceptance gaps trên vẫn được ghi mở; không có bước tự Connect/replay hoặc gate xin phép lặp lại.
