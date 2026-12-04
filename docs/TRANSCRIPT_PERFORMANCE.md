# F04b — Transcript dài và cache layout

Checkpoint **2/12/2026 UTC** (reports ghi **3/12/2026 UTC+07**), live RPC alpha **0.3.0**: **sẵn sàng review**, chưa nghiệm thu đầy đủ native UI hoặc ngân sách latency. Source qua **113 test**, một benchmark được ignore trong suite thường; fmt/check/strict Clippy và hai locked release builds qua. Cả hai artifact mới đã qua bốn case native synthetic persistence. Không gọi PI/model thật.

**Báo cáo lịch sử F04b:** current source/release paths nay dùng [F05 — tool timeline](TOOL_TIMELINE.md), 124 test qua/1 ignored và 5.095.424 bytes mỗi artifact. Hai F04b GUI binaries được bảo toàn tại `.local/checkpoints/f04b/{standard,review}/pi-harness-gui.exe` với checksum bên dưới; benchmark reports/pinned test executables giữ nguyên. Số đo trong báo cáo này thuộc F04b, không đo F05.

## Thay đổi

- `transcript_rows()` mượn messages thay vì clone toàn bộ history/text mỗi frame.
- `src/app/transcript/layout.rs` giữ metadata cho **một session đang xem**, tối đa **16.384 message rows**. Mỗi entry chỉ có fingerprint, chiều cao đã đo và epoch; thêm tối đa một focused-Copy reference. Không giữ text, galley hoặc bản sao transcript; không ghi cache ra đĩa.
- Row không đổi, nằm ngoài viewport cộng một viewport overscan mỗi phía, được thay bằng spacer có đúng chiều cao và cùng mức tiêu thụ parent auto-ID của scope cũ. Native selectable labels và Copy vẫn được dựng trong vùng nhìn/overscan; row chứa Copy đang focus được giữ dù ra ngoài vùng này.
- Row chưa biết hoặc có nội dung đổi luôn được layout chính xác, kể cả ngoài viewport. Fingerprint gồm author và toàn bộ text bytes: thay nội dung cùng độ dài vẫn đo lại. Cache đầy thì row chưa cache đi đường layout đầy đủ, không dùng chiều cao ước lượng hoặc bỏ nội dung.
- Đổi session, width, pixels-per-point hoặc egui style xóa height cache. Rows đã mất được prune cuối frame. Switching session đo lại, không giữ một cache lớn cho từng session.
- Stable identities, Following/Reading, anchors, Jump, scoped keys, composer geometry và tool-growth path của [F04a](TRANSCRIPT_READING.md) được giữ. Tool timeline chưa được virtualize thêm; tool output thu gọn vẫn không dựng nội dung output.
- GUI storage **vẫn version 1**. Restore xóa reading state và layout cache; chúng không thuộc PI files hoặc GUI snapshots. Không thêm dependency, font, worker hoặc polling timer.

Đây là culling dựa trên measured-height cache, **chưa phải indexed virtualization**: mỗi frame vẫn duyệt messages, hash text bytes và dựng row geometry. Thời gian còn phụ thuộc tổng lịch sử. Cold load, width/style/scale invalidation và rows vượt cache cap vẫn có thể layout nhiều nội dung trong một frame.

Text selection theo hành vi egui 0.31: selectable/copy khi các endpoints còn visible được giữ qua stream phía dưới; cuộn cả endpoints khỏi viewport sẽ xóa selection như trước. Không bổ sung cơ chế giữ một vùng chọn vô hạn ngoài màn hình.

## Kiểm chứng chức năng

Toolchain thực tế: Rust MSVC **1.100.1**, egui/eframe **0.31.1**, Windows **26200**. Minimum khai báo **1.89** chưa được test riêng.

```powershell
cargo fmt --all -- --check
cargo check --offline --locked
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked
cargo build --offline --locked --release
cargo build --offline --locked --release --target-dir target/ui-review
```

Kết quả: **113 passed, 0 failed, 1 ignored**, log `.local/transcript-long-tests.log`. Bảy test mới so với F04a:

- 10.000 variable-height messages: trên 9.950 rows được skip khi warm, Home/End giữ đúng intent/nội dung, không tự tạo idle-repaint loop.
- Same-byte-length replacement ngoài viewport được đo lại, tăng chiều cao và bù reading anchor.
- Hard cap 16.384 entries, prune rows mất và từ chối chiều cao NaN/infinite.
- Invalidation khi đổi theme/style, scale, width hoặc stable session.
- Copy đang keyboard-focus vẫn tồn tại và Enter copy đúng nội dung khi row ra ngoài viewport.
- 64 tool outputs lớn, thu gọn: output tăng không làm layout lại messages không đổi.
- Offline Node/JSONL process fixture nạp 10.000 messages rồi phát **512 delta và 64 tool calls**: đủ tool-end, authoritative message-end, agent-settled và pending-response cleanup; composer nhận đủ text events khi gửi burst. Đây là functional regression, **không phải phép đo native input latency**.

Các test F04a về anchors/reflow/selection/scoped keys/Jump và persistence exclusions tiếp tục qua. Selection test nay xác nhận Copy vẫn đúng khi culling hoạt động và không copy selection cũ sau khi endpoints cuộn khỏi viewport. Headless assertions không thay native IME/Narrator/DPI hoặc visual review.

## Đo release trước/sau

[PERFORMANCE.md](PERFORMANCE.md#f04b-long-history--december-2-2026-utc) có hardware, phương pháp, CPU/RAM/wall distributions và các spike. Hai bản test executable được pin riêng; measurement source không đổi giữa baseline và candidate. Fixture: **10.000 messages**, **4.538.560 bytes** message UTF-8, **64 collapsed tools**, **18.240.000 bytes** output; 960×680 rồi reflow 600×520. Mỗi bản có ba fresh process runs, không native GUI/PI/network/storage.

Median của ba per-run frame P50 giảm **57,196 → 3,6093 ms**; streaming P95 **60,4946 → 4,3765 ms**. Working set sau warm giảm **786,21 → 53,57 MiB**. Đây chỉ là headless conversation CPU/layout của fixture này.

**Giới hạn đã đo:** cold layout và narrow reflow còn khoảng **0,6 giây**; warm phase có maximum **123–152 ms** sau tối ưu, cao hơn baseline **59–68 ms**. Không bỏ các spike khỏi báo cáo hoặc suy ra mọi frame dưới 16,7 ms. Việc giải phóng galley cache là một khả năng phù hợp với mức working-set giảm, chưa được profiler xác nhận. Native startup/GPU/input-to-photon/continuous streaming và nhiều hardware còn chưa đo.

Tái chạy với label mới, giữ evidence cũ:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-transcript-performance.ps1 -Label candidate-next -Runs 3
node scripts/compare-transcript-performance.mjs .local/transcript-performance/before.json .local/transcript-performance/after.json .local/transcript-performance/comparison.json
```

Runner từ chối nếu có GUI đang chạy hoặc report/pinned executable cùng label đã tồn tại. `-Executable` chạy một test executable đã pin; invocation-source/toolchain không chứng minh source/toolchain dùng để build executable được cung cấp. Phiên bản runner hiện hash cả src/scripts/tests, gồm cache mới; hai raw reports đầu tiên chỉ chứa danh sách source hẹp hơn. Comparison xác minh hai executable SHA/size, hardware/fixture/sample counts và benchmark-source hash giống nhau; không tự chứng minh toàn bộ source provenance của baseline.

`src/main.rs` loại test harness khỏi `windows_subsystem = "windows"` bằng `not(test)`: GUI release vẫn Windows subsystem; release test có console để nhận JSON measurement. Benchmark được ignore mặc định và từ chối chạy trong debug.

## Native regression và artifact

Đã kiểm tra **0 GUI process** trước build/launch. Standard/review đều **5.070.336 bytes**, tăng **10.240 bytes** so với F04a:

| Artifact | SHA-256 |
| --- | --- |
| `target/release/pi-harness-gui.exe` | `8a58bde88a277cb476aea339e7f1be75392af95df2a342d5e6eafae577895d08` |
| `target/ui-review/release/pi-harness-gui.exe` | `4402313d387624542725faa314d10e6455d457fcaa230994e5c6743d086e182e` |

Hai launcher dùng standard artifact. Trước khi build, hai F04a binaries được copy và xác minh hash trong `.local/checkpoints/f04a/{standard,review}/pi-harness-gui.exe`; báo cáo F04a giữ evidence lịch sử riêng.

Chạy tuần tự `scripts/test-gui-persistence.ps1` trên từng artifact, với reports `.local/transcript-long-persistence-standard.json` và `.local/transcript-long-persistence-review.json`. Cả hai qua đủ bốn case: fresh start/normal close; restart giữ IDs/cwd/Unicode draft/recovered/settings/references; backup recovery/corrupt-primary preservation; demo isolation. Reports khớp hash/size mới, không PI/model, tối đa một GUI và **0 GUI còn lại**. Unique synthetic cwd/data roots, `WaitForInputIdle`, graceful close; không input hoặc screenshot.

F04b **chưa có native transcript keyboard/visual acceptance mới**. Partial Home/OCR và foreground-blocked session-return của F04a thuộc binary cũ, không được chuyển thành pass của F04b. Native save/error/close UI, real-PI cross-restart resume, IME/accessibility/DPI và các gaps F01–F03 vẫn mở. Không có Git commit/public release; chưa chuyển F01–F04b sang đã nghiệm thu. Tại F04b, chức năng kế tiếp là **F05 — tool timeline**; nay F05 cũng [sẵn sàng review](TOOL_TIMELINE.md), bước kế tiếp là F06 theo [kế hoạch ship](FEATURE_SHIP_PLAN.md).

Audit cục bộ `.local/audit-transcript-long-artifacts.mjs` tại F04b đã đối chiếu current artifact/report hashes và sizes, đủ tám smoke cases, log 113 pass/1 ignored, pinned benchmark executables/harness hash và hai F04a archives. Manifest đầy đủ trong `.local/transcript-long-artifacts.json` được ghi ở thời điểm audit, không phải embedded build provenance. Audit F04a riêng tiếp tục qua khi đọc archive thay cho các đường dẫn đã được cập nhật. Markdown audit: **18 files, 120 local links/anchors, 0 lỗi**. PowerShell runner parse không lỗi và existing-report guard được kiểm tra mà không build hoặc chạy benchmark lại. Final process guard: **0 GUI**, không đóng process nào.
