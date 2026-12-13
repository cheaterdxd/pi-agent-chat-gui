# M4 bổ sung — Hệ sinh thái extensions và resources trong PI GUI

**M4a còn mở phần nghiệm thu. M4b đã bắt đầu với package cục bộ.** Đã có Resource Center, tìm PI commands trong Ctrl+K, status/widget văn bản và danh sách hoạt động theo phiên. Kế hoạch này cụ thể hóa M4 trong [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md). PI tiếp tục sở hữu cấu hình live, packages, extensions, skills, MCP, credentials và runtime. GUI trước hết khám phá và gọi những gì PI đang cung cấp; việc cài/gỡ hoặc sửa cấu hình được tách thành giai đoạn sau, dùng adapter đã xác minh theo phiên bản PI.

## Trạng thái triển khai hiện tại

- **Resource Center:** thêm tab chỉ đọc trong Settings. Hiển thị trạng thái kết nối, PI command catalog, models và thinking levels chỉ khi runtime thuộc session đang xem đã commit; refresh command catalog dùng RPC hiện có. Demo data được đánh dấu illustrative. Tools/resource inventory chưa được PI RPC này xác nhận, nên hiện là `Unknown` hoặc `Disabled` trong read-only mode. Không scan thư mục, không tự Connect và không ghi PI config.
- **Ctrl+K:** tìm PI commands từ `get_commands` đang có trong RAM cho đúng owner/generation khi runtime đã commit, idle và không read-only. Kết quả có source/description. Chọn command chỉ điền vào composer nếu draft và ảnh/file pending đều trống; cần người dùng rà soát rồi nhấn Send. Catalog/generation/owner thay đổi, runtime busy, dialog pending hoặc read-only sẽ không chạy/điền command.
- **Extension updates** hiển thị status/widget văn bản của runtime đang xem trong Resource Center. Danh sách hoạt động trong Run & queue ưu tiên dialog còn chờ, tách khỏi tối đa 64 lỗi/kết quả chưa đọc. Gộp theo session, generation, run revision và loại. Kết quả mới cần nội dung assistant và `agent_settled`. Mỗi mục có thời gian tương đối và mở đúng phiên. Không lưu workspace.
- **Kiểm chứng** 245 test qua, 1 ignored, fmt, strict Clippy, font check và locked release build qua. SHA-256 `8f8c07174d1849692bb89ebe9ddddf26b681ff8f179722a6d4ec5f0770ea2ede`. Sáu trường hợp lưu và khôi phục workspace tổng hợp trên Windows đều qua, không còn tiến trình GUI sau khi đóng. Báo cáo local ở `.local/m4a-8f8c0717-native.json`. Bài kiểm tra này không thao tác bàn phím hay xác minh giao diện. Probe PI 1.10.0 trong agent dir tạm xác nhận nguồn command và sự kiện status/widget. Xem [hợp đồng RPC](COMPATIBILITY.md).
- **Còn mở** kiểm kê cài đặt/nạp/kích hoạt/kết nối của packages, extensions, skills hoặc MCP, native review và nghiệm thu với tài nguyên thực tế. Chưa có cài/gỡ npm hoặc Git, hay OS notification.
- **Kiểm thử:** fake PI tổng hợp bao phủ nguồn extension/skill/prompt và response lỗi/malformed/timeout; regression mới kiểm tra owner/generation, busy/read-only, draft preservation, explicit Send boundary và unknown inventory. Xem [COMPATIBILITY.md](COMPATIBILITY.md) và [COMMAND_PALETTE.md](COMMAND_PALETTE.md).

## Mục tiêu

Giúp người dùng trả lời được bốn câu hỏi ngay trong PI GUI:

1. PI hiện nhận được những lệnh và resource nào?
2. Chúng đến từ đâu, có đang được bật không, và trạng thái nào PI thực sự xác nhận?
3. Làm sao gọi một command/skill/prompt mà không phải nhớ cú pháp?
4. Extension nào đang chờ mình, và request đó thuộc session nào?

Không tuyên bố rằng một tài nguyên đang có hiệu lực nếu PI không cung cấp bằng chứng. “Không biết” là trạng thái hợp lệ, tách khỏi “tắt” và “lỗi”.

## Phạm vi sản phẩm

### 1. Resource Center — khám phá trước

Bổ sung trang **PI & agent → Resources** hoặc một cửa sổ Resource Center gọn, giữ cấu trúc Settings hiện có. Chia nội dung thành:

- **Tools** — công cụ PI và custom tools.
- **Extensions** — extension đã nạp, nếu PI/API cung cấp metadata.
- **Skills và prompts** — tài nguyên callable, nguồn và mô tả.
- **MCP** — server đã đăng ký/kết nối và trạng thái có thể quan sát.
- **Packages** — nguồn/package và tài nguyên mà package khai báo, khi có thể đọc qua giao diện PI hỗ trợ.

Mỗi mục hiển thị tên, mô tả, loại, nguồn/phạm vi (user/project/CLI/builtin nếu có), trạng thái, phiên bản PI quan sát được và hành động khả dụng. Không gộp “đã cài”, “đã nạp”, “đang bật” và “đang kết nối” thành một trạng thái.

Giai đoạn khám phá chỉ đọc dữ liệu qua PI RPC hoặc lệnh CLI/config đã kiểm chứng. Không quét thư mục tùy ý, không chạy `npm` hay gọi package registry khi mở trang. Không ghi settings của PI. Nếu nguồn không có API đáng tin cậy, hiển thị `Không xác định` và không dựng trạng thái từ tên file hoặc cấu hình cũ.

### 2. Command Palette — gọi command và resource

Mở rộng Ctrl+K để tìm:

- Hành động GUI hiện có.
- PI slash commands.
- Extension commands, skills và prompt templates mà `get_commands` trả về.

Hiển thị loại và mô tả nguồn cạnh từng kết quả. Gọi bằng cơ chế PI hiện có, không tự triển khai lại logic command trong GUI. Bảo toàn điều kiện chạy: command chỉ được gửi khi đúng loại input/trạng thái; extension commands không bị route âm thầm vào steer/follow-up hoặc queue. Nếu command cần idle, palette giải thích lý do và giữ nguyên draft.

Kết quả được lấy từ PI khi kết nối/refresh command catalog; không đưa prompt, lịch sử hay credentials vào truy vấn tìm kiếm. Cache chỉ ở RAM và gắn với stable session ID cùng generation để kết quả cũ không chạy trên kết nối mới.

### 3. Extension UI — adapter native theo capability

Tiếp tục hoàn thiện các adapter đã có cho `select`, `confirm`, `input`, `editor` và notification. Bổ sung khi RPC hỗ trợ và có thể gắn owner rõ ràng:

- Status và widget dạng văn bản, gắn với session/runtime.
- Yêu cầu thay nội dung composer: giữ nguyên draft hiện có; chỉ ghi khi draft trống hoặc đưa nội dung vào recovered input theo quy tắc đã kiểm thử.
- Dialog đang chờ: mở đúng session và trả lời đúng request ID/generation; timeout, cancel/decline và late response có trạng thái rõ.
- API UI gắn với terminal như custom screen: báo chưa hỗ trợ; không giả lập bằng UI thiếu tương đương.

Không để notification hoặc widget của runtime nền chiếm focus hay ghi đè thông báo thao tác hiện tại của session đang xem.

### 4. Attention inbox đa phiên

Tạo danh sách runtime-only cho sự kiện có bằng chứng từ PI:

- Extension dialog cần người dùng phản hồi.
- Lỗi kết nối/run.
- Run vừa settled có nội dung mới.

Mỗi mục chỉ rõ project/session, thời điểm và loại sự kiện; chọn mục sẽ mở đúng session. Gộp sự kiện trùng theo session, generation, run revision và loại; đặt giới hạn số mục. Dialog chưa xử lý luôn truy cập được và không bị loại bởi lịch sử thông báo. Không suy luận cần chú ý từ thời gian chạy lâu, model im lặng hoặc tool đang chạy. Không ghi attention vào workspace và không tạo thông báo hệ điều hành trong lát cắt đầu.

### 5. Tương thích và an toàn

- Duy trì ma trận theo phiên bản PI: RPC/CLI capability, hành vi đã fixture-test, đã probe với PI cài đặt và chưa xác minh.
- Kiểm tra capability thay vì chỉ so chuỗi phiên bản nếu protocol cho phép.
- Extension chạy với quyền của tiến trình PI. Resource Center nêu nguồn và cảnh báo nguồn không tin cậy; project trust và dialog approval không được gọi là sandbox.
- Read-only connection tiếp tục tắt extensions/MCP/skills/templates/context files như hiện tại.
- Không thêm nút “approve tool” ở GUI nếu chưa có backend chặn thực sự trong PI/extension.
- Không ghi nội dung prompt, credential, session transcript hoặc private path vào diagnostics/logs.

## Các mốc đề xuất

### M4a.1 — Capability inventory và contract

1. Chốt phiên bản PI được hỗ trợ và danh sách RPC/CLI có thể quan sát resource/command.
2. Tạo fixture PI tổng hợp có builtin, extension command, skill, prompt, MCP và trường thiếu/không hợp lệ.
3. Ghi capability contract và unsupported states trong `COMPATIBILITY.md`.
4. Xác định adapter UI RPC có sẵn và các API terminal-only.

**Exit criteria:** response thiếu hoặc sai kiểu không làm crash/hiện trạng thái sai; test không cần credentials, network hay model.

### M4a.2 — Resource Center chỉ đọc

1. **Đã có lát cắt đầu:** trang hiển thị command metadata từ `get_commands`, models và thinking levels của runtime đã commit; trạng thái demo, disconnected, read-only, loading, error và không hỗ trợ được phân biệt. Không tự connect hoặc scan PI files.
2. **Đã có** scope và origin theo danh sách giá trị RPC đã xác minh, test catalog trống, trùng, sai kiểu, timeout và chuyển phiên khi refresh đang chờ. **Còn lại** kiểm kê tools, activation, MCP và package khi API xác nhận và review native.
3. Không có install/remove/enable/disable hoặc ghi cấu hình trong mốc này.

**Tiêu chí còn lại** gồm review giao diện native. Những thông tin không quan sát được tiếp tục hiện là `Unknown`.

### M4a.3 — Command Palette cho PI commands

1. **Đã có lát cắt đầu:** nạp bounded command catalog qua RPC hiện có, phân loại Extension/Skill/Prompt/PI command và tìm trong Ctrl+K.
2. **Đã có guard:** command chỉ được liệt kê cho runtime đã commit, idle, đúng session owner và không read-only. Chọn command chỉ điền composer trống; không tự gửi. Draft/media hiện có được giữ và catalog/generation stale bị từ chối.
3. **Còn lại:** kiểm chứng toàn bộ giới hạn protocol/PI version, command biến mất giữa các tương tác, dialog extension sau lệnh, native keyboard/focus/IME/accessibility và probe có chủ đích với PI cài đặt.

**Tiêu chí còn lại:** không gọi command stale hoặc gửi ngoài ý muốn; đánh giá native và bản PI được hỗ trợ vẫn chưa nghiệm thu.


### M4a.4 — Extension UI và Attention inbox

1. Hoàn thiện select/confirm/input/editor, cancel, timeout, duplicate ID giữa hai runtime và late reply.
2. Bổ sung status/widget/notify chỉ khi RPC có biểu diễn tương ứng; gắn owner và không chiếm focus.
3. Thêm inbox theo các event có bằng chứng, giữ dialog pending không bị eviction.
4. Kiểm thử hai runtime cùng phát dialog/error/settled và người dùng chuyển session.

**Exit criteria:** phản hồi chỉ tới đúng runtime/generation; draft/session khác không bị sửa; dialog quá hạn không được gửi reply; event cũ không mở nhầm session.

### M4b — Cài đặt và thay đổi cấu hình (giai đoạn riêng)

**M4b.1 đang triển khai theo yêu cầu người dùng.** Trong Settings → Resources → Local packages, chọn User hoặc Project, nhập đường dẫn tuyệt đối đến thư mục package, chọn Review change rồi xác nhận. Tắt chế độ kết nối chỉ đọc và ngắt các phiên trước khi ghi. Project dùng cwd của phiên, yêu cầu cho phép tài nguyên project trong GUI và vẫn tuân theo trust của PI. GUI không tự chạy lại PI.

Adapter dựa trên `packages` của PI 1.10.0. Chỉ thêm hoặc gỡ chuỗi đường dẫn tuyệt đối. Tệp ngoài danh sách này giữ nguyên nội dung. Không xóa thư mục. Worker đọc tối đa 1 MiB, kiểm tra lại nội dung trước khi thay tệp, hỗ trợ Review undo trong cùng phiên GUI và cùng scope. Bản sao trong RAM mất khi thoát hoặc sau thay đổi tiếp theo. Đóng PI bên ngoài trước khi sửa vì bước kiểm tra và thay tệp không khóa được tiến trình khác.

Probe với agent dir tạm và package tổng hợp xác nhận `get_commands` thấy lệnh khi thêm đường dẫn tuyệt đối vào cấu hình User và không còn thấy sau khi gỡ. `pi remove` có thể thử nạp extension. `--local` từ chối project chưa được tin cậy. Chưa thử ghi trên dữ liệu người dùng. Các mục tiếp theo gồm backup bền vững, nguồn npm/Git, bộ lọc resource và kiểm tra giao diện native.

- Cài/gỡ package qua `pi install`, `pi remove` hoặc adapter PI được tài liệu hóa.
- Bật/tắt resource qua `pi config` hoặc cơ chế chính thức, có scope user/project minh bạch.
- Trước khi ghi, đọc lại cấu hình, phát hiện external change, giữ trường không liên quan, backup và ghi an toàn.
- Hiển thị restart/reload cần thiết; không tự restart session đang chạy.
- Authentication đi qua luồng PI thật; nếu cần TTY thì mở PI CLI ngoài theo thao tác người dùng.
- Khi thao tác thất bại, giữ cấu hình trước đó và chỉ rõ cách phục hồi.

**Exit criteria:** test fixture/copy cấu hình tổng hợp cho conflict, lỗi ghi, backup/restore và package failure; sau đó probe có chủ đích trên agent directory tạm. Không thử cài/gỡ lên agent directory thật trong kiểm thử tự động.

## Kế hoạch kiểm thử

### Tự động, offline

- Fake PI trả catalog resources/commands hợp lệ, thiếu trường, malformed, lớn quá giới hạn, lỗi và timeout.
- Kiểm tra ownership theo session ID + generation; stale response và ID trùng giữa runtime.
- Dialog confirm/cancel/timeout/late response, draft preservation, queue/run guards.
- Attention dedupe, capacity, ưu tiên dialog chưa xử lý, mở đúng session.
- Light/dark, cửa sổ hẹp, focus bàn phím, Enter/Escape/Tab và tương phản trạng thái unknown/error.

### Probe PI cài đặt có kiểm soát

- Agent directory và cwd tạm riêng; extension/MCP synthetic; `--offline` khi phù hợp.
- Chỉ gọi RPC khám phá metadata/commands; không gửi prompt/model/tool.
- Ghi lại executable/version, request, response đã làm sạch và giới hạn của kết quả.
- Không dùng probe này để tuyên bố native UI hoặc tích hợp với resource thật của người dùng đã được nghiệm thu.

### Native review

- Tương tác palette, Resource Center, dialog, attention và chuyển session bằng chuột/bàn phím ở light/dark, kích thước rộng/hẹp.
- Nếu foreground guard không cho review, ghi rõ phần chưa kiểm tra; không bypass guard.
- Không dùng OCR/headless test thay cho xác nhận trực quan, IME, accessibility hoặc DPI.

## Thứ tự ưu tiên

| Ưu tiên | Lát cắt | Lý do |
|---|---|---|
| 1 | M4a.1 capability inventory | Tránh UI tuyên bố quá mức RPC/API thực tế |
| 2 | M4a.3 command palette cho resource PI | Tận dụng `get_commands` và composer autocomplete hiện có; lợi ích sớm, ít quyền ghi |
| 3 | M4a.2 Resource Center chỉ đọc | Cho người dùng biết cấu hình PI đang cung cấp gì |
| 4 | M4a.4 Extension UI + attention | Xử lý đáng tin cậy dialog và runtime đa phiên |
| 5 | M4b cài/gỡ/sửa config | Rủi ro ownership và ghi file cao nhất; cần adapter và recovery riêng |

## Giả định cần kiểm chứng

- PI RPC hiện hỗ trợ đủ metadata để phân loại command/resource; nếu không, UI phải ghi rõ giới hạn và không tự suy diễn.
- Các bản PI khác nhau có thể trả metadata hoặc hỗ trợ UI khác nhau; capability phải được xác nhận theo executable đang chạy.
- Người dùng muốn quản lý nguồn resource từ GUI nhưng vẫn cần hành động tường minh trước mọi cài đặt, thay đổi cấu hình hoặc kết nối MCP.
- Attention inbox giúp tìm đúng session mà không làm tăng nhiễu; cần review prototype trước khi bổ sung OS notifications.

## Ngoài phạm vi mốc M4a

- Marketplace/duyệt và cài package tự động.
- Đồng bộ settings giữa các project/máy.
- UI tùy ý cho `ctx.ui.custom()` hoặc API gắn trực tiếp với terminal.
- Tool approval giả lập chỉ bằng giao diện.
- Auto-connect/replay prompt, queue hay extension action.
- Ghi transcript, credentials, queue hoặc trạng thái runtime PI vào workspace GUI.

## Quyết định cần review

1. Thứ tự mặc định: command palette trước, Resource Center sau (như bảng ưu tiên), hay muốn Resource Center trước?
2. Attention inbox chỉ nằm trong app ở giai đoạn đầu; OS notifications để sau khi hành vi đa phiên ổn định.
3. M4b cài/gỡ/chỉnh cấu hình là giai đoạn riêng, không gộp cùng discovery.

Sau khi chốt các quyết định sản phẩm, cập nhật checklist M4 trong [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) để trỏ tới tài liệu này; không đổi cấu hình live của PI như một phần của công việc lập kế hoạch.
