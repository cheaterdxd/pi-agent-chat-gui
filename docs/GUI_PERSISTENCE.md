# F03 — Lưu draft và metadata GUI

**Hiện tại — bổ sung quản lý/import sau F08:** workspace dùng **schema 3**, thêm `title_locked` để giữ tên đã đặt/import qua prompt đầu và restart. Schema 1/2 migrate strict/all-or-nothing; bản commit gốc được giữ nguyên bytes trong backup đầu tiên. Schema 1 thêm pin/archive false; schema 2 giữ organization. GUI cũ chỉ hiểu schema 1/2 không mở được dữ liệu đã lưu schema 3. Backup chỉ là commit trước đó, không phải bản migration lưu vĩnh viễn. Unseen/error/search/transcript/queue vẫn runtime-only. [Quản lý, import, migration và evidence hiện tại](SESSION_MANAGEMENT.md).

Bản release bổ sung có **164 test pass/1 ignored**, strict checks/build và sáu native synthetic persistence cases pass, gồm cả schema-1/schema-2 migration và original-backup hash. Report `.local/session-management-crud-persistence-standard.json` gắn hash `8557ddf281e44dfc0252e0754acb35da19dd1bb838078b2c4e8ddd675612acc3`. Không PI/model hoặc dữ liệu user trong các smoke; restore disconnected. Rename/move/delete/import yêu cầu PI ngắt hoàn toàn và storage writable; chỉ sửa GUI metadata/reference, không sửa/xóa PI file hoặc working folder. Import chỉ scan khi bấm Scan locations, không auto Connect/run. Phiên bản bổ sung sẵn sàng user review; phần F03/schema 1 bên dưới là bằng chứng lịch sử.

Checkpoint **2/12/2026**, live RPC alpha **0.3.0**: **sẵn sàng review**, chưa nghiệm thu đầy đủ native UI. Source cuối F03 đã qua fmt, strict Clippy, **94 test**, hai locked release builds và native persistence smoke trên cả hai artifact F03. Lượt native visual/keyboard F03 bị foreground guard chặn; không gửi input hoặc chụp screenshot.

**Báo cáo checkpoint lịch sử:** hai đường dẫn release hiện dùng [F05 — tool timeline](TOOL_TIMELINE.md), 124 test qua/1 ignored, 5.095.424 bytes mỗi artifact. F05 đã chạy lại đủ bốn case native persistence trên cả hai hash mới; native UI bị LockApp chặn trước input/capture, chưa native tool Copy/visual pass. Partial F04a OCR không hoàn tất save/error/close UI hoặc real-PI resume còn thiếu của F03. Schema version 1 không lưu reading state/message IDs/layout cache.

## Dữ liệu và ownership

**Bổ sung clipboard ảnh:** [ảnh trong composer](COMPOSER_IMAGES.md) chỉ được giữ ở RAM theo session, không thêm trường vào schema 3. PNG/base64, thumbnails và trạng thái chuẩn bị clipboard không vào `workspace.json`, backup hoặc recovered text; đóng/crash phải paste lại ảnh. Text draft vẫn được lưu theo cơ chế bên dưới. Sau prompt acceptance, PI sở hữu ảnh trong transcript. Automated snapshot serialization/restore kiểm tra ranh giới này; visible native image/restart review còn mở vì Windows LockApp chặn trước input/clipboard/capture.

Live mode lưu dữ liệu GUI mặc định tại `%LOCALAPPDATA%\PI-GUI\gui\workspace.json`. **App settings > Local data** hiển thị đường dẫn thực tế, trạng thái và lỗi lưu. Có thể chọn thư mục riêng:

```powershell
.\target\release\pi-harness-gui.exe --gui-data-dir "D:\PI GUI data"
```

Chỉ nhận một đường dẫn tuyệt đối. Tham số này đổi nơi lưu metadata GUI, không đổi thư mục hội thoại, auth hoặc cấu hình PI. `--demo` bỏ qua storage, kể cả khi truyền `--gui-data-dir`; ví dụ mô phỏng vẫn chỉ ở memory và không đọc/ghi workspace thật. Singleton Windows vẫn áp dụng chung giữa live/demo và các thư mục dữ liệu.

Schema JSON UTF-8 version **1 tại checkpoint F03** lưu các trường nền dưới đây; schema 3 hiện tại bổ sung `pinned`, `archived` và `title_locked` theo mô tả trên:

- Projects: ID ổn định, tên, folder, tên example profile mặc định và ID session xem gần nhất.
- Sessions: ID ổn định, project ID, title, folder riêng, tên example profile, PI file reference, draft và recovered input.
- Active session ID; appearance, trạng thái sidebar, PI executable selector và hai connection choices read-only/skip-project.

Không lưu transcript/messages/tools, draft image payloads/thumbnails, queue, usage/cost, model catalog, credentials, provider configuration hoặc runtime state. Tên example profile chỉ là metadata; template GUI không được áp dụng cho live PI. Nếu example profile đã lưu không còn tồn tại, app dùng Development và báo notice.

**Draft và recovered input là plain text, không mã hóa.** `workspace.json.bak` và file quarantine cũng có thể chứa draft. Trước khi chia sẻ dữ liệu/debug backup, kiểm tra nội dung. Không có retention/secure deletion hoặc cơ chế mã hóa trong F03.

## Restore và lưu

- Startup đọc/validate ở worker; loading screen chặn tương tác và Connect đến khi hoàn tất. Restore all-or-nothing: schema, IDs, references, paths hoặc text không hợp lệ không được áp dụng từng phần.
- ID độc lập với vị trí vector và tên file PI; reorder projects/sessions không làm trộn draft hoặc last-session reference.
- Sau restore PI luôn disconnected. Người dùng phải chọn **Connect PI** để nạp hội thoại từ PI. Không tự gửi prompt, replay queue, tiếp tục task hoặc thực thi tools.
- Nếu PI conversation file đã lưu bị thiếu/inaccessible, explicit Connect báo lỗi và giữ draft/reference; không tạo replacement conversation âm thầm. Tại F03 chưa có browser/import; bản bổ sung hiện tại có import reference thủ công như mô tả trên.
- Debounce **350 ms**, có deadline **2 giây** khi gõ liên tục. Chuyển session/project và normal close flush snapshot hiện tại; live prompt acceptance, title/session-file updates, recovered input và extension editor text cũng đánh dấu thay đổi GUI.
- Normal close chờ ACK của revision mới nhất bất đồng bộ. ACK cũ không thể đánh dấu draft mới là đã lưu. Khi lỗi hoặc chờ lâu có **Retry saving**, **Keep app open**, **Close without waiting for save**; lựa chọn cuối có thể bỏ phần chưa ghi xong. Đóng trong startup phải lưu state được restore, không lưu workspace mặc định tạm.
- Crash/force-stop chỉ khôi phục được lần commit hoàn chỉnh gần nhất; không bảo đảm những ký tự chưa flush. Deadline không phải cam kết durability hoặc benchmark latency.

Giới hạn: file tối đa **16 MiB**; draft và mỗi recovered entry tối đa **1 MiB UTF-8**, không chứa NUL; 1–1024 projects, 1–10000 sessions và tối đa 1024 recovered entries/session. Vượt giới hạn sẽ báo lỗi, không truncate text hoặc âm thầm bỏ entry. Snapshot trong memory vẫn cần được copy/giảm kích thước trước khi retry.

## Bảo vệ bản lưu

Một worker `gui-workspace` sở hữu filesystem I/O, lock và writes. Mailbox bounded chỉ giữ pending snapshot mới nhất; revision cũ không thể thay revision mới. UI không chờ disk I/O, kể cả lúc close.

`workspace.lock` dùng kernel-managed file lock; file còn lại sau crash không giữ khóa. Mỗi commit kiểm tra primary có đổi bên ngoài hay không, ghi backup của bản primary đã biết, rồi thay primary. File tạm được tạo bằng `create_new`, ghi đầy đủ và `sync_all` trước same-volume replace. Windows dùng `MoveFileExW`; chỉ retry lỗi access/sharing `5`, `32`, `33`, cách nhau 5 ms, tối đa 100 ms mỗi replace, trên worker. Đây là giới hạn retry, không phải số đo hiệu năng.

| Tình huống | Hành vi / cách xử lý |
| --- | --- |
| Primary thiếu hoặc JSON/schema invalid nhưng đọc được, backup hợp lệ | Restore backup; primary hỏng được giữ nguyên bytes trong `workspace.corrupt-<id>.json`; có notice và không replay PI request |
| Không có primary và backup | Tạo workspace GUI mới từ cwd; không kết nối PI |
| Unsupported version | Giữ file nguyên trạng và disable saving; dùng app tương thích hoặc khôi phục backup đã biết; không downgrade |
| Invalid data không có backup hợp lệ, read/lock error hoặc file vượt read limit | Giữ dữ liệu gốc và disable saving; copy draft hiện tại, sửa quyền/khôi phục dữ liệu rồi mở lại |
| Ghi thất bại / sharing denial kéo dài | Báo lỗi, giữ primary đã commit và draft trong memory; bỏ nguyên nhân rồi retry |
| Primary bị sửa ngoài app | Saving thất bại để bảo vệ file ngoài; copy draft hiện tại rồi mở lại để reload, không overwrite âm thầm |

Recovery không tự lấy file `.tmp` chưa commit. `.bak` là một bản trước đó, không phải lịch sử nhiều phiên bản. Kiểm tra external edit bảo vệ thay đổi quan sát được; không phải giao thức đồng bộ với writer ngoài app. Chưa có nghiệm thu power-loss hoặc filesystem/network-drive matrix. Schema-1/2 migration lên 3 có regression và native synthetic evidence riêng ở phần cập nhật trên.

## Kiểm tra đã chạy

Trên Windows x64, `rustc 1.100.1 (20ddd0171, 2026-11-25)`:

```powershell
cargo fmt --all -- --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked
cargo build --offline --locked --release
cargo build --offline --locked --release --target-dir target/ui-review
```

Tất cả qua; **94 passed, 0 failed**. Đã kiểm tra **80 local Markdown links/anchors trong 16 file**, không có link lỗi. `rust-version = "1.89"` là minimum khai báo; toolchain 1.89 chưa được cài/chạy trong checkpoint này. Không báo minimum-version validation đã qua.

Có **26 test mới** so với F02 (68 → 94), gồm schema/extra-fields/IDs/paths/NUL/size; worker coalescing/revision; commit/backup/external change; sharing denial + retry và concurrent readers Windows; process crash/lock release; restore all-or-nothing/reorder/disconnected; continuous typing/close-after-typing/late ACK; retry/keep-open/close-without-waiting; missing PI file/demo isolation; live metadata không sao chép PI history. Các thao tác UI trong egui tests là automated checks, không thay native Windows review. Node fixture cần Node trên PATH; không gọi model/network.

### Native persistence smoke

Trước mỗi launch/build đã kiểm tra không có GUI đang chạy. Script dùng cwd và `--gui-data-dir` synthetic riêng dưới `.local`, không sửa workspace/PI/auth/config thật, không nhập liệu hoặc chụp screenshot:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/test-gui-persistence.ps1 `
  -Executable .\target\release\pi-harness-gui.exe `
  -Report $env:TEMP\pi-gui-persistence-native.json
powershell -ExecutionPolicy Bypass -File scripts/test-gui-persistence.ps1
```

Cả standard và review đều **passed** đủ bốn case:

1. `fresh-start-and-normal-close`: fresh cwd, workspace mới và ACK final revision khi đóng.
2. `restart-stable-ids-cwd-unicode-drafts-and-settings`: hai projects/ba sessions, stable IDs, draft tiếng Việt nhiều dòng, recovered input/settings và PI reference còn nguyên sau restart/close; không tạo PI file thiếu.
3. `native-backup-recovery-and-corrupt-file-preservation`: backup được restore, primary hỏng giữ nguyên bytes.
4. `demo-storage-isolation`: sentinel workspace không thay đổi, không có file GUI mới trong data dir demo.

Cả hai report xác nhận `noPiOrModelCalls = true`, `maxGuiProcessCount = 1`, `remainingGuiProcesses = 0`. Báo cáo cục bộ là `.local/gui-persistence-native-standard.json` và `.local/gui-persistence-native.json`; không commit synthetic data/report/build output.

Script chờ `WaitForInputIdle(8000)` sau khi có window handle, trước khi gửi close. Các lần thất bại trước đó do harness đóng trước khi native message loop sẵn sàng; thử nghiệm production `workspace_continue_close` đã bị loại bỏ. Smoke cuối dùng source không có patch chẩn đoán này. Timeout chỉ là safeguard, không phải benchmark startup/close.

### Native UI review còn mở

Đã mở review artifact cuối với synthetic disconnected workspace riêng. Foreground guard trả: `Review app is not foreground (handle=0, process=Idle). No input or capture performed.` Không gửi input, không chụp screenshot, không bypass foreground policy. Process review đóng gracefully; **0 GUI** còn lại; không PI/model/child process. Bằng chứng cục bộ: `.local/gui-persistence-ui.json`.

Smoke file-state chứng minh native startup/storage/close/restart, không chứng minh text đang vẽ trong composer, keyboard/focus, save warning layout, DPI, accessibility, real-PI resume hoặc power-loss durability. Còn review native light/dark, draft/session switch và các close/error actions, IME/Narrator/AccessKit/DPI; real-PI regression có nội dung sau restart là bài riêng. F01/F02 giữ trạng thái sẵn sàng review, không tự chuyển sang đã nghiệm thu.

## Artifact cuối

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| `target/release/pi-harness-gui.exe` | 5.040.640 | `239e368af8c5a5ea1750ea9e64ae34d69e77440ddf8f5e1fc0b8f9616e3b0421` |
| `target/ui-review/release/pi-harness-gui.exe` | 5.040.640 | `c41ed6977c4afdacd1231747754c09e06f95333f54ef0250f2b4756a5db9332c` |

Hai artifact F03 khác checksum; native smoke riêng xác nhận đúng từng hash trên. Bản review cũ chứa thử nghiệm close và các hash trước lần build cuối không phải evidence bàn giao. Tại F03 hai launcher dùng standard artifact trong bảng; hiện chúng dùng [artifact F05](TOOL_TIMELINE.md). Tăng **165.888 bytes** so với mỗi F02 artifact. F03 thêm serde derive, Windows filesystem API và một storage worker; không thêm runtime/frontend/font. Tại F03 không có CPU/RAM/startup/latency benchmark mới, Git commit hoặc public release.

[F04a — scroll intent/anchors/Jump](TRANSCRIPT_READING.md) và [F04b — bounded layout cache/phép đo release](TRANSCRIPT_PERFORMANCE.md) đã sẵn sàng review ở các checkpoint sau. [F05 — tool timeline](TOOL_TIMELINE.md) nay cũng sẵn sàng review; tiếp theo F06 theo [kế hoạch ship](FEATURE_SHIP_PLAN.md); F01–F05 chưa được chuyển sang đã nghiệm thu. Xem [compatibility](COMPATIBILITY.md) và [số đo release](PERFORMANCE.md).
