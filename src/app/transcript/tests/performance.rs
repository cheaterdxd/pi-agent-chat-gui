//! Explicit, ignored release measurement. Headless egui CPU/layout only; no
//! native window, GPU, PI, network or workspace I/O. Do not assert wall times.
use super::*;
use serde_json::{Value, json};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::Threading::{GetCurrentProcess, GetProcessTimes},
};

#[repr(C)]
#[derive(Default)]
struct ProcessMemoryCounters {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn K32GetProcessMemoryInfo(
        process: *mut std::ffi::c_void,
        counters: *mut ProcessMemoryCounters,
        size: u32,
    ) -> i32;
}

fn process_cpu_ms() -> f64 {
    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // Owned current-process pseudo handle and initialized output structures.
    assert_ne!(
        unsafe {
            GetProcessTimes(
                GetCurrentProcess(),
                &mut created,
                &mut exited,
                &mut kernel,
                &mut user,
            )
        },
        0
    );
    let ticks =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    (ticks(kernel) + ticks(user)) as f64 / 10_000.0
}

fn memory() -> Value {
    let size = std::mem::size_of::<ProcessMemoryCounters>() as u32;
    let mut counters = ProcessMemoryCounters {
        cb: size,
        ..Default::default()
    };
    // The C layout and cb match PROCESS_MEMORY_COUNTERS; the buffer outlives the call.
    assert_ne!(
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) },
        0
    );
    json!({"workingSetBytes": counters.working_set_size, "peakWorkingSetBytes": counters.peak_working_set_size})
}

fn measure(mut frame: impl FnMut(usize), count: usize) -> Value {
    let cpu = process_cpu_ms();
    let mut samples = Vec::with_capacity(count);
    for index in 0..count {
        let started = Instant::now();
        frame(index);
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let cpu = process_cpu_ms() - cpu;
    samples.sort_by(f64::total_cmp);
    json!({
        "frames": count,
        "frameWallMsP50": samples[count / 2],
        "frameWallMsP95": samples[((count as f64 * 0.95).ceil() as usize).saturating_sub(1)],
        "frameWallMsMax": samples[count - 1],
        "processCpuMs": cpu,
        "memoryAfter": memory(),
    })
}

#[test]
#[ignore = "explicit release-only 10,000-message measurement; run scripts/test-transcript-performance.ps1"]
fn measure_long_transcript_release() {
    assert!(
        !cfg!(debug_assertions),
        "Use a release test executable for measurement."
    );
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    ctx.style_mut(|style| style.animation_time = 0.0);
    let mut app = HarnessApp::live(&ctx);
    app.sessions[0].messages = (0..10_000)
        .map(|index| {
            Message::new(
                index % 2 == 0,
                format!(
                    "Message {index}: synthetic — Giữ vị trí đang đọc.\n{}",
                    "Nội dung tiếng Việt, variable height, no real conversation.\n"
                        .repeat(index % 11 + 1)
                ),
            )
        })
        .collect();
    app.sessions[0].tools = (0..64)
        .map(|index| ToolRun {
            id: format!("synthetic-tool-{index}"),
            name: "read".into(),
            input: "{\"path\":\"synthetic-only.txt\"}".into(),
            output: "Synthetic tool output; không chứa dữ liệu thật.\n".repeat(5_000),
            finished: true,
            ..Default::default()
        })
        .collect();
    let bytes: usize = app.sessions[0]
        .messages
        .iter()
        .map(|item| item.text.len())
        .sum();
    let tool_bytes: usize = app.sessions[0]
        .tools
        .iter()
        .map(|item| item.output.len())
        .sum();
    let size = Vec2::new(960.0, 680.0);
    let cold = measure(
        |_| {
            drop(step(&ctx, &mut app, size, vec![]));
        },
        2,
    );
    let warm = measure(
        |_| {
            drop(step(&ctx, &mut app, size, vec![]));
        },
        24,
    );
    let probe = step(&ctx, &mut app, size, vec![]);
    ctx.memory_mut(|memory| memory.request_focus(probe.id.with("keyboard")));
    let navigation = measure(
        |index| {
            let key = match index % 4 {
                0 => Key::Home,
                1 | 2 => Key::PageDown,
                _ => Key::End,
            };
            drop(step(&ctx, &mut app, size, super::key(key)));
        },
        24,
    );
    let streaming = measure(
        |index| {
            app.sessions[0]
                .messages
                .last_mut()
                .unwrap()
                .text
                .push_str("\nSynthetic streaming delta: tiếp tục.");
            let events = if index == 0 {
                super::key(Key::Home)
            } else {
                super::key(Key::PageDown)
            };
            drop(step(&ctx, &mut app, size, events));
        },
        24,
    );
    let narrow_reflow = measure(
        |_| {
            drop(step(&ctx, &mut app, Vec2::new(600.0, 520.0), vec![]));
        },
        2,
    );
    println!(
        "\nPI_GUI_TRANSCRIPT_BENCH {}",
        json!({
            "schemaVersion": 1,
            "scope": "Headless egui release layout/CPU measurement; no native window/GPU/startup/input-to-photon/PI/network/workspace",
            "messageCount": app.sessions[0].messages.len(), "messageUtf8BytesBeforeStream": bytes,
            "toolCount": app.sessions[0].tools.len(), "toolOutputUtf8Bytes": tool_bytes,
            "toolState": "collapsed", "viewportPoints": [960,680], "narrowViewportPoints": [600,520],
            "cold": cold, "warm": warm, "navigation": navigation, "streaming": streaming, "narrowReflow": narrow_reflow,
        })
    );
}
