# F05 — Tool timeline rõ thông tin

Checkpoint **3/12/2026**, live RPC alpha **0.3.0**: **sẵn sàng review**, chưa nghiệm thu đầy đủ native UI. **124 test qua, 0 lỗi, 1 benchmark ignored**; fmt/check/strict offline Clippy và hai locked release builds qua. Hai artifact mới đều qua bốn case native synthetic persistence. Không gọi PI/model thật.

## Hành vi

- Mỗi tool có hàng đóng mặc định: tên tool, file/lệnh hoặc đối số tóm tắt, trạng thái, thời gian PI báo khi đủ chỗ và nút **Copy output**. Tên/path/lệnh bị ellipsis theo chiều rộng; status và Copy được chừa chỗ trước. Hover tên hiển thị lại summary đã giới hạn, input đầy đủ nằm trong chi tiết.
- Summary được tạo khi nhận input: read/write/edit/ls dùng path; bash dùng command; grep/find dùng pattern/path; custom tool nhận một số trường string quen thuộc như path/query/command. Giới hạn 160 Unicode scalar values cộng dấu ellipsis, chuyển control characters thành khoảng trắng. Không lấy write content, replacement text hoặc output làm summary.
- **Running** chỉ dành cho call nhận start/update của execution hiện tại, khi run còn Busy/Stopping. History thiếu result không trở thành Running khi lượt mới bắt đầu. End/settled/error/exit dọn active state; không dựa vào timer hoặc global Busy đơn thuần.
- **Error** vẫn hiện bằng chữ và semantic red khi đóng. **No result** dùng cho call chưa có final result; không tự kết luận thành công hoặc thất bại. **Completed** dành cho final result đã nhận, không có error. End thiếu result giữ partial output nếu có và ghi rõ chưa có final result.
- Duration chỉ lấy `durationMs` PI cung cấp; `0 ms` khác missing. Hàng đủ rộng hiển thị số ms; cửa sổ hẹp giữ duration trong hover status. Missing ghi **Duration not reported by PI**, không ước lượng từ đồng hồ GUI.
- Mở hàng bằng disclosure hoặc tên tool để xem **Input/Output** dạng text monospace, wrap, selectable. Input/output trống và thiếu result có lời giải thích. Non-text result có thông báo riêng; không giải mã/hiển thị ảnh hay giả vờ Copy ảnh.
- Copy lấy nguyên text output hiện tại của đúng tool, giữ Unicode/CRLF/khoảng trắng. Dùng được khi hàng đóng; partial output có nhãn Copy partial. Không có text thì disable. Các text content blocks theo quy ước `content_text()` hiện có được nối bằng newline; non-text blocks không được copy. Clone output chỉ xảy ra khi người dùng kích hoạt Copy; hàng đóng không clone/layout toàn bộ input/output.
- Giữ native Tab/Enter/Space, focus feedback, stable session/tool IDs, collapse state qua update/reorder và các reading anchors của [F04a](TRANSCRIPT_READING.md). Composer không thay hình học. Tool rows vẫn được đặt sau các message, theo thứ tự call xuất hiện; không thêm lệnh mở file hoặc thực thi command từ UI.

Demo dùng cùng renderer với dữ liệu synthetic, ghi **example only / No command was executed**. Ba ví dụ gồm read, bash và lỗi file; không tool nào thực thi. Đưa demo tools ra hàng riêng cũng bỏ special-case tool widget nằm trong một message của cache F04b.

## Dữ liệu và phạm vi mã nguồn

- `src/pi/tools.rs`: derive bounded summary và nhận partial/final text result; phân biệt non-text/missing.
- `src/pi/mod.rs`: `ToolRun` thêm target/active/result-missing/non-text metadata runtime.
- `src/app/live.rs`: ingestion/history và cleanup activity; giữ request IDs, generation/session barrier, queue-before-abort và `agent_settled` semantics cũ.
- `src/app/tool_timeline.rs`: collapsed header, status, details và Copy.
- `src/app/transcript.rs`, `src/demo.rs`: nối cùng renderer và stable tool rows cho demo/live.

Không thêm dependency, font, worker, polling timer hoặc frontend/runtime. GUI workspace vẫn **schema version 1**, không lưu tools/input/output/activity/summary; restore disconnected. PI tiếp tục sở hữu conversation/auth/config. Reading state/layout cache vẫn chỉ trong memory.

## Automated verification

```powershell
cargo fmt --all --check
cargo check --offline --locked
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked
cargo build --offline --locked --release
cargo build --offline --locked --release --target-dir target/ui-review
```

Kết quả: **124 passed, 0 failed, 1 ignored**, log `.local/tool-timeline-tests.log`. Thêm 11 test so với F04b:

- Hai test data: Unicode/control characters/large arguments, whitelist không đưa write content vào summary; partial/final replacement, missing result và non-text output.
- Hai test reducer/process: offline JSONL fixture với tool history/read/error/image/orphan/missing, start/update/end xen kẽ, live/history reload giữ đúng source order/summary/input/output/duration; run boundaries, fatal disconnect, malformed ID và late partial không ghi đè final.
- Bảy headless UI test: trạng thái không nhầm history với Running; collapsed MB output không tạo output galley hoặc tăng chiều cao, narrow 280/600/1000 pt hai theme; disclosure Enter/Space và identity qua reorder/session; Copy đúng text hiện tại, focus và empty disable; pointer disclosure/Space Copy không đổi draft/composer tại 860×620 và 1440×900 hai theme; narrow tooltip phân biệt duration missing/0; missing/empty/non-text details.

Các test F04a/F04b về anchors/tool growth, selection/Copy, Jump/scoped keys, 10.000 messages/cache cap và 512-delta/64-tool/composer burst vẫn qua. Thay hai test target từ header ghép status sang heading riêng tương ứng; không bỏ assertions cũ.

Node fixture chỉ phát JSONL synthetic, không chạy bash/read/write, PI, model hay network. History reload dùng cùng `get_messages` ingestion như resume, không phải real-PI cross-restart evidence. EgUI headless tests không thay native review.

## Native regression và artifact

Trước build/launch, process guard xác nhận không có GUI đang chạy; không đóng app người dùng hoặc ghi đè executable đang mở. Hai F04b binaries đã archive và xác minh nguyên SHA-256 tại `.local/checkpoints/f04b/{standard,review}/pi-harness-gui.exe`; giữ manifest audit cũ trong cùng checkpoint. Raw benchmark reports/pinned executables F04b không bị ghi đè.

| Artifact F05 | Bytes | SHA-256 |
| --- | ---: | --- |
| `.local/checkpoints/f05/standard/pi-harness-gui.exe` | 5.095.424 | `5b495677a9786e92c1a225e47faa062ac09899319abcfbc1e9c0033b6ff9f960` |
| `.local/checkpoints/f05/review/pi-harness-gui.exe` | 5.095.424 | `01b341a70444bfd78e1d22dd8fb2012548d5630f2cfa550f94815499096b9194` |

Tăng **25.088 bytes** so với mỗi F04b artifact. Launcher live/preview dùng standard release; preview bắt buộc `--demo`. Rust **1.100.1** dùng cho validation; minimum khai báo **1.89** chưa test riêng.

`scripts/test-gui-persistence.ps1` qua đủ bốn case trên **từng hash F05**: fresh start/normal close; restart stable IDs/cwd/Unicode drafts/settings; backup recovery/corrupt preservation; demo storage isolation. Reports `.local/tool-timeline-persistence-standard.json` và `.local/tool-timeline-persistence-review.json`: không PI/model, tối đa một GUI, không process còn lại. Đây là file-state/process smoke, không nghiệm thu UI.

Lượt native UI riêng trên review artifact bị guard chặn trước resize/input/capture vì foreground thuộc **LockApp** (`handle=524952`). Clipboard snapshot cũng không truy cập được, nên không đổi clipboard hoặc gửi Copy. `.local/tool-timeline-ui.json`: `blocked-by-foreground-policy`, không keyboard/pointer/capture, không PI/model, không demo storage, **0 GUI** sau graceful close. Không bypass foreground policy. Chưa có screenshot/direct visual hoặc native Copy pass cho F05; tests hai theme/keyboard/narrow ở trên là headless.

## Nghiệm thu còn mở

Native pointer/Tab/Enter/Space/Copy, selection, long-path clipping/contrast/focus và hai theme cần review khi desktop mở khóa, đúng cửa sổ review foreground và có thể snapshot/restore clipboard. Chưa mở rộng evidence real-PI lịch sử; native resume/stop/error và IME/accessibility/DPI acceptance vẫn mở cùng các gaps F01–F04.

Không benchmark CPU/RAM/FPS/startup/latency mới ở F05. [Số đo F04b](TRANSCRIPT_PERFORMANCE.md) thuộc pinned test executables cũ; không tự áp dụng số đó cho F05. Cold/reflow/worst-frame và native latency budgets vẫn mở. Schema/runtime invariants giữ nguyên; không Git commit hoặc public release. Tại F05, bước kế tiếp là **F06 — command palette**; [F06 hiện cũng sẵn sàng review](COMMAND_PALETTE.md). F05 binaries và manifest được archive trước cập nhật build paths. Xem [kế hoạch ship](FEATURE_SHIP_PLAN.md).
