# Live RPC alpha 0.3.0 — local test report

Original model/tool checks recorded **December 1, 2026**. This is a tested vertical slice, not full M0–M2 acceptance or portable certification.

## F08 follow-up — December 3, 2026

[Queue capability/manual recovery](QUEUE_RECOVERY.md) adds a **real installed-PI 1.7.0 idle RPC probe** with isolated cwd/agent-dir and offline/resources-disabled flags. Two duplicate steering strings plus an exact CRLF follow-up remained pending through unsupported edit/delete attempts, then whole-queue clear returned all three exactly and pending became 0; exit code 0. There are 33 RPC command types, string snapshots and no per-item identity/mutation. Delivery timing was source-reviewed, not dynamically tested with a model. This probe made no prompt/model/tool run or user-config mutation; it is not another real-provider acceptance run.

F08 has 141 passing offline tests/one ignored measurement, strict checks/two final releases, ten native persistence cases and seven native demo palette/session keyboard/pointer/OCR cases. Those demo UI runs make no PI/model calls and do not exercise live queue controls. Clear confirmation/manual restore/rejection and stale-ACK races have automated coverage; real-model delivery, native live queue and cross-restart resume remain open. F01–F08 implementation is ready for review; original December 1 model/tool evidence below remains tied to its historical artifact.

## Environment and launch boundary

- Windows NT 10.0.26200.0, AMD64; native Rust/egui/eframe 0.31.1 with glow/OpenGL.
- Installed PI CLI **1.7.0**, confirmed through its actual `--version` command. npm launcher resolved to Node and package `bin.pi`; no `cmd.exe` intermediary and no bundled PI/Node.
- Working folder: an isolated copy of the project repository.
- Actual generation: one model from the installed PI instance's configured provider, using its existing authentication. The catalog contained multiple entries; this test does not verify authentication or generation for other entries.
- Read-only test connection: `read,grep,find,ls`; extensions, MCP, skills, prompt templates and context files disabled. Project trust-gated resources skipped through `--no-approve`.
- `--offline` suppresses PI's automatic network activity/catalog refresh. Explicit provider requests still use the network. Tool selection and trust options do not provide OS isolation.

No provider credentials were copied into GUI settings. PI's authoritative session files were read for verification, not rewritten.

## Native interaction results

| Check | Observed result |
| --- | --- |
| App & runtime connection | Connected through the native settings button; dialog closed; discovered model and idle status appeared |
| Real task | Vietnamese text pasted into the native composer and sent with Ctrl+Enter |
| Actual tool | `read` opened `Cargo.toml`; PI recorded success and **4 ms** duration in the final-build test |
| Final response | Correct package name/version and direct-dependency summary; the test task completed successfully |
| Streaming/completion | Text appeared during generation; authoritative final text replaced streamed reconstruction; UI settled after the run |
| New session and resume | New empty session started its own PI process; returning to the original restored messages, context stats and the completed tool with its arguments/result/duration |
| Queue follow-up | A second read-only task read `README.md` (**6 ms**); follow-up `QUEUE_SHOULD_NOT_RUN` was accepted as queued and shown in Run & queue |
| Stop and recovery | Stop cleared the pending queue, then aborted; UI displayed the abort and recovered input rather than running the follow-up |
| Authoritative history | Latest stopped session contained one user task, one successful `read`, final assistant `stopReason: aborted`, and no queued marker in user/assistant message text |
| Manual restore | Restore to composer produced an exact **86-character** match with the original queued task, verified through the clipboard; nothing was submitted automatically; the test draft was then cleared |
| Compact layout | At 960×680, Run & queue opened from the header; scrolling exposed Recovered input and Restore to composer |
| Disconnect/reconnect | Final binary's Disconnect terminated its owned PI process while leaving the GUI open; reconnect resumed the first saved conversation |
| GUI close ownership | Closing a release candidate exited its owned PI process; all **four other Node processes** observed before close remained running. Windows descendant ownership also has fixture coverage |

PI-reported context, token, and cost fields were observed during the test. They are provider-reported session metrics, not independently verified billing or latency measurements.

The test conversation files remain local and are intentionally not included in this repository. They contain session-specific conversation data.

## Defects addressed during integration

- Node rejected a canonical Windows `\\?\` entry path with `EISDIR`; npm launch now supplies the normalized display path. Regression test covers spaces, Vietnamese and canonical paths.
- Discovery and session-directory setup moved into the background launch worker.
- Session switching commits visible selection only after the target bootstrap succeeds; generation barriers discard stale process events.
- Abort acknowledgement no longer claims completion. `agent_settled` owns completion; late start/settled records cannot replace an error/disconnect state.
- Tool history is reconstructed on resume. Tool-call-only assistant messages no longer create empty conversation cards.
- Rejected/unacknowledged inputs remain recoverable, including repeated text; rejection of a follow-up does not terminate the existing run. A newer draft is preserved.
- Settings connection now closes its dialog correctly; project changes are disabled during a live transition.

## Automated verification

The final source passed formatting, strict Clippy, **36 tests**, and a locked release build. Artifact: `target/release/pi-harness-gui.exe`, **4,354,048 bytes**; SHA-256 `f55b2e24f9d6b3e6629bb97610674b877fe92d9b8d876fd5565b676643d229b2`. Tests cover preview state, real reducer/bridge operation with an offline Node fixture, LF/CRLF/split UTF-8 framing, malformed/oversized records, request correlation, completion-before-acknowledgement, crash/no replay, queue-clear/abort ordering, draft recovery, session transition commit/failure, tool-history reconstruction, npm-path handling and Windows owned descendants.

The fixture calls no provider and needs Node on PATH. Real-provider tests above are separate manual interactions. Timeout/backpressure/large-history stress, all dialog types and every provider are not covered by these checks.

## Evidence and remaining work

Live-session screenshots and session-file evidence are local-only and intentionally omitted from the public source tree. The native live interactions are historical local evidence, not a guarantee that every PI installation, provider, or model behaves identically.

At this historical live checkpoint, still unverified/unimplemented: actual portable `pi.exe`; clean-machine/runtime/GPU matrix; GUI persistence and session import; long-history virtualization/disk spooling; real model/thinking changes and other-provider generation; unrestricted tool/resource configuration; real extension/MCP/dialog interactions; profile enforcement; authentication UI; Narrator/AccessKit. No automatic task replay is introduced.

**December 2 follow-ups:** [F03 GUI draft/metadata persistence](GUI_PERSISTENCE.md) is ready for review at its historical 94-test checkpoint. [F04a transcript reading](TRANSCRIPT_READING.md) passed 106 offline tests at its historical checkpoint. The historical [F04b long-history cache](TRANSCRIPT_PERFORMANCE.md) was ready for review with 113 tests/one ignored measurement, two 5,070,336-byte release artifacts and four native synthetic persistence cases passing on both. F04b headless release CPU/wall/RAM measurements and their cold/reflow spikes are separate from native/real-PI performance. Native F04a demo Home/paused-reading OCR passed at 860×620; session return/Jump and the rest of native acceptance remain open after a partial foreground-guarded attempt. Known references/drafts/settings restore with PI disconnected; reading state is runtime-only. Session discovery/import, F03 native save/error/close UI and new real-PI cross-restart regression remain open. F04b adds no new native transcript input/visual acceptance. F03/F04 made no PI/model call and do not extend the historical live evidence above.

**December 3 follow-up:** current [F05 tool timeline](TOOL_TIMELINE.md) is ready for review with 124 passing offline tests/one ignored measurement, strict checks, two 5,095,424-byte artifacts and four native synthetic persistence cases on each hash. Synthetic JSONL tests cover interleaved live tools/history reload, Unicode input/output, error/missing/image/orphan results and duration; headless tests cover narrow/two-theme/keyboard/pointer/exact Copy/focus/composer behavior. F04b GUI binaries and pinned benchmark evidence remain preserved. F05 native review was blocked by LockApp foreground before resize/input/capture; clipboard unavailable/untouched, no native Copy/visual pass, no PI/model or remaining GUI. No real-provider, performance or native acceptance evidence is added to the historical results above.
