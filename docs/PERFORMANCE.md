# Release measurements

These are local observations, not controlled performance acceptance. Historical preview figures are kept separately from the live build.

## Current F08 queue checkpoint — December 3, 2026

Both GUI artifacts are **5,165,568 bytes** (+2,560 from F07). Exact hashes and archived evidence are in [QUEUE_RECOVERY.md](QUEUE_RECOVERY.md). **141 tests pass, one measurement ignored**; strict checks and two locked release builds pass. Ten native persistence cases and seven guarded native demo keyboard/pointer/OCR cases pass. The separate real installed-PI idle-queue RPC probe ran without model/tool execution. These checks add **no CPU/RAM/startup/FPS/native-latency measurement**. Build, readiness and smoke safeguard durations are not performance results. No dependency/font/worker/polling timer was added. F04b's pinned benchmark/raw reports and cold/reflow/worst-frame limits remain historical and do not measure F05–F08.

## F05 tool timeline — December 3, 2026 (historical)

GUI artifacts at F05 were **5,095,424 bytes** each (+25,088 bytes from F04b). Standard SHA-256: `5b495677a9786e92c1a225e47faa062ac09899319abcfbc1e9c0033b6ff9f960`; review: `01b341a70444bfd78e1d22dd8fb2012548d5630f2cfa550f94815499096b9194`. Both passed four native synthetic persistence cases on their own hashes; no PI/model or remaining GUI. Source passes **124 tests**, with one explicitly ignored measurement, fmt/check/strict Clippy and both locked release builds. No dependency/font/worker/timer added. Closed tool rows use bounded ingestion summaries and never clone/layout full output; regression assertions are functional, not timing measurements. F05 adds no CPU/RAM/startup/FPS/latency benchmark. Native UI was blocked before resize/input/capture by LockApp; clipboard unavailable/untouched, no native Copy/visual pass. See [F05 behavior, artifacts and limits](TOOL_TIMELINE.md).

F04b GUI binaries are preserved under `.local/checkpoints/f04b/{standard,review}/pi-harness-gui.exe`; original pinned benchmark executables/raw reports remain unchanged. Results below belong to that checkpoint and do not measure F05–F08.

## F04b long history — December 2, 2026 UTC

GUI artifacts at the historical F04b checkpoint were **5,070,336 bytes** each (+10,240 bytes from F04a). Standard SHA-256: `8a58bde88a277cb476aea339e7f1be75392af95df2a342d5e6eafae577895d08`; review: `4402313d387624542725faa314d10e6455d457fcaa230994e5c6743d086e182e`. Both passed four native synthetic persistence cases on their own hashes; no PI/model or remaining GUI. Source passes **113 tests**, with one explicitly ignored measurement, fmt/check/strict Clippy and both locked release builds. No dependency/font/worker/timer added. See [F04b behavior, verification and limits](TRANSCRIPT_PERFORMANCE.md).

### Method

- Headless release **test** executable, rendering `HarnessApp::conversation` through `egui::Context::run`. This measures CPU/layout wall time, aggregate process CPU and Windows process working/peak working set. It does **not** include a native window, eframe update/transport polling, GPU presentation, input-to-photon, startup, PI/network or GUI storage.
- Intel Core **i5-9300H**, 4 cores/8 logical processors, Acer Nitro AN515-54, **34,194,706,432 bytes RAM**; Windows 11 Pro **10.0.26200**. Rust MSVC **1.100.1**, egui/eframe **0.31.1**; size-optimized release profile, thin LTO, one codegen unit, stripped. Active GPU is irrelevant to this headless measurement.
- Identical synthetic fixture: **10,000 variable-height Vietnamese messages**, **4,538,560 bytes UTF-8**, and **64 finished/collapsed tools** with **18,240,000 bytes output**. Viewport 960×680 points, narrow reflow 600×520. No real conversation is used.
- Three fresh processes per version, baseline first and candidate later; no randomization or hardware power/thermal control. Cold: 2 frames; warm: 24; navigation: 24 (Home/PageDown/PageDown/End); streaming: 24 with a delta appended before each frame; narrow reflow: 2. These are single-process observations, not a cross-machine acceptance result.
- Wall clock surrounds each headless frame. Harness P50 uses the upper median (13th of 24); P95 uses nearest rank (23rd of 24). Table cells are the **median across three per-run summaries**, not pooled percentiles. Maxima and ranges are retained. CPU is kernel+user process-time delta across all 24 frames, not CPU utilization; counters have coarse granularity. Working set is whole-process resident memory at that phase, not cache size, heap allocations or total system RAM.

### Results

| Metric | Before | After |
| --- | ---: | ---: |
| Warm frame P50, ms | 57.196 | 3.6093 |
| Warm frame P95, ms | 59.1383 | 4.2867 |
| Warm per-run worst frame, ms | 59.8491 | **126.743** |
| Navigation frame P95, ms | 58.0274 | 4.3320 |
| Streaming frame P95, ms | 60.4946 | 4.3765 |
| Process CPU / 24 warm frames, ms | 1,375 | 218.75 |
| Process CPU / 24 navigation frames, ms | 1,359.375 | 93.75 |
| Process CPU / 24 streaming frames, ms | 1,375 | 93.75 |
| Working set after warm, MiB | 786.21 | 53.57 |
| Cold frame maximum, ms | 592.73 | 609.83 |
| Narrow-reflow frame maximum, ms | 591.78 | 586.44 |
| Cold-phase peak working set, MiB | 790.59 | 764.44 |
| Process peak working set through reflow, MiB | 1,498.75 | 782.59 |

All three runs are included. Warm P50 ranges: before **57.1764–58.3135 ms**, after **3.4750–6.4397 ms**. Streaming P95: before **57.5691–61.0528 ms**, after **4.2182–4.5245 ms**. The after warm maximum is **123.4093–151.7791 ms**, worse than baseline **59.4325–67.9611 ms**; do not hide it behind P95. Cold/reflow maxima remain **584.7–688.5 ms** across candidate runs. Galley-cache reclamation is a plausible explanation for the post-cold spike and resident-memory drop, **not a profiler-confirmed cause**. No flat frame-time, native responsiveness or startup improvement is established.

The optimization removes whole-history text cloning and skips unchanged offscreen widget/layout work, while retaining a bounded height cache. It still scans/hashes all text and builds row geometry each frame. Unknown/changed rows and width/style/scale/session invalidations still need exact layout; histories beyond the 16,384-entry cap take the uncached path for excess rows. These cold/reflow spikes and O(history) work remain material limits.

### Reproducible evidence

Raw local reports: `.local/transcript-performance/{before,after}.json`; pinned binaries: `{before,after}-tests.exe`; derived `.local/transcript-performance/comparison.json`. Source hash of the unchanged measurement harness: `cb68e59dfe046f95dcd58abcc20cdd26df93b76edcec8c27c76e81d01f70003c`.

| Pinned test executable | Bytes | SHA-256 |
| --- | ---: | --- |
| Before | 4,833,792 | `effb8f4e1761387df8a45d1a228bb2addb0f2c5f4a6cbbd17a92d61c8e888406` |
| After | 4,876,288 | `d7762e474c38183bca7439a6d7f5756dd9a5126e36d9ff299042570e4b35a010` |

These are test harnesses, **not the GUI release executable**. `scripts/compare-transcript-performance.mjs` checks pinned executable hash/size, identical hardware/fixture/sample counts and measurement-source hash before summarizing. The first reports captured a narrower source manifest; the current runner includes cache/fixture/script hashes and distinguishes a supplied executable from a source build. Preserve earlier labels/reports; use a fresh label for subsequent runs. Local report times are December 3 UTC+07, still December 2 UTC.

## Transcript reading — December 2, 2026 (historical F04a)

- Standard release at this checkpoint: `target/release/pi-harness-gui.exe`, **5,060,096 bytes**, SHA-256 `43be49ec5656f58eaab66bbcf53633703ebb6a082756fbdd5deb090c4df2e619`.
- Review release: `target/ui-review/release/pi-harness-gui.exe`, **5,060,096 bytes**, SHA-256 `cc59b2a67d4e0fc1f12f852852fc6bbb8a41afa6ff482b54d28cc382ad7d0abb`. Both passed all four native synthetic persistence regression cases separately on these hashes; no PI/model, at most one GUI and zero remaining GUI.
- Increase from each F03 artifact: **19,456 bytes**. No dependency, font, runtime, worker or polling timer added. Reading state keeps at most primary/next/previous anchors plus offset per stable session; GUI-only IDs/state are not persisted.
- **106 tests**, fmt/offline check/strict Clippy and both locked release builds passed with Rust 1.100.1. Declared Rust minimum 1.89 remains untested. Headless reflow/selection/keyboard/geometry and idle-repaint assertions are functional checks, not performance measurements.
- Native demo Home/paused-reading labels were confirmed with OCR at 860×620; the last attempt lost foreground before session return. Previous return clicks were not confirmed. Full native Jump/session/selection/two-theme and direct visual review remain open. See [TRANSCRIPT_READING.md](TRANSCRIPT_READING.md) for exact scope and local reports.
- At F04a, full transcript cloning/layout was still present and no performance improvement was claimed. F04b above now removes cloning and adds measured-height culling with headless CPU/RAM/wall measurements. Native startup/latency/GPU acceptance remains open; harness waits/timeouts are safeguards.

## GUI draft/metadata persistence — December 2, 2026 (historical)

- Standard release at this checkpoint: `target/release/pi-harness-gui.exe`, **5,040,640 bytes**, SHA-256 `239e368af8c5a5ea1750ea9e64ae34d69e77440ddf8f5e1fc0b8f9616e3b0421`.
- Review release: `target/ui-review/release/pi-harness-gui.exe`, **5,040,640 bytes**, SHA-256 `c41ed6977c4afdacd1231747754c09e06f95333f54ef0250f2b4756a5db9332c`. Both final artifacts passed native synthetic persistence smoke separately, tied to these hashes; earlier diagnostic build hashes are superseded.
- Increase from each F02 artifact: **165,888 bytes**. F03 adds serde derive, Windows filesystem API support and one storage worker with a bounded latest-snapshot mailbox; no bundled runtime/frontend/font. Writes are debounced at 350 ms with a 2-second continuous-dirty deadline; Windows access/sharing retries are bounded to 100 ms per replace. These are implementation limits, not measured latency.
- **94 tests**, fmt, strict offline Clippy and both locked release builds passed on final source using Rust 1.100.1. The declared Rust 1.89 minimum has not been tested separately. Native file-state checks cover fresh start/normal-close ACK, stable IDs/cwd/Unicode draft/settings/references, backup/corrupt-primary preservation and demo isolation. Both reports state no PI/model call, at most one GUI and zero remaining GUI processes. See [GUI_PERSISTENCE.md](GUI_PERSISTENCE.md).
- A separate final-artifact native visual/keyboard attempt was blocked by foreground guard before input/capture; it closed gracefully with no GUI remaining. File-state smoke does not establish UI/IME/accessibility/DPI/real-PI resume/power-loss acceptance.
- No new CPU/RAM/startup/latency/GPU benchmark was taken. Storage/smoke timeouts are safeguards. Historical process samples and F01/F02 native evidence below belong to their own artifacts.

## Composer context meter — December 2, 2026 (historical)

- Standard release at this checkpoint: `target/release/pi-harness-gui.exe`, **4,874,752 bytes**, SHA-256 `9ca0f8820eb77ba8a87b3fe7bfc0f4ecb89d7112b9cb9a2b82a3633976049096`.
- Review release: `target/ui-review/release/pi-harness-gui.exe`, **4,874,752 bytes**, SHA-256 `28c4c435c0665ef571bb98d0444012dbfd0ac1deb3d7465384fe12983b54b8a9`. Only this review artifact was launched at this checkpoint; these are distinct artifacts.
- Increase from each F01 artifact: **40,448 bytes**. No dependency, font, runtime, worker or background polling timer was added. Stats refresh follows bootstrap, settled runs, model ACK and compaction; render-only frames are covered by a no-polling test.
- **68 tests**, fmt, offline check, strict Clippy and both locked release builds passed. Automated layout/keyboard/state checks cover both themes at 860×620, 960×680 and 1440×900. The native window opened, but the foreground guard blocked input/capture; it closed gracefully and no GUI remained. No PI/model call or new native visual acceptance is claimed. See [CONTEXT_METER.md](CONTEXT_METER.md).
- No new CPU/RAM/startup/latency/GPU benchmark was taken. The existing process samples and F01 native smoke below belong to their historical artifacts.

## Windows single instance — December 2, 2026

- Standard release at this checkpoint: `target/release/pi-harness-gui.exe`, **4,834,304 bytes**, SHA-256 `4be95fb8f647facd12418472c7c1affc3df7d812902b1ba8a23e4c62eed9bcd2`.
- Review release: `target/ui-review/release/pi-harness-gui.exe`, **4,834,304 bytes**, SHA-256 `bf489a5ede9ed3bd1df39c3fe3b9ee990399d47a160b88660da5174cf570a287`. These are distinct build artifacts; both were exercised together in native smoke.
- Increase from the compact-icon checkpoint: **8,704 bytes**. Added direct use of the already-transitive `raw-window-handle = 0.6.2` and User32 APIs in the existing `windows-sys = 0.61.2`; no bundled runtime. The singleton path has no primary idle worker/timer/IPC server; only secondary startup retries.
- **56 tests**, fmt, strict Clippy and both locked release builds passed. Native demo startup/marker, duplicate from a different executable location, one retained primary, minimized restoration, foreground and close/reopen passed; see [SINGLE_INSTANCE.md](SINGLE_INSTANCE.md). No GUI remains running after smoke cleanup; no PI/provider call was made.
- No new CPU/RAM/startup/latency/GPU benchmark was taken. Native smoke deadlines are safety limits, not measured startup acceptance. The preceding UI's visual, IME and accessibility acceptance remains separate.

## Compact utility icons — December 2, 2026

- Release build at this checkpoint: `target/ui-review/release/pi-harness-gui.exe`, **4,825,600 bytes**, SHA-256 `121a44b7583f801dbaed515aac4d5cc56a340f5b7e50170e5163c949691c82fe`.
- **48 tests**, fmt, strict Clippy and `cargo build --locked --release --target-dir target/ui-review` passed. Icons are drawn with existing egui primitives; no dependency, font or runtime was added.
- Normal-release GUI PID **15624** remained open; its executable at `target/release/pi-harness-gui.exe` was preserved at the selected-button checkpoint hash below. No new GUI or provider generation was started. This update has no new startup/RAM/CPU/rendering benchmark or native screenshot evidence.

## Composer model-picker and control-radius update — December 2, 2026

- Selected-button checkpoint executable: **4,818,432 bytes**; at that checkpoint `target/release/pi-harness-gui.exe` and `target/ui-review/release/pi-harness-gui.exe` were identical. SHA-256: `27f16d08963b76fe0099dbd324471ac98e5b90d3fe33e8021bb6409f478a4de8`.
- **47 tests**, fmt, strict Clippy and locked release build passed (46 tests at the original picker checkpoint). No new dependency, font or bundled runtime was added.
- Catalog rows use the egui scroll-area virtualizer. This is an implementation choice, not a measured latency/large-catalog acceptance result.
- No controlled startup, RAM/CPU, latency or GPU benchmark was taken. Native process/foreground limitations and the actual automated checks are in [MODEL_PICKER.md](MODEL_PICKER.md). All measurements below refer to their own historical builds.

## Chat/font update — December 2, 2026

- Release executable: **4,774,912 bytes**, approximately **4.55 MiB**, at `target/ui-review/release/pi-harness-gui.exe`. SHA-256: `3e8c22d1e0a5f1d0a75717255fed6d1923a7813e78884cd7331136fafe9a4c9a`.
- Embeds Be Vietnam Pro Regular/Medium/SemiBold and SIL OFL license, alongside egui fallback/monospace; the three font files total **405,664 bytes** before linking/compression. No PI or Node runtime is bundled.
- **39 tests**, fmt, strict Clippy and the release build passed. Native chat/control interactions were exercised; see `CHAT_UI_REWORK.md`.
- At that checkpoint the build used a separate target directory to preserve an already-open live app; the normal `target/release` executable still belonged to the preceding checkpoint. The model-picker follow-up above subsequently updated both artifact paths. The process measurements below remain historical.
- No new controlled RAM, latency, startup or GPU benchmark was taken; the earlier sample is not a measurement of the new font/UI build.

## Live RPC alpha 0.3.0 — December 1, 2026

- Release executable: **4,354,048 bytes**, approximately **4.15 MiB**, uncompressed; same size-optimized Rust/egui/glow profile described below, with JSON transport and Windows process ownership added.
- OS: Windows NT 10.0.26200.0, AMD64. Rust: 1.100.1. PI: installed npm **1.7.0**, using its existing Node runtime.
- Hardware: Intel Core i5-9300H, 4 cores / 8 logical processors; 31.85 GiB usable system RAM. Detected graphics: Intel UHD Graphics 630 (driver 31.0.101.2145) and NVIDIA GeForce GTX 1050 (32.0.15.8228). The active OpenGL adapter was not independently recorded.
- Real task generation/tool use, session resume, queue/Stop/recovery and disconnect were exercised on the final release. See `LIVE_TEST_REPORT.md`.
- Fmt, strict Clippy, **36 tests**, and locked release build passed.
- Sample: 1440×940 light-mode window, first completed read-task session resumed, two sessions in memory, tool details collapsed, empty focused composer, connected/idle PI. Read-only mode disabled extensions/MCP/skills/templates/context files. Each process was sampled across the same five-second interval after the run settled.

| Metric | GUI | GUI-owned PI / Node |
| --- | ---: | ---: |
| Working set | 91.42 MiB | 86.05 MiB |
| Private memory | 38.73 MiB | 82.83 MiB |
| CPU time accrued over 5 seconds | 0.1562 seconds | 0 seconds |

Process CPU time is not normalized across CPU cores. Working-set/private-memory values measure different things and should not be added together. This is one local sample with no MCP descendants, not a steady-state/idle budget or a comparison against another framework. GPU memory, active-adapter selection, cold/warm startup distributions, high-throughput streaming, long-history layout, background/focus behavior and clean-machine dependencies still need controlled tests.

The GUI remains below the experimental 15 MiB executable target at this checkpoint. The ≤2-second interactive-startup target and RAM/latency budgets have not been accepted. No runtime or font assets are bundled beyond the configured egui fallback fonts; system Segoe UI and the user's PI/Node installation remain separate.

## Historical preview 0.2

- Latest panel-clarity release executable: **4,065,792 bytes**, about **3.88 MiB**, uncompressed, same Rust/egui/glow stack and release profile as below.
- Native app title: **PI GUI**. Built/launched with projects, multiple sessions per project, compact Session setup, separate Model providers/Agent profiles settings, and Run & queue access on narrow windows.
- Fmt and clippy (`-D warnings`): passed; unit tests: **17 passed, 0 failed**.
- Tests cover project/session separation, defaults for new sessions only, independent model overrides, explicit snapshot refresh, project-scoped resources and running-state guards.
- Earlier 0.2 screenshots inspected: `providers-v2.png`, `harness-profiles-v2.png`, `project-sessions-v2.png`, `applied-config-v2.png`.
- Latest panel-clarity evidence: `layout-clarity-*.png`, captured from the native release at resize targets 1440×940 and 960×680. Current-session image viewing is unavailable, so headings/controls/queue removal were checked using Windows OCR and native interactions. No full visual acceptance is claimed.
- Provider auth/connectivity, PI runtime activation, persistence, long-transcript performance, clean-machine dependencies and actual IME input remain unverified.
- No fresh RAM/CPU benchmark was taken for 0.2. The following process measurements are historical 0.1 observations and must not be presented as measurements for the updated app.

## Historical preview 0.1

## Build

- OS: Windows NT 10.0.26200.0, AMD64.
- Toolchain: rustc 1.100.1 (20ddd0171, 2026-11-25).
- GUI: eframe/egui 0.31.1, glow/OpenGL; default fonts enabled; no WebView.
- Profile: release, size optimization, thin LTO, one codegen unit, symbols stripped.
- Executable: `target/release/pi-harness-gui.exe`.
- Executable size: **3,980,288 bytes**, about **3.80 MiB**, uncompressed. System Segoe UI is loaded on Windows, not bundled.
- No PI process, MCP server, model or browser was started by the app.

## One local process sample

After displaying a new demo conversation and a simulated reply, with the composer still focused:

| Metric | Observation |
|---|---|
| GUI working set | 77.25 MiB |
| GUI private memory | 104.84 MiB |
| CPU time accrued over 5 seconds | 0.25 seconds (process CPU time, not normalized across CPU cores) |

This is not an idle performance acceptance result. Hardware/GPU memory, cold/warm startup distributions, renderer comparisons, 10,000-message virtualization, focus-related repaint behavior and steady-state measurements still need controlled testing at M0–M5. Do not extrapolate these numbers to PI/MCP runtime use.

## Verification actually run

- `cargo fmt --all -- --check`: passed.
- `cargo clippy --locked --all-targets -- -D warnings`: passed.
- `cargo test --locked`: 7 passed, 0 failed.
- `cargo build --locked --release`: passed; native executable launched.
- Native screenshot inspection: initial transcript/timeline, settings, dark appearance, and a new conversation with Vietnamese text pasted from the clipboard and submitted with Ctrl+Enter.
- Actual Vietnamese IME composition, accessibility/screen reader, clean-machine dependencies and supported Windows/GPU matrix: not yet tested.

The Windows Build Tools installer requested a restart to finish installation. Native builds succeeded in the current session; this does not replace verifying the toolchain after a restart.
