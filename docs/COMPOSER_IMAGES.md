# Dán ảnh vào composer

**Checkpoint hiện tại: đã sửa giới hạn transport và kiểm tra offline, sẵn sàng user review.** 213 test qua, một benchmark ignored; fmt, strict all-targets Clippy, locked release build và font check qua. Request, extension response, inbound reader và bước chuẩn bị `@file` dùng chung giới hạn JSONL 8 MiB; đã bỏ chốt 1 MiB khiến command lớn bị từ chối muộn và đóng kết nối. Chưa nghiệm thu thao tác clipboard trên cửa sổ native hoặc gửi ảnh tới model thật. Lượt native review trước bị Windows `LockApp` chặn trước input, clipboard và capture; cửa sổ thử nghiệm đã đóng gracefully. Lượt sửa transport này chưa chạy native review mới.

## Cách dùng

1. Trong live mode, copy một ảnh hoặc chụp vùng màn hình vào clipboard.
2. Đặt focus trong ô **Message agent**, nhấn **Ctrl+V**, hoặc bấm nút **Paste image from clipboard** cạnh send mode.
3. Kiểm tra thumbnail và kích thước ảnh; dùng nút **Remove image N** để bỏ từng ảnh. Có thể dùng bàn phím tới nút rồi Enter. Khay cuộn ngang khi cần.
4. Kết nối PI, chờ idle, chọn **New task** rồi **Send to PI** hoặc **Ctrl+Enter**. Có thể gửi ảnh kèm text hoặc chỉ ảnh. Model/provider được chọn phải có khả năng nhận ảnh.

Text clipboard tiếp tục dùng đường paste text hiện có. Windows chỉ chặn Ctrl+V không kèm Shift/Alt khi clipboard có định dạng ảnh và composer đang focus; giữ phím không tạo nhiều yêu cầu. Chuyển focus, mở Settings/palette/dialog hoặc IME composition không được biến paste ở ô khác thành attachment. `--demo` không đọc clipboard ảnh hoặc gửi ảnh tới PI.

Ảnh thuộc draft của session nhận yêu cầu paste. Nếu đổi session trong lúc worker đang chuẩn bị, kết quả về session ban đầu; nếu session đã bị xóa thì bỏ kết quả. Send của session đó chờ hoàn tất chuẩn bị; draft ở session khác vẫn dùng được.

## Giới hạn và dữ liệu

- Tối đa **4 ảnh / 4 MiB PNG tổng cộng** cho mỗi draft. Mỗi ảnh cũng giới hạn 4 MiB PNG.
- Tối đa **16 ảnh / 16 MiB PNG tổng cộng** trong các draft của GUI. Đây là giới hạn PNG, không phải toàn bộ RAM: base64, pixels tạm và textures có thêm chi phí.
- Toàn bộ record gửi có giới hạn **8 MiB**, tính UTF-8 JSON đã serialize, request ID, text/file context, ảnh base64 và LF kết thúc. Hằng chung là `pi::MAX_JSONL_RECORD_BYTES`. Base64 tăng kích thước PNG khoảng một phần ba; 4 MiB PNG không đồng nghĩa 4 MiB record. Nếu vượt ngưỡng, từ chối trước enqueue, giữ nguyên draft/ảnh và kết nối để người dùng rút gọn rồi Send lại.
- Mỗi cạnh không quá 8192 pixels và dữ liệu RGBA giải mã không quá 32 MiB. Các giới hạn áp dụng sau khi thư viện clipboard trả ảnh.
- Worker đọc clipboard, encode PNG/base64 và tạo thumbnail tối đa 136×88, giữ tỷ lệ. Payload gửi giữ kích thước/pixels gốc; thumbnail không thay ảnh gửi đi.
- **Ảnh trong draft chỉ ở RAM, mất khi đóng hoặc crash GUI.** Khay ảnh luôn có nhắc nhở. Workspace schema vẫn là 3; `workspace.json`, backup và recovered text không chứa PNG/base64 của draft. Sau restart cần paste lại ảnh, kể cả khi text đã được khôi phục.
- Sau khi PI nhận prompt, PI sở hữu transcript và việc lưu nội dung ảnh theo cơ chế của PI. GUI không sửa hoặc tạo bản transcript thay thế.

Không hỗ trợ paste đường dẫn/file từ Explorer như một image attachment, drag-and-drop, chọn file ảnh, queue/steer/follow-up có ảnh hoặc xem lại full-size ảnh đã gửi. Transcript hiện hiển thị số ảnh; không render lại các image blocks từ PI thành thumbnail trong history.

## Gửi, lỗi và retry

RPC gửi `prompt.images` với từng block `{"type":"image","data":"<base64 PNG>","mimeType":"image/png"}`; ảnh không bị thay bằng tên file hoặc mô tả text. Chỉ **New task** khi PI idle nhận ảnh; các lựa chọn chưa hỗ trợ báo notice và giữ draft.

ACK thành công chỉ gỡ các image IDs nằm trong prompt được chấp nhận. Ảnh được paste thêm trong lúc chờ ACK vẫn còn. ACK không kết thúc run: `agent_settled` vẫn sở hữu completion. Nếu PI từ chối hoặc transport chết trước acceptance, giữ ảnh chưa chấp nhận và chuyển text đã submit sang recovered input để người dùng tự Restore/retry. Không tự replay prompt, ảnh hay queue. Nếu provider báo lỗi sau khi PI đã chấp nhận prompt thì ảnh đã thuộc hội thoại PI; không coi đó là draft chưa gửi.

Delete session/project chỉ xóa draft ảnh runtime cùng metadata GUI sau xác nhận có nêu số ảnh chưa gửi; không xóa PI transcript hoặc working folder.

## Mã nguồn và kiểm tra

- `src/image_paste.rs`: worker/channel hữu hạn, clipboard, PNG/base64, thumbnail và giới hạn ảnh.
- `src/app/composer_images.rs`: draft theo session, kết quả bất đồng bộ, bounds toàn GUI và khay ảnh.
- `src/single_instance/windows.rs`: subclass Ctrl+V theo focus, bounded request, repaint và teardown. Subclass ID riêng theo allocation; không import `GetWindowSubclass`, API không có trong `comctl32.dll` đang dùng ở môi trường kiểm tra.
- `src/app/live.rs`: validation, actual `prompt.images`, acceptance và recovery.
- `src/pi/mod.rs` và `src/pi/transport.rs`: hằng giới hạn record dùng chung, validation trước enqueue và reader có cùng cách tính framing.
- `src/app/transcript.rs`: marker số ảnh từ live/history PI content.

Đã qua:

```powershell
cargo fmt --all -- --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked
cargo build --offline --locked --release
node scripts/check-ui-fonts.mjs
```

213 passed, 0 failed, 1 ignored. Tests dùng PNG tổng hợp và fake PI process, không credentials/model/network. Regression transport mới xác nhận request/extension response đúng 8 MiB tới fixture, vượt một byte bị từ chối mà kết nối vẫn dùng được, inbound LF/CRLF tính cả framing, file context và PNG tổng hợp trên 1 MiB được giao nguyên nội dung. Prompt kèm ảnh vượt ngưỡng giữ draft/ảnh và cho retry thủ công. Coverage image còn gồm payload PNG/base64 thực trong RPC, ảnh-only/title, rejection/crash/manual recovery, Send trong lúc prepare, ACK chỉ gỡ ảnh đã submit, session switch/delete/stale result, bounds, aspect ratio/pixels gốc, focus/overlay guards, hai theme và layout 860×620/1440×900, remove bằng Enter. Snapshot serialization/restore kiểm tra không lưu payload hoặc trạng thái clipboard, restore disconnected. Hidden Win32-window regression kiểm tra focus invalidation và teardown; không thay nghiệm thu clipboard/UI visible.

Artifact release sau sửa transport: `target/release/pi-harness-gui.exe`, **5.614.592 bytes**, SHA-256 **`44763b4083425bbbc0d9fe6a8a39ea26634b666d60a1240d3456f473586d30b2`**. Build thành công; chưa launch native hoặc gửi tới provider với artifact này.

Lượt native review image trước dùng bản copy **5.617.152 bytes**, SHA-256 **`7ed489a01eca6c7a296c628c367a6393d02f2c784dcbe1526c5d53b4ff4574b4`**, synthetic workspace và GUI storage riêng; chưa Connect PI trước khi foreground guard chặn. Không process GUI còn lại sau lượt đó, không đọc/thay clipboard hoặc chụp screenshot. Local logs/report nằm dưới `.local`, không commit. Review executable cũ trong `target/ui-review` cũng không phải artifact sau sửa transport.

## Review còn mở

- Windows unlocked: Ctrl+V từ screenshot/image, paste text, clipboard hỗn hợp, focus ngoài composer/overlay/IME, nhiều ảnh/remove, light/dark và cửa sổ hẹp.
- Visible native session switch trong lúc prepare, Send/ACK/rejection/crash, đóng/mở lại xác nhận text còn và ảnh draft mất. Các nhánh này hiện có automated evidence; chưa có visible native acceptance mới.
- PI thật với model nhận ảnh: ảnh-only, ảnh kèm text, resume/history và lỗi provider. Fixture delivery không chứng minh provider compatibility.
- Native accessibility/AccessKit/Narrator, high-DPI/GPU/máy sạch, portable PI và Rust minimum vẫn là các kiểm tra riêng.

Xem [compatibility](COMPATIBILITY.md), [ownership/lưu draft](GUI_PERSISTENCE.md) và [autocomplete/file context](COMPOSER_AUTOCOMPLETE.md).
