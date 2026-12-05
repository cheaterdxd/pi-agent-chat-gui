# Kế hoạch triển khai: A tiếp tục chạy khi chuyển sang B

**Trạng thái: plan đề xuất, chưa triển khai.** Tài liệu này cụ thể hóa ưu tiên 1–3 của [discovery multi-project](MULTI_PROJECT_DISCOVERY.md), dựa trên source `a5aed1a`. Các quyết định ghi “đề xuất” là mặc định thiết kế để triển khai và kiểm thử, chưa phải khả năng của app hiện tại hoặc cam kết phát hành.

## 1. Kết quả cần bàn giao

Luồng chính:

1. Người dùng Connect PI tại session A của project A và gửi task.
2. Trong khi A chạy, chuyển sang session B: xem nội dung đã nạp, soạn draft và dùng các chức năng composer của B.
3. Chủ động Connect PI tại B, đợi ready rồi Send; A và B cùng chạy.
4. Sự kiện từ A tiếp tục cập nhật A; B giữ nguyên draft, focus, model, queue và transcript của B.
5. A có dialog/lỗi/kết quả mới thì app chỉ rõ A cần chú ý. Người dùng quyết định khi nào quay lại.
6. Stop A chỉ clear queue và abort A; B tiếp tục. Khi A settled, có thể gửi việc tiếp theo cho A.
7. Đóng app xử lý tất cả PI process thuộc GUI và lưu draft/recovered text mới nhất. Mở lại disconnected, không replay.

“Chạy nền” trong phạm vi này nghĩa là chạy khi người dùng đang xem session khác trong cùng app. Process tồn tại trong vòng đời app. Mọi lần gửi đều bắt đầu từ hành động rõ ràng của người dùng.

Nếu B chưa Connect sau restore thì transcript PI chưa được nạp. App cần hiển thị trạng thái đó rõ ràng; chuyển sang B chỉ khôi phục metadata/draft và nội dung đang có trong RAM. Connect B mới đọc history thông qua PI.

## 2. Phạm vi MVP đề xuất

| Quyết định | Hành vi bản đầu |
| --- | --- |
| Giới hạn | Tối đa **hai kết nối PI đang được sở hữu**, tính cả đang kiểm tra/khởi động, bootstrap, idle, chạy và đóng. Có thể có hai run đồng thời. |
| Đơn vị sở hữu | Runtime gắn với **stable session ID**; project là nhóm tổ chức. Một session có tối đa một runtime đang được sở hữu. |
| Working folder | Hai kết nối phải dùng hai cwd khác nhau sau kiểm tra identity. MVP chặn kết nối thứ hai dùng cùng cwd, kể cả runtime thứ nhất đang idle. |
| Chuyển xem | Chỉ thay session đang xem, không tự Connect, Disconnect, Stop hoặc Send. |
| Connect / Send | Giữ hai thao tác riêng. Không giữ prompt chờ slot rồi tự gửi khi slot trống. |
| Kết nối idle | Giữ khi đổi session trong vòng đời app. Khi đủ hai slot, người dùng chọn một kết nối idle để Disconnect trước khi Connect C. Không tự thu hồi runtime. |
| Thao tác run | Send, Steer, Follow-up, Clear, Stop, model/thinking và dialog đều chỉ tác động session được ghi trên control. |
| Launch settings | Giữ các field schema 3 hiện có làm mặc định chung. Chụp immutable launch options cho từng runtime; chỉ cho sửa khi không còn runtime/launch đang được sở hữu. |
| Quản lý metadata | Rename/move/delete/import tiếp tục yêu cầu toàn bộ PI disconnected, run đã dừng và storage writable. Pin/archive không Stop hoặc Disconnect. |
| Session mới | Có thể tạo GUI session offline khi A chạy; không launch PI. Giữ giới hạn số session và bảo đảm không làm thay đổi ownership của runtime cũ. |
| Persistence | Giữ schema 3. Registry, run state, inbox, mode composer và reading state mới chỉ ở RAM. |
| Preview | `--demo` tiếp tục được ghi rõ là mô phỏng; không dùng demo làm bằng chứng hai PI process hoạt động. |

Hai cwd khác nhau không bảo đảm filesystem độc lập: thư mục lồng nhau, worktree, shared dependency và process ngoài GUI vẫn có thể tác động lẫn nhau. Chặn cwd trùng là giới hạn hỗ trợ của MVP, không phải sandbox.

Split view, daemon chạy sau khi thoát GUI, project sets, continuation notes, tự điều phối task phụ thuộc và OS notifications được giữ cho bước sau trong discovery.

## 3. Điểm nghẽn đã đối chiếu source

| Vị trí hiện tại | Vấn đề cần xử lý |
| --- | --- |
| [HarnessApp và select_session](../src/app.rs) | Một `live`, một `running`; chuyển session khi có run bị chặn, chuyển lúc connected hiện kéo theo disconnect/reconnect. `mode` và một số popup cũng là state chung. |
| [Live và event handlers](../src/app/live.rs) | `binding`/`next_session` dùng index. Nhiều handler sửa `sessions[active]`; `consume_live()` tạm đổi `active` để route event. Bootstrap hiện có thể commit selection. |
| [Transport](../src/pi/transport.rs) | Bridge đã sở hữu process generation và pending request riêng. Mỗi lần poll lấy tối đa 256 event nhưng chưa chia ngân sách toàn app; `Drop` join worker. |
| [Persistence](../src/app/persistence.rs) | Lưu một snapshot toàn workspace, restore disconnected. Close hiện ưu tiên save ACK; cần barrier shutdown/drain cho nhiều runtime trước final snapshot. |
| [Session list](../src/app/session_list.rs), [model picker](../src/app/model_picker.rs), [context meter](../src/app/context_meter.rs) | Trạng thái/control vẫn tham chiếu singleton live/run; có thể khóa B chỉ vì A chạy hoặc hiển thị sai usage nếu chỉ bỏ guard navigation. |
| [Composer file context](../src/app/live.rs) | Pending preparation đã ghi session ID, generation và run revision, nhưng completion còn so với `active`/global mode. Cần quy tắc rõ khi đổi session. |
| [Composer images](../src/app/composer_images.rs) | Đã có draft theo session ID và callback affinity; cần giữ nguyên tính chất này khi ACK/error xuất phát từ nhiều runtime. |
| [Management](../src/app/management.rs) | Guard disconnected hiện kiểm tra singleton; phải chuyển thành kiểm tra toàn registry, kể cả process đang thoát. |

Vì vậy bước đầu là làm rõ ownership và lifecycle, rồi mới bật navigation và kết nối thứ hai. Không bỏ guard switching khi handler vẫn dựa vào session đang xem.

## 4. Kiến trúc đích

```mermaid
flowchart LR
    V[Session đang xem] --> UI[Chat, composer, Session, Run & queue]
    UI --> A[Action có session ID và runtime key]
    A --> M[RuntimeManager: tối đa 2]
    M --> RA[Runtime A + Bridge A]
    M --> RB[Runtime B + Bridge B]
    RA --> EA[Event A + generation]
    RB --> EB[Event B + generation]
    EA --> R[Reducer theo owner]
    EB --> R
    R --> S[Session state theo stable ID]
    R --> I[Attention và notice theo session]
    S --> UI
    S --> P[Snapshot metadata, draft, recovered text]
```

### 4.1. Dữ liệu và identity

Dạng cấu trúc định hướng, không phải API bắt buộc giữ nguyên tên:

```rust
struct RuntimeKey {
    session_id: SessionId,
    runtime_id: RuntimeId,
    generation: u64,
}

struct RuntimeManager {
    by_session: HashMap<SessionId, SessionRuntime>,
    // Slot/path reservations, generation allocation, fair polling cursor.
}

struct SessionRuntime {
    key: RuntimeKey,
    launch: LaunchSnapshot,
    connection: ConnectionState,
    run: RunState,
    live: LiveState,
    // Bridge, pending requests, dialog requests, notices and owned identities.
}
```

- `viewed_session_id` là selection duy nhất của live UI. Nếu còn vector/index để render thì index chỉ là giá trị tra cứu tạm, không lưu vào callback hoặc runtime binding.
- Mỗi lần Connect có identity mới; `runtime_id` không tái sử dụng trong vòng đời app. Generation không reset thành một identity có thể trùng với callback cũ sau khi xóa entry/reconnect.
- Request ID chỉ có nghĩa trong `(runtime_id, generation)`. Hai process có thể cùng trả `g1-1`; tool-call ID và dialog ID cũng không được coi là unique toàn app.
- Runtime sở hữu bridge, pending requests, run timing/revision, model/thinking/catalog, commands, usage/revision, compaction/retry state, message assembly, queue recovery mapping, dialog và diagnostics.
- Session tiếp tục chứa transcript/tool presentation, draft, recovered text và queue snapshot như hiện tại. Chỉ runtime có owner khớp được cập nhật những dữ liệu này.
- Send mode chuyển thành runtime-only state theo session ID. B lần đầu mở dùng New task; đổi A → B → A không mang Steer/Follow-up của A sang B.
- Tách demo run khỏi live run. Không để một biến `running` của demo hoặc A quyết định khả năng nhập/gửi/model picker của B.

### 4.2. Reducer và effects

Tách xử lý protocol khỏi render, theo hướng:

```text
apply_runtime_event(runtime_key, event, runtime, owned_session) -> effects
```

Effects gồm gửi request tiếp theo vào đúng bridge, đánh dấu GUI metadata dirty, cập nhật attention hoặc yêu cầu repaint. Khi thực hiện effect phải xác minh runtime key vẫn còn hợp lệ.

Không tạm gán `active = owner` để gọi lại handler singleton. Runtime reducer không thay selection, focus, popup của session khác hoặc `project.last_session`. Navigation mới được cập nhật các giá trị đó.

Action tạo từ UI phải chụp stable target trước khi dispatch. Nếu navigation/modal thay đổi trong cùng frame, action cũ được route về owner đã ghi hoặc bị từ chối khi key stale; tuyệt đối không diễn giải lại thành session đang xem sau đó.

### 4.3. Connection và run là hai trục

Connection phân biệt checking/starting/bootstrap/connected/closing/offline/failure; run phân biệt idle/requesting/running/stopping/interrupted. Dialog pending là trạng thái phụ, không biến mọi runtime thành một global modal.

| Sự kiện | Quy tắc cập nhật đúng runtime |
| --- | --- |
| Send New task được enqueue | Đánh dấu requesting và giữ pending input/recovery của owner; chưa thông báo hoàn thành. |
| Prompt ACK `started` | Chấp nhận prompt; không kết thúc run, không hồi sinh run đã settled trước ACK. |
| Prompt ACK `queued` | Không tạo run/timestamp mới và không sửa trạng thái run khác. |
| Prompt ACK `handled` | Chỉ bỏ provisional requesting của chính prompt nếu không có agent activity mới; extension có thể đã khởi động công việc độc lập. |
| `agent_start` | Mở/cập nhật run của owner, tăng lifecycle revision và reset error cho run đó. |
| `agent_end` | Không coi là hết công việc; PI có thể còn retry, compaction hoặc queued work. |
| `agent_settled` | Kết thúc run của owner, bỏ tool activity tương ứng, refresh state/stats và tạo attention nếu phù hợp. |
| Abort ACK | Giữ stopping cho tới settlement; state refresh cũ không được biến run thành idle sớm. |
| Prompt rejection | Giữ/khôi phục input của prompt đó. Không kết thúc một run khác đã bắt đầu hoặc run đang nhận follow-up. |
| Fault/timeout/exit bất ngờ | Đánh dấu interrupted/error, recover input chưa được xác nhận theo bằng chứng hiện có; không báo settled hoặc replay. |

Mọi pending refresh cần revision phù hợp: đặc biệt `get_state` trễ không được ghi đè lifecycle mới, và stats trước compaction/model change không được làm sống lại usage cũ. Giữ usage revision riêng từng runtime.

## 5. Connect, slot và khóa identity

1. Connect lấy target session ID, tạo runtime key và giữ slot ngay trên UI thread; double-click hoặc hai Connect cùng frame không vượt giới hạn.
2. Worker kiểm tra executable, cwd, PI reference còn tồn tại, canonical path và file identity cần thiết. Không đưa canonicalization/filesystem I/O lên UI thread. Giữ trust checks và các lựa chọn read-only/skip-project đã có trong launch snapshot; không tự approve project mới khi đổi view hoặc mở runtime thứ hai.
3. RuntimeManager kiểm tra/reserve cwd và PI session-file identity trước khi spawn. Hai job preflight hoàn tất đồng thời vẫn phải qua một bước commit reservation duy nhất.
4. Với Windows, kiểm tra alias/case/separator/junction; với PI file đang tồn tại, xét file identity để phát hiện hard link. String normalization đơn thuần của import không đủ làm khóa runtime.
5. Spawn Bridge riêng và bootstrap state/history/catalog/levels/stats như hiện tại. Chỉ commit runtime ready khi bootstrap và identity validation hoàn tất; không chọn lại session vừa Connect nếu người dùng đã chuyển đi.
6. Nếu `get_state` báo session file khác dự kiến hoặc PI mới gán file, kiểm tra/bổ sung reservation trước khi cho gửi. Không mở hai process vào cùng transcript; mismatch phải báo lỗi và đóng runtime mới, không sửa PI file.
7. Missing/inaccessible PI reference vẫn giữ draft/reference và báo lỗi; không tạo replacement conversation.
8. Slot và path lease chỉ được thả khi launch đã thất bại trước spawn hoặc worker/process đã kết thúc và event cuối đã được drain. `phase = Error` hoặc người dùng bấm Disconnect chưa đủ để thả slot.

Khi hai slot đang dùng, Connect C hiển thị hai session đang chiếm slot và đường tới Session controls của chúng. C vẫn đọc/soạn được; draft không bị đưa vào hàng đợi tự động. C chỉ kết nối sau một hành động Connect mới của người dùng.

Các khóa này chỉ điều phối process do GUI sở hữu. Không có claim khóa được mọi PI/editor/process bên ngoài hoặc giải quyết mọi filesystem race.

## 6. UX chuyển project và đích thao tác

- Giữ chat là bề mặt chính theo [UI design](UI_DESIGN.md). Model/thinking nằm cạnh Send; Connect/Disconnect và effective launch details nằm trong Session/settings.
- Bổ sung thanh gọn cho các project có runtime cùng project đang xem. Mỗi mục có tên và trạng thái; chọn mục mở session tương ứng. Thanh này là runtime navigation, chưa thêm persisted pin/project set.
- Composer luôn có đích gửi dạng project/session, cho xem cwd thật. Sau Move, cwd của session vẫn có thể khác folder của project group.
- Header, Send, Stop, model picker, usage và Run & queue phản ánh **session đang xem**. Ví dụ đang xem B offline thì không hiện Stop chỉ vì A đang chạy.
- Run & queue luôn mở được ở cửa sổ hẹp; thêm overview hai runtime trong nơi phù hợp, kèm thao tác mở đúng session. Action từ overview phải ghi rõ target.
- Sidebar và Ctrl+K đọc trạng thái từ registry theo stable ID. Session đang chạy/đang chờ dialog vẫn tìm được dù archived hoặc không thuộc project đang xem.
- Chuyển session giữ draft và reading state hiện có, đóng popup/model picker/completion của view cũ, reset cache composer-focus của Windows rồi xác nhận focus mới qua egui.
- Không tự chuyển project, kéo transcript về cuối hoặc chiếm focus vì event từ runtime khác. Unseen chỉ clear theo điều kiện foreground/latest-render đã có.
- Những chỗ đang ghi “One active run at a time” và trạng thái singleton trong UI/docs cần cập nhật khi chức năng thực sự được triển khai; không đổi lời hứa sản phẩm trước lúc đó.

## 7. Attention, dialog và notice

### Attention trong app

Dùng các loại sự kiện có bằng chứng: extension dialog pending, connection/run error và run vừa settled có nội dung mới. Chỉ rõ project/session; click mở đúng nơi. Không suy ra “cần bạn” từ việc model im lặng hoặc tool chạy lâu.

Đề xuất tối đa 64 mục runtime-only; deduplicate theo session/runtime/run revision và loại sự kiện, gộp thông tin lặp. Dialog chưa trả lời luôn có đường truy cập trực tiếp từ registry và không bị eviction bởi lịch sử thông báo. Các mục lỗi/settled cũ có thể gộp hoặc loại theo giới hạn; badge không phóng đại số lần retry thành nhiều task.

Notice tách thành workspace notice và session/runtime notice. Event retry/compaction/lỗi của A không ghi đè status giải thích thao tác của B. Chi tiết diagnostics chỉ hiển thị khi người dùng mở đúng session, theo giới hạn hiện có.

### Extension dialogs

- Lưu request bằng `(runtime key, dialog id)`, không một `Option<Value>` toàn app. Hai runtime có thể có cùng dialog ID.
- Dialog đến từ A khi đang gõ B chỉ tăng attention của A. Chỉ mở editor/confirm khi người dùng mở request; title ghi target rõ ràng.
- Có thao tác để lại xử lý sau và quay sang session khác; thao tác này không gửi cancellation/approval. Cancel/Decline/Confirm gửi đúng response về Bridge của A và không gửi hai lần.
- Giới hạn số lượng và bytes dialog retained; đề xuất 16 request / 256 KiB mỗi runtime. Vượt giới hạn gây lỗi được báo ở runtime đó, không tự trả lời hoặc im lặng thay request cũ.
- Timeout do PI quyết định. Theo protocol đã đọc, không có bảo đảm client nhận một event đóng dialog riêng; theo dõi timeout để bỏ control quá hạn, xử lý late reply/settlement/disconnect và không hứa PI đã chấp nhận câu trả lời chỉ vì ghi vào stdin thành công.
- Khi đổi generation, đóng/loại dialog cũ của generation đó; stale callback không trả lời process mới.
- `set_editor_text` từ A chỉ ghi draft A nếu trống, hoặc thêm recovered text A theo hành vi hiện có. Không ghi đè draft B; notify/status/widget nếu hỗ trợ cũng phải có owner.

## 8. Queue, Stop và input bất đồng bộ

### Queue và Stop

Giữ toàn bộ semantics của [queue recovery](QUEUE_RECOVERY.md), áp dụng riêng từng runtime:

```text
Stop A → clear_queue A → recover đúng text PI trả cho A → abort A → đợi agent_settled A
```

- Clear rejection không gửi abort sau đó. Abort ACK không kết thúc run.
- Chỉ `queue_update` sở hữu pending snapshot. ACK clear cũ/duplicate không xóa snapshot mới hơn.
- Giữ duplicates, thứ tự từng lane và mapping wire-text về original file-reference draft theo đúng owner.
- Clear/Restore/Steer/Follow-up của A không đổi queue, recovered text hoặc mode của B.
- Restore nối vào draft của target và vẫn cần Send rõ ràng. Không dùng snapshot cũ để đoán queue bị mất khi process crash.
- Giữ fallback hai string lanes/whole-lane clear đã có; việc đọc docs PI 1.8.0 không tự nâng capability thành per-item edit/delete.

### File context và clipboard images

Đề xuất chọn quy tắc đơn giản cho MVP: **rời session đang chuẩn bị file sẽ hủy lần chuẩn bị đó, giữ nguyên draft và yêu cầu Send lại**. Đây là completion của một lần Send có I/O trước gửi; không để nó âm thầm gửi sau khi người dùng đã đổi đích. Vẫn giữ một file-preparation job có giới hạn như hiện tại.

Trước dispatch phải xác minh session ID, cwd, runtime key, run revision, draft, mode và trạng thái closing. Cancel/completion lỗi của A chỉ tạo notice tại A; không khóa Send B.

Clipboard preparation tiếp tục dùng session affinity hiện có: ảnh hoàn tất sau khi chuyển view vẫn vào draft session đã paste; session bị xóa thì bỏ kết quả. Giữ giới hạn bốn ảnh/4 MiB PNG mỗi draft và 16 ảnh/16 MiB PNG toàn app. ACK chỉ xóa các image ID đã gửi của đúng session; rejection/crash trước acceptance giữ ảnh để retry thủ công. Ảnh vẫn không persist.

Autocomplete `/` dùng command catalog của runtime đang xem; `@file` dùng đúng session/cwd. Request/result và cache phải vô hiệu khi target/generation không còn khớp. Kiểm tra cả chuỗi Ctrl+V → đổi view nhanh để native shortcut không áp dụng cached composer focus vào B.

## 9. Fair polling, transport và ngân sách

- Giữ strict JSONL LF framing, request correlation, continuous stdout/stderr draining và generation barriers của Bridge.
- Thay poll cố định mỗi bridge bằng API có quota; RuntimeManager chia lượt round-robin và xoay điểm bắt đầu giữa các frame. Không drain A hết rồi mới xét B.
- Mặc định khởi điểm để đo: quantum tám event/runtime, tổng 128 event hoặc khoảng 4 ms reducer work/frame. Kiểm tra deadline giữa các event; một event lớn vẫn có thể vượt budget và phải được đo riêng.
- Không lấy một batch lớn rồi bỏ phần vượt quota. Event chưa xử lý nằm trong mailbox/deferred storage có accounting; giữ thứ tự mỗi process. Không ưu tiên `agent_settled` vượt các event trước nó.
- Khi còn backlog, yêu cầu repaint sớm. Render history chỉ cho view đang xem; background ingestion cập nhật session/status mà không layout toàn bộ transcript nền.
- Chưa tháo Bridge chỉ vì worker finished: phải drain hết trailing records, xử lý exit/fault và giữ generation checks ở mọi nhánh trước khi remove/join.
- `Drop` hiện join worker: normal disconnect/close phải đi qua async lifecycle và chỉ drop khi worker finished. Failure path cũng phải đưa worker còn sống sang cleanup có sở hữu, không join process I/O trên UI thread.
- Đề xuất budget serialized inbound tổng 32 MiB toàn app, tối đa 16 MiB/runtime tính cả các tầng mailbox; outbound queued tổng 16 MiB, tối đa 8 MiB/runtime và vẫn có count bound. Giữ accounting khi chuyển ownership giữa reader/supervisor/UI/writer, không nhân bộ đệm ngoài budget. Đây là điểm khởi đầu cần stress test, không phải giới hạn tổng RSS.
- Các khoản ngoài serialized queues phải được audit riêng: JSON heap expansion, pending/recovery clones, retained history/tools, thumbnail/base64 và layout cache. Giữ các bound đã có, không nhân global image/cache allowance theo số runtime.
- **Cập nhật sau baseline, đã sửa trong source hiện tại:** bỏ chốt supervisor 1 MiB; request/reply, inbound reader và bước chuẩn bị `@file` dùng chung `pi::MAX_JSONL_RECORD_BYTES = 8 MiB`. Kiểm tra toàn bộ serialized record gồm LF trước enqueue, giữ draft/ảnh và kết nối khi quá ngưỡng. Regression offline bao phủ request/reply đúng biên và vượt một byte, LF/CRLF, file context và PNG tổng hợp trên 1 MiB, cùng manual retry. Chi tiết và artifact ở [composer images](COMPOSER_IMAGES.md); đây là sửa transport một runtime, chưa triển khai ngân sách/fair polling nhiều runtime.
- Overflow, timeout hoặc malformed record của A chỉ fault/cleanup A. Không drop terminal events rồi báo completed; không ngắt B hoặc toàn app để giải quyết riêng lỗi A.

Giới hạn hai runtime không phải benchmark RAM/CPU. Trước khi công bố hỗ trợ cần đo release với hai stream và history lớn; nếu reducer một event/history quá nặng, chuyển preparation thích hợp sang worker hoặc ingestion có budget trước khi tăng số runtime.

## 10. Persistence và đóng app

Giữ [persistence boundaries](GUI_PERSISTENCE.md): PI sở hữu transcript/auth/config/runtime; GUI snapshot chỉ có metadata/reference/settings/draft/recovered text đang được hỗ trợ. Active session vẫn serialize bằng ID. Không thêm registry, PID, pending request, inbox, queue, prepared file content, ảnh hoặc “resume task” vào schema 3. Giữ cảnh báo draft/backup plaintext và không đưa prompts, credentials, session contents hoặc private paths vào log mới.

### Close coordinator

1. Close request tạo barrier toàn app: không nhận Send/Connect/management mới; hủy file preparation, vô hiệu composer shortcuts và trình bày các run đang bị ảnh hưởng.
2. Nếu có run, người dùng chọn giữ app mở hoặc dừng các run và đóng. Khi chỉ có kết nối idle, có thể đi thẳng qua shutdown.
3. Với mỗi runtime busy, chạy Stop theo clear → recovery → abort và đợi settlement. Hai runtime được điều phối đồng thời, không cộng các lần chờ blocking trên UI thread.
4. Khi đủ điều kiện, đóng stdin và đợi từng owned process tree theo cơ chế graceful shutdown/deadline hiện có. Sau EOF vẫn drain record cuối, metadata session-file và recovered input.
5. Sau khi mọi runtime được xử lý và không còn effect có thể đổi metadata, flush **final revision** của toàn workspace và chờ đúng save ACK.
6. Chỉ khi barrier runtime và barrier save đều hoàn tất mới `allow_close`; từ đó không mutate snapshot nữa.

Clear/abort/transport failure phải hiện đúng session và trạng thái chưa chắc đã settled. Không báo run thành công hoặc gửi abort sau clear rejection. Close flow cần có đường giữ app mở, retry có chủ đích, hoặc lựa chọn rõ ràng đóng các process thuộc GUI khi graceful Stop không hoàn tất; lựa chọn cuối dùng EOF/deadline/owned-job cleanup, không thao tác process bên ngoài và không tuyên bố đã recover queue không nhận được.

Các lựa chọn Retry saving / Keep app open / Close without waiting for save vẫn có nghĩa hiện tại. Bỏ chờ save không được bỏ qua cleanup owned processes. Keep app open không khởi động lại process/task đã dừng trong close flow. Khi đóng lúc startup, đợi restore để không lưu workspace mặc định tạm.

Restart khôi phục reference/draft/recovered text, toàn bộ PI disconnected, không restore inbox/run và không tự Send. Normal close được kiểm thử riêng với cả hai run/queue; crash chỉ có độ bền của lần snapshot đã commit, không hứa lấy lại pending PI queue hoặc ảnh RAM.

## 11. Các lát cắt triển khai và thứ tự merge

Mỗi lát cắt cần source/tests/docs review được và giữ main sử dụng được. Các tên module mới bên dưới là đề xuất để giới hạn trách nhiệm, chưa phải file đã tồn tại.

| Mốc | Công việc và file chính | Điều kiện hoàn tất / kiểm thử |
| --- | --- | --- |
| **MP0 — xác minh hợp đồng** | Audit toàn bộ tham chiếu `live`, `running`, `active`, launch options, Drop/close và PI operations có shared writes. Chốt identity/slot/outbound limits. Ghi protocol/version matrix trong compatibility. | Có quyết định được ghi lại cho shared settings/auth/extensions và phạm vi PI được thử. Fixture không cần credentials. Chưa bật concurrency nếu còn lỗi có thể viết nhầm transcript. |
| **MP1 — ownership trước concurrency** | Thêm `src/app/runtime.rs` và runtime state/reducer modules; đưa singleton vào registry nhưng vẫn cap một. Chuyển binding/callback/action sang stable ID/runtime key. Tách launch defaults/demo state khỏi Live. | Hành vi một session vẫn chạy; không còn handler protocol đổi `active` hoặc route theo view. Regression image/autocomplete/queue/usage/persistence hiện có pass. |
| **MP2 — chuyển xem khi A chạy** | Sửa `select_session`, `new_session`, navigation/palette và controls theo viewed session. B offline được đọc/soạn; bỏ implicit disconnect/reconnect khi navigation. Giữ giới hạn một kết nối tại mốc này. | A → B → A giữ process/run/draft/reading state; B không nhận event/Stop của A. File prep cancel và image affinity đúng. Đây mới là mốc đọc/soạn song song, chưa claim gửi hai task. |
| **MP3 — hai kết nối độc lập** | Thêm preflight/reservation, slot cap hai, bootstrap không đổi view; thay transport polling theo quota và byte accounting. Mở Connect B + Send B. | Hai fake process stream xen kẽ, request/tool IDs trùng, bootstrap/ACK trễ và third-slot/cwd/session-file conflicts đều đúng owner. Event cuối không mất khi worker finished. |
| **MP4 — cô lập toàn bộ điều khiển** | Hoàn thiện Send/Steer/Follow-up/Clear/Stop, usage/model/commands/retry/error và dialog registry. Session notice thay global runtime notice. | Stop/error/crash/timeout/dialog/model change ở A không làm B idle, mất input hoặc đổi cấu hình hiển thị. Tình huống handled/late ACK được phủ. |
| **MP5 — theo dõi và thao tác xuyên project** | Thêm `src/app/attention.rs`, active-project strip, target labels, registry status cho sidebar/Ctrl+K và Run & queue. Tái dùng theme tokens. | Dialog nền không giành focus; mở đúng session, attention deduplicate; thao tác keyboard và hai theme/cửa sổ hẹp đều dùng được. |
| **MP6 — close và storage barriers** | Thêm close coordinator; tích hợp `persistence.rs`, runtime teardown và final event drain. Chuyển management guard sang toàn registry. | Hai process/descendants được dọn, final snapshot chứa recovery/draft mới nhất; save error/late ACK/cancel/close-without-save đúng. Schema 3 và strict migrations giữ nguyên. |
| **MP7 — kiểm thử phát hành và bàn giao** | Chạy toàn bộ checks, native synthetic review, release performance và bài real-PI có chủ đích; cập nhật README, UI_DESIGN, COMPATIBILITY, SESSION_MANAGEMENT, persistence và feature plan theo kết quả thật. | Có receipt gắn source/artifact; đánh dấu riêng các check chưa làm. Không suy ra native/provider/performance pass từ unit tests hoặc OCR. |

Dependency chính: MP0 → MP1 → MP2 → MP3 → MP4; MP5 có thể prototype sớm nhưng tích hợp sau ownership. MP6 có thể phát triển cùng MP4/MP5, bắt buộc xong trước khi ship MP7. Không phát hành multi-runtime trước khi control isolation và close barriers hoàn tất.

## 12. Ma trận regression tối thiểu

Fixture cần điều khiển được từng process bằng synthetic script/barrier và identity riêng. Ưu tiên handshake có deadline thay cho sleep dựa trên timing may rủi. Fixture controls không được đi vào production RPC API; log chỉ dùng dữ liệu synthetic.

| ID | Tình huống | Bằng chứng cần assert |
| --- | --- | --- |
| T01 | A running, chuyển B rồi về A | Không Connect/Disconnect/Abort ngầm; A tiếp tục nhận stream; draft/reading state của cả hai còn nguyên. |
| T02 | A/B cùng stream, trùng request/tool IDs | Text, tool result, pending response và queue chỉ vào owner; `viewed_session_id` không đổi. |
| T03 | A settled trước prompt ACK trong khi B busy | ACK muộn không hồi sinh A hoặc làm B idle; completion/attention chỉ xuất hiện một lần. |
| T04 | Bootstrap A/B xen kẽ, người dùng chuyển sang C | Ready/history/session-file chỉ commit cho owner, không cướp selection/focus từ C. |
| T05 | `handled` không có run và `handled` kèm extension-started run | Provisional requesting được giải quyết đúng; independent agent activity không bị ACK xóa. |
| T06 | Stop A khi cả A/B có duplicates trong queue | Chỉ A nhận clear rồi abort; recovery đúng text/order; queue snapshot mới sống qua ACK cũ/duplicate. |
| T07 | Clear A bị từ chối | Không abort A sau rejection; B tiếp tục; không tự recover từ snapshot cũ. |
| T08 | A crash/timeout/overflow, B vẫn stream | Chỉ A interrupted/cleanup; không replay; B vẫn gửi/nhận được và giữ focus. |
| T09 | Cùng dialog ID ở A/B, request nền và timeout | Reply đúng bridge/generation, không gửi hai lần; B gõ bình thường; request stale không trả lời process mới. |
| T10 | Model/thinking/usage/catalog khác nhau, stats A đến trễ | Picker/context/commands của B không bị A thay đổi; revision chặn estimate cũ sau compaction/model change. |
| T11 | File prep rồi đổi view; paste ảnh rồi đổi view | File chưa gửi bị cancel và giữ draft A; ảnh vẫn vào A; ACK/rejection chỉ xóa/giữ đúng ảnh đã submit. |
| T12 | Connect C khi đủ hai slot, double Connect, slot đang closing | Không vượt cap hoặc auto evict/send; draft C giữ; chỉ release slot khi worker đã kết thúc và drain xong. |
| T13 | Hai reference trùng PI file; cwd/path aliases | Preflight reservation chặn collision trước Send, bao gồm hai worker hoàn tất đồng thời; missing file không tạo replacement. |
| T14 | Reconnect A, nhận stale record/fault/diagnostic/exit/callback | Runtime mới và B không bị đổi state; generation check áp dụng cả trailing-drain/failure paths. |
| T15 | A burst liên tục, B có control/terminal events | Mỗi runtime được phục vụ trong vòng polling theo quota; không mất thứ tự/terminal record, budget không bị batch ngoài accounting vượt qua. |
| T16 | Close khi hai run có queue, dialog và save đang pending | Dọn đúng owned process trees, recovery tới đúng session; final save sau drain, ACK cũ không cho đóng sớm. |
| T17 | Restart, storage error/external edit, schemas 1/2/3 | Restore disconnected, metadata/draft/recovered đúng; không persist runtime/image/queue/history hoặc overwrite external edit; migration strict giữ original backup. |
| T18 | Rename/move/delete/import khi một runtime nền còn sống | Guard toàn app chặn; không tự Stop/Disconnect. Pin/archive không làm mất đường tìm run/dialog. |
| T19 | Hai theme, narrow/wide, keyboard/overlays | Đích Send/Stop rõ, Run & queue reachable, inbox không che composer, focus/selected-text contrast giữ; native IME/clipboard kiểm riêng. |
| T20 | Đóng worker với backlog, descendant giữ pipe; một process ngoài GUI | Drain final records trước remove; UI không blocking join; cleanup chỉ đúng owned trees, process ngoài GUI còn sống. |

Bổ sung failure injection cho request enqueue/write failure, chuẩn bị identity thất bại, thread/worker startup failure, backend close trong bootstrap và late save ACK sau Keep app open. Không tạo test chỉ lặp cấu trúc implementation; assert dữ liệu, wire actions và state của cả A lẫn B.

## 13. Kiểm chứng và điều kiện ship

### Automated offline

Theo [CONTRIBUTING](../CONTRIBUTING.md):

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
node scripts/check-ui-fonts.mjs
```

Có thể dùng `--offline` cho Cargo khi dependency cache đủ. Tests dùng fake PI/synthetic data; không yêu cầu credentials hoặc model call. Chạy full regressions vì ownership thay đổi nhiều feature đã có, ngoài matrix multi-runtime mới. Kiểm tra Markdown targets và `git diff --check` cho tài liệu.

### Native synthetic

Dùng một GUI process do bài review sở hữu, isolated GUI storage và hai fake PI process. Kiểm thử actual Ctrl+K, project switch, composer, Stop, dialog, image/text clipboard và close/restart ở light/dark, native minimum 960×680 và kích thước rộng. Preserve/restore clipboard; tôn trọng foreground guard và không tương tác GUI/run của người dùng đang mở. LockApp/guard block phải ghi blocked, không thay bằng pass từ OCR/headless.

### Real PI và shared state

Đọc RPC/source PI 1.8.0 trong lượt lập plan chỉ xác nhận hợp đồng để thiết kế; chưa xác nhận nhiều process dùng chung installation/auth/config an toàn. Mốc MP0/MP7 cần đối chiếu version thực sự được launch, bao gồm prompt dispositions, queue/Stop, shutdown, model/thinking, auth refresh, settings writes, extension/MCP shared resources và session-file allocation.

Trên source 1.8.0 đã đọc, RPC model/thinking setters không yêu cầu persist global defaults theo đường gọi đó. Đây là kết luận hẹp về đường gọi source; không suy ra toàn bộ PI operations không có shared writes hoặc version 1.7.0 cũng giống vậy.

Bài chấp nhận real PI dùng hai project thử đã được chọn rõ, mỗi run gửi thủ công; xác minh A tiếp tục khi B gửi, Stop A không ngắt B, resume/history sau reconnect và provider/quota errors. Không đọc/chép credentials để dựng test fixture hoặc âm thầm tách/copy PI config. Nếu concurrency của shared state chưa được xác minh đủ, giữ trạng thái experimental/blocked tương ứng thay vì công bố tương thích.

### Performance

Đo release riêng: một runtime làm baseline; hai stream đồng thời; chuyển view với history dài; tool output lớn; idle và close. Ghi machine/artifact/workload, frame p50/p95/p99, input-to-paint, GUI RSS và tổng owned-process RSS.

Mục tiêu ban đầu đề xuất cho workload ổn định hai stream text 100 delta/giây/runtime: frame p95 ≤ 33 ms và input-to-paint p95 ≤ 100 ms. Cold history/reflow/tool payload lớn đo riêng và báo cả spike, không gộp để che lỗi. Chốt workload/ngưỡng trước khi đo; đây chưa phải số đo hoặc cam kết đã đạt. Dùng kết quả để quyết định có cần giảm ingestion/render work; không tăng cap trên hai trong MVP.

**Definition of done:** luồng mục 1 chạy trọn vẹn, matrix ownership/lifecycle không còn lỗi mở, toàn bộ required checks pass, native/provider/performance evidence được ghi đúng phạm vi, và docs nói rõ cap/Connect/close/restore. Schema không đổi; mọi task/recovery vẫn cần Send rõ ràng. Nếu một bài acceptance chưa thực hiện được thì bàn giao source để review kèm trạng thái còn mở, không gọi đó là nghiệm thu đầy đủ.

## 14. Những quyết định cần xác minh trong quá trình làm

| Câu hỏi | Cách giải quyết / điều kiện |
| --- | --- |
| Hai PI process có shared writes gây lỗi không? | Audit version/source và probe được kiểm soát; đặc biệt auth refresh, settings và extension resources. Không khắc phục bằng GUI tự sửa/copy PI config. |
| Windows path/file identity có đủ cho các launch được hỗ trợ? | Fixture alias/junction/hard-link, failure khi không kiểm tra được; reservation bao phủ cả launch/closing. Không tuyên bố cross-process lock toàn hệ thống. |
| Giữ hợp đồng record khi refactor nhiều runtime ra sao? | Source hiện tại đã thống nhất 8 MiB qua `pi::MAX_JSONL_RECORD_BYTES`, bỏ chốt 1 MiB và có regression text/file/image/base64. MP0/MP3 cần giữ pre-enqueue validation và bổ sung aggregate queue budgets; compatibility với PI thật vẫn cần kiểm tra riêng. |
| Dialog có timeout nhưng không có close event? | Kiểm thử PI version đang hỗ trợ và late-response behavior; UI không biến timeout thành consent hoặc hứa accepted khi chỉ gửi response. |
| Budget đủ cho hai stream/history thực tế? | Synthetic stress và release measurements trước MP7; xử lý event lớn/copy/history nếu vượt mục tiêu, giữ cap hai. |
| Close bị Stop/save failure thì còn đường thoát rõ không? | Native failure cases cho Keep open, Retry, owned-process cleanup và bỏ chờ save; không để final ACK bỏ qua event/recovery còn tới. |

## 15. Trạng thái kiểm tra của chính tài liệu

Lượt lập plan này chỉ đọc source/docs và kiểm tra tài liệu. Chưa thay runtime/UI, chạy hai PI process, gọi provider, benchmark, build hoặc chạy lại suite Rust. Kết quả kiểm thử image feature trước đó không phải bằng chứng multi-runtime. Các mốc MP0–MP7 và T01–T20 phía trên là công việc/tiêu chí cần thực hiện.

Sau lượt lập plan, phần sửa giới hạn transport một runtime đã có 213 offline tests qua, một benchmark ignored, fmt/strict Clippy/locked release/font checks qua như ghi tại [compatibility](COMPATIBILITY.md). Kết quả đó không triển khai hoặc nghiệm thu multi-runtime, native UI, PI/provider thật hay performance.
