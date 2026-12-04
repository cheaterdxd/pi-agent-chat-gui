# Quản lý project và session

## Bổ sung sau F08 — sẵn sàng review

Đã triển khai theo yêu cầu người dùng: đổi tên session, chuyển session giữa project, xóa session/project khỏi GUI và import hội thoại PI có sẵn. Bản release mới ở `target/release/pi-harness-gui.exe`, **5.308.928 bytes**, SHA-256 `8557ddf281e44dfc0252e0754acb35da19dd1bb838078b2c4e8ddd675612acc3`. Có cả response header và Settings refinement trước đó. Đây là bản **sẵn sàng review**, chưa được user nghiệm thu; xác nhận F01–F08 không tự mở rộng sang các refinement này.

### Thao tác trong GUI

Trước rename/move/delete/import, **Stop** run đang chạy rồi **Disconnect PI**, đợi ngắt hoàn toàn. Các thao tác cũng bị chặn khi storage đang load/close hoặc read-only. App không tự Stop/Disconnect để thực hiện thay đổi. Hộp thoại chặn palette và gửi prompt; lỗi validation xuất hiện ngay trong hộp thoại.

- **Rename…**: right-click session hoặc mở **Session**. Tên là metadata GUI, tối đa 4096 bytes UTF-8, không rỗng/control character/xuống dòng. Tên tự đặt được giữ qua prompt đầu tiên và restart, kể cả tên chính xác `New session`; không đổi tên file hoặc metadata PI.
- **Move to project…**: chọn project đích. Chỉ đổi nhóm GUI; giữ ID, working folder gốc, PI reference, draft, recovered input, history, profile, pin/archive. Không áp dụng defaults của project đích cho session đã có.
- **Delete from GUI…**: xác nhận xóa session. Hộp thoại nêu số sessions/drafts/recovered items bị bỏ và nhắc copy text cần giữ. PI conversation files và working folders vẫn ở trên disk; copies có thể còn trong GUI backups. Xóa session cuối của project tạo một session trắng thay thế.
- **App settings > Projects > Delete project from GUI…**: xóa project cùng các session GUI của nó sau xác nhận. Phải giữ ít nhất một project. Active session và last-session references được sửa theo stable ID, không làm trộn draft của những session còn lại.
- **Import PI conversations…**: có ở sidebar live và Projects. Chọn project đích; mở dialog chưa scan. Chọn **Include known PI locations** và/hoặc nhập một **additional absolute directory**, rồi bấm **Scan locations**. Có thể tắt known locations để chỉ scan nguồn tự chọn. Lọc theo title/folder/date/path, chọn conversations qua các trang 30 kết quả, rồi **Import selected**. Selection giữ khi lọc/đổi trang; reference đã linked bị disable. Chỉ thêm reference/title/cwd, không đọc toàn bộ transcript vào workspace, không Connect hoặc bắt đầu task. Chọn session rồi **Connect PI** thủ công để nạp hội thoại.

Import giữ cwd từ header PI ngay cả khi khác folder project đích. File thiếu/inaccessible lúc Connect vẫn giữ reference và draft, không tạo hội thoại thay thế. Preview chỉ đổi metadata in-memory và không scan/import hội thoại thật. Archive/Restore vẫn là lựa chọn giữ session và draft, tách khỏi Delete.

### Discovery có giới hạn

Nguồn gợi ý gồm thư mục sessions GUI launcher và các location PI được suy ra từ `PI_CODING_AGENT_DIR`, `PI_CODING_AGENT_SESSION_DIR` hoặc home mặc định. Không thực thi helper PI có side effect tạo thư mục. Portable/custom installation có thể cần additional directory; đây không phải xác nhận portable compatibility.

Worker `pi-session-discovery` chỉ đọc metadata khi người dùng scan. Mỗi file đọc tối đa prefix 64 KiB và tail 64 KiB; tổng tối đa 128 MiB, 20.000 directory entries, 2.000 candidates và hai cấp thư mục con. Không theo symlink; canonical roots/path keys loại nguồn trùng/aliases, gồm extended UNC trên Windows. Header phải có cwd tuyệt đối và metadata hợp lệ; version nếu có phải là số nguyên 1–3. Title ưu tiên `session_info.name` gần cuối file, sau đó first user text trong cửa sổ đọc, rồi timestamp; không bảo đảm tìm được tên nằm ngoài hai cửa sổ metadata.

Khi chạm limit, chọn nguồn hẹp hơn và scan lại. Warning tối đa tám mục. Cancel đóng dialog và gửi cancellation best-effort; không join worker hoặc chờ filesystem trên UI thread, không hứa ngắt ngay một filesystem call đang block. Không scan thực tế các hội thoại user trong lượt implementation này.

### Schema 3 và migration

Workspace hiện là **schema 3**, thêm bool bắt buộc `title_locked` bên cạnh `pinned`/`archived`. Rename/import khóa tên. Session mặc định chưa đặt tên chỉ tự lấy tên từ prompt đầu tiên khi chưa khóa, rồi persist khóa. Schema 1/2 hợp lệ migrate all-or-nothing: infer khóa khi title khác `New session` hoặc có PI reference; schema 1 thêm pin/archive false, schema 2 giữ các cờ đó. Reject metadata/version/reference sai thay vì restore một phần. Decode không sửa file; commit qua worker giữ nguyên bytes schema cũ trong backup đầu tiên.

**GUI schema 1/2 cũ không mở được workspace đã lưu schema 3.** Backup là bản commit trước đó và có thể tiếp tục được thay ở lần save sau, không phải lịch sử vĩnh viễn. Restore vẫn disconnected; transcript/queue/catalog/runtime không persist. Xem [ownership, plaintext, worker và recovery](GUI_PERSISTENCE.md).

### Kiểm tra bản bổ sung

- Fmt/check, offline locked strict Clippy/all-targets, **164 passed, 0 failed, 1 benchmark ignored**, và locked offline standard release build qua. Thêm 18 regressions so với Settings: graph/active/last-session repair, giữ ID/draft/cwd/history, guards/stale IDs, atomic/deduplicated import, title locking/live event/restart, strict migrations và discovery bounds/path aliases.
- Headless egui tests cover light/dark, 480×620 và 1440×900 management dialogs, xác nhận delete/Cancel, rename error/Save, modal palette/submit guards, pagination/filter/selection và explicit-source validation. Chỉ dùng fixtures synthetic; không scan dữ liệu PI thật hoặc gọi model.
- **Sáu native synthetic persistence cases** pass trên hash release ở trên: fresh close ACK; restart IDs/Unicode/drafts/settings/flags; corrupt-primary recovery; schema-1 migration/original backup; schema-2 migration/original backup; demo isolation. Không input/capture/clipboard/PI/model; tối đa một GUI và không còn GUI sau close.
- **Ba native demo pointer/keyboard/OCR cases** pass ở 860×620: rename/Save, move/Cancel, delete/Cancel. Không clipboard/PI/model hoặc demo storage. Lượt đầu dừng vì selector OCR trùng nhãn Rename; giữ report thất bại và report retry đã sửa harness. Không coi đây là native move/delete commit, live import hoặc direct visual acceptance. PNG/OCR đã lưu, nhưng lượt này không xem được pixel qua công cụ đọc ảnh.
- Chưa test mới real-PI import/resume/model, full native visual/focus/IME/accessibility/DPI, portable PI, Rust 1.89 hoặc performance; Rust 1.100.1 là toolchain đã dùng. Không dependency/font/runtime mới, Git commit hoặc public release.

`.local/session-crud-artifacts.json`; logs riêng `.local/session-crud-{clippy,tests,build}.log`, native storage report `.local/session-management-crud-persistence-standard.json`, UI reports `.local/session-crud-ui.json` và `.local/session-crud-ui-retry.json`. Settings binary/receipt trước đó được giữ ở `.local/checkpoints/settings-layout/`; response-header review và F07/F08 artifacts/reports/manifests được đối chiếu riêng.

**Thiếu sót audit:** log test thô F07 ở `.local/session-management-tests.log` đã bị ghi đè do trùng tên trong lượt mới, trước khi phát hiện xung đột; chưa khôi phục được bản gốc có hash `50d37031d65b208504a148a4d85874197c79b1c760f804e277fe3918fd5220e8`. Log mới đã chuyển sang tên `session-crud-tests.log`. Không dùng nó làm bằng chứng cho F07; F07 binaries, manifests và persistence reports vẫn được giữ. Chi tiết này được ghi trong receipt mới, không sửa manifest lịch sử để che lệch hash.

### Checklist review thủ công

1. Dùng đúng GUI data root đang dùng; lưu/copy draft cần giữ trước khi nâng cấp. Mở bản release mới, kiểm tra **PI disconnected** và schema-3 migration/backup trong Local data.
2. Đặt tên session chưa gửi prompt, kể cả `New session`; gửi prompt chỉ khi muốn chạy PI, rồi restart và kiểm tra tên còn nguyên. Tên GUI không đổi tên hội thoại trong PI CLI.
3. Có hai project với folder khác nhau; move session có draft sang project kia, kiểm tra working folder gốc/PI reference/draft vẫn giữ và project nguồn có blank session khi cần.
4. Mở Delete session/project, kiểm tra counts và Cancel. Chỉ xác nhận trên dữ liệu thử; kiểm tra session thay thế, last-project guard và active session còn hợp lệ. PI files/folders vẫn còn.
5. Import: thử chỉ additional source, scan/lọc/đổi trang/chọn nhiều/Cancel; scan lại và import file thử, không trùng reference. Kiểm tra original cwd, không auto Connect/run, restart vẫn disconnected. Khi chủ động Connect, dùng cấu hình trust/read-only phù hợp.
6. Kiểm tra modal bằng keyboard, light/dark và cửa sổ hẹp; Settings/header refinements trước đó vẫn cần review riêng.

## F07 — checkpoint lịch sử

Checkpoint **3/12/2026**, live RPC alpha 0.3.0: **sẵn sàng review**, chưa nghiệm thu đầy đủ native UI. F07 artifacts/manifest đã archive; [F08](QUEUE_RECOVERY.md) là checkpoint hiện tại, hoàn tất lượt implementation theo [kế hoạch ship](FEATURE_SHIP_PLAN.md).

**Regression bổ sung trên final F08 artifact:** native demo 860×620 search/xóa search, pin/archive và unpin/restore được pointer/keyboard/OCR xác nhận trong ba cases; có thêm bốn palette/session-label cases. Không PI/model/clipboard/GUI còn lại. Đây là bằng chứng cho F08 hash, không hồi tố F07, không kiểm tra live status/persistence bằng UI hoặc nghiệm thu visual/IME/accessibility. Reports và checksum ở [F08](QUEUE_RECOVERY.md).

Sidebar có **Find sessions…**, tìm Unicode không phân biệt hoa thường trong title/folder của project hiện tại. Search bao gồm archived sessions; **Show archived** mở danh sách archived khi query trống. Active session luôn được giữ trong danh sách khi không lọc. Pinned sessions đứng đầu bằng stable presentation sort, không reorder vector đang bind PI.

Right-click session để **Pin/Unpin** hoặc **Archive/Restore**. Các nút này cũng có trong **Session** để truy cập bằng bàn phím. Archive chỉ đổi metadata GUI: giữ draft, ID và PI reference; không xóa file, không disconnect/stop run. Mở archived session không tự restore/unarchive. Palette Ctrl+K vẫn tìm được và ghi nhãn Pinned/Archived.

**Running/Stopping** theo run binding hiện tại; demo ghi Simulating. **Error** phản ánh connection fault hoặc lỗi assistant/tool trong run mới nhất đã đọc; run mới reset error. **Unseen** được đặt khi assistant result/tool error/connection error đến, chỉ clear sau khi transcript latest thực sự render foreground, không có settings/Session/palette/dialog che. Reading mode và cửa sổ background giữ unseen. Các trạng thái này ở runtime, không phải nhiều agent chạy đồng thời hoặc unread đồng bộ giữa các app.

## Storage và migration

Workspace hiện là **schema 2**, thêm hai bool bắt buộc `pinned` và `archived` trên mỗi session. Schema 1 hợp lệ được migrate toàn bộ trong memory với hai cờ false; không sửa file lúc decode. Commit tiếp theo dùng cùng worker/lock/revision/atomic-replace và backup để giữ commit schema 1 gốc. Schema 2 thiếu cờ, schema 1 gắn field mới, unknown/future versions hoặc invalid references đều bị từ chối thay vì restore một phần.

Bản GUI cũ chỉ hiểu schema 1 sẽ từ chối schema 2; không dùng bản cũ để downgrade workspace. Giữ bản backup trước migration nếu cần quay lại. Draft/recovered/backup vẫn plaintext. Restore disconnected; không gọi PI/model hoặc tạo file thay cho missing `pi_file`. Query/show-archived/unseen/error không persist.

## Verification

- **136 passed, 0 failed, 1 benchmark ignored**. F07 thêm sáu regressions cho migration strict, pin/archive/search qua reorder, roundtrip stable IDs/drafts, runtime exclusions, busy guards, bound lifecycle/unseen và headless hai theme/narrow Session controls.
- `cargo fmt --all -- --check`, offline locked strict Clippy/all-targets và hai offline locked release builds qua trên Rust 1.100.1. Minimum khai báo 1.89 chưa test riêng.
- Hai artifact đều qua **năm native synthetic persistence cases**: fresh close ACK; restart IDs/Unicode/drafts/settings/pin/archive; corrupt-primary recovery; schema-1 migration và original backup hash; demo isolation. Không PI/model, input/capture/clipboard; max một GUI, zero sau close.
- Native keyboard/visual/accessibility/IME/two-theme/DPI và real-PI restart acceptance chưa thực hiện cho F07. Headless geometry và file-state smoke không thay các kiểm tra này. Không benchmark mới.

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| `.local/checkpoints/f07/standard/pi-harness-gui.exe` | 5.163.008 | `6afb37df040bce4b71777953fe1ebd126e3a0bd9a859feaf4f882459923d654c` |
| `.local/checkpoints/f07/review/pi-harness-gui.exe` | 5.163.008 | `ed4b61b4e9ccf521ba22f9960984560b361fb9967579ee804f6ef98ef5bdeaeb` |

Evidence lịch sử: `.local/session-management-persistence-{standard,review}.json` và `.local/session-management-artifacts.json`. Raw test log cũ được manifest ghi nhận nhưng đã bị ghi đè do trùng tên ở lượt CRUD bổ sung; xem thiếu sót audit phía trên. Các số test/checkpoint F07 là kết quả lịch sử, không suy từ log CRUD mới. +34.304 bytes/bản so F06; không đổi dependency/font/worker. F06 artifacts/manifest được hash-verify tại `.local/checkpoints/f06/` trước overwrite. Audit-time hashes không phải attested build provenance. Chưa Git commit/public release.
