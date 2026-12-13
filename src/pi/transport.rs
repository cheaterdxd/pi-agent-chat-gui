use super::{
    MAX_JSONL_RECORD_BYTES, TransportBudget,
    budget::{Charged, ConnectionBudget},
    launcher::{self, Launch},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    io::{Read, Write},
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[cfg(test)]
#[path = "transport_budget_tests.rs"]
mod budget_tests;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(5);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(4);

type Queue = Arc<Mutex<Mailbox>>;
struct Mailbox {
    items: VecDeque<Charged<Event>>,
    fault: Option<String>,
    budget: ConnectionBudget,
}
impl Mailbox {
    fn new(budget: ConnectionBudget) -> Queue {
        Arc::new(Mutex::new(Self {
            items: VecDeque::new(),
            fault: None,
            budget,
        }))
    }
    fn push(&mut self, event: Event, size: usize) {
        if self.fault.is_some() {
            return;
        }
        match self.budget.inbound(event, size) {
            Ok(event) => self.items.push_back(event),
            Err(error) => self.fault = Some(error),
        }
    }
    fn forward(&mut self, event: Charged<Event>) {
        if self.fault.is_none() {
            self.items.push_back(event);
        }
    }
    fn take(&mut self) -> Option<Charged<Event>> {
        self.items.pop_front().or_else(|| {
            self.fault.take().map(|error| Charged {
                value: Event::Fault(error),
                charge: None,
                received_at: Instant::now(),
            })
        })
    }
}

#[derive(Debug)]
pub enum Event {
    Started { pid: u32, executable: String },
    Record(Value),
    Diagnostic(String),
    RequestTimeout { id: String, command: String },
    Fault(String),
    Exited { code: Option<i32>, requested: bool },
}
pub struct Envelope {
    pub generation: u64,
    pub event: Event,
    pub received_at: Instant,
    _charge: Option<super::budget::Charge>,
}

/// Each instance owns exactly one process generation. A closed bridge never replays requests.
pub struct Bridge {
    pub generation: u64,
    // Only request/reply enqueue commands; both validate the complete JSONL record first.
    commands: SyncSender<Charged<Value>>,
    budget: ConnectionBudget,
    events: Queue,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    serial: u64,
}
impl Bridge {
    #[cfg(test)]
    pub(crate) fn synthetic_events(
        generation: u64,
        records: Vec<Event>,
        global: TransportBudget,
    ) -> Self {
        let budget = global.connection();
        let events = Mailbox::new(budget.clone());
        for event in records {
            events.lock().unwrap().push(event, 128);
        }
        let (commands, _receiver) = mpsc::sync_channel(32);
        Self {
            generation,
            commands,
            budget,
            events,
            stop: Arc::new(AtomicBool::new(false)),
            worker: None,
            serial: 0,
        }
    }
    #[cfg(test)]
    pub fn start(
        generation: u64,
        launch: impl FnOnce() -> Result<Launch, String> + Send + 'static,
        repaint: eframe::egui::Context,
    ) -> Self {
        Self::start_with_budget(generation, launch, repaint, TransportBudget::default())
    }
    pub fn start_with_budget(
        generation: u64,
        launch: impl FnOnce() -> Result<Launch, String> + Send + 'static,
        repaint: eframe::egui::Context,
        budget: TransportBudget,
    ) -> Self {
        let budget = budget.connection();
        let (commands, receiver) = mpsc::sync_channel(32);
        let events = Mailbox::new(budget.clone());
        let stop = Arc::new(AtomicBool::new(false));
        let (output, shutdown) = (events.clone(), stop.clone());
        let worker_budget = budget.clone();
        let worker = thread::Builder::new()
            .name("pi-gui-bridge".into())
            .spawn(move || {
                let result = launch().and_then(|launch| {
                    supervise(
                        launch,
                        receiver,
                        &output,
                        &shutdown,
                        &repaint,
                        worker_budget,
                    )
                });
                if let Err(error) = result {
                    output.lock().unwrap().push(Event::Fault(error), 1024);
                }
                repaint.request_repaint();
            });
        let worker = match worker {
            Ok(worker) => Some(worker),
            Err(error) => {
                events.lock().unwrap().push(
                    Event::Fault(format!("Could not start PI worker: {error}")),
                    1024,
                );
                None
            }
        };
        Self {
            generation,
            commands,
            budget,
            events,
            stop,
            worker,
            serial: 0,
        }
    }
    pub fn request(&mut self, mut value: Value) -> Result<String, String> {
        if self.stop.load(Ordering::Acquire) {
            return Err("PI is disconnecting.".into());
        }
        self.serial += 1;
        let id = format!("g{}-{}", self.generation, self.serial);
        value["id"] = json!(id);
        let bytes = validate_outgoing_record(&value)?;
        let value = self.budget.outbound(value, bytes)?;
        self.commands.try_send(value).map_err(|_| {
            "PI command queue is full or disconnected; input was not sent.".to_string()
        })?;
        Ok(id)
    }
    pub fn reply(&self, value: Value) -> Result<(), String> {
        if self.stop.load(Ordering::Acquire) {
            return Err("PI is disconnecting.".into());
        }
        let bytes = validate_outgoing_record(&value)?;
        let value = self.budget.outbound(value, bytes)?;
        self.commands
            .try_send(value)
            .map_err(|_| "PI cannot accept the extension response.".to_owned())
    }
    #[cfg(test)]
    pub fn poll(&mut self) -> Vec<Envelope> {
        self.poll_limit(256)
    }
    pub fn has_events(&self) -> bool {
        let mailbox = self.events.lock().unwrap();
        !mailbox.items.is_empty() || mailbox.fault.is_some()
    }
    pub fn poll_limit(&mut self, limit: usize) -> Vec<Envelope> {
        let mut mailbox = self.events.lock().unwrap();
        (0..limit)
            .map_while(|_| mailbox.take())
            .map(|event| Envelope {
                generation: self.generation,
                event: event.value,
                received_at: event.received_at,
                _charge: event.charge,
            })
            .collect()
    }
    pub fn disconnect(&self) {
        self.stop.store(true, Ordering::Release);
    }
    pub fn finished(&self) -> bool {
        self.worker
            .as_ref()
            .is_none_or(|worker| worker.is_finished())
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.disconnect();
        if let Some(worker) = self.worker.take() {
            if worker.is_finished() {
                let _ = worker.join();
            } else {
                // Exceptional teardown must not join pipe/process IO on the UI thread.
                // The worker still owns shutdown and its unique process-tree job.
                let _ = thread::Builder::new()
                    .name("pi-gui-reaper".into())
                    .spawn(move || {
                        let _ = worker.join();
                    });
            }
        }
    }
}

fn validate_outgoing_record(value: &Value) -> Result<usize, String> {
    let bytes = serde_json::to_vec(value)
        .map_err(|error| error.to_string())?
        .len()
        .saturating_add(1);
    if bytes > MAX_JSONL_RECORD_BYTES {
        return Err(format!(
            "The message exceeds the GUI's {} MiB JSONL record limit; nothing was sent.",
            MAX_JSONL_RECORD_BYTES / (1024 * 1024)
        ));
    }
    Ok(bytes)
}

/// Split only on LF; UTF-8 and U+2028/U+2029 can straddle arbitrary reads.
pub(super) fn read_records(
    mut read: impl Read,
    mut emit: impl FnMut(Value) -> bool,
) -> Result<(), String> {
    let mut record = Vec::new();
    let mut bytes = [0_u8; 8192];
    loop {
        let count = read
            .read(&mut bytes)
            .map_err(|e| format!("Read PI stdout: {e}"))?;
        if count == 0 {
            if !record.is_empty() {
                return Err("PI closed stdout in the middle of a JSONL record.".into());
            }
            return Ok(());
        }
        for byte in &bytes[..count] {
            if *byte == b'\n' {
                if record.last() == Some(&b'\r') {
                    record.pop();
                }
                if !record.is_empty() {
                    let value = serde_json::from_slice(&record)
                        .map_err(|e| format!("Invalid PI JSONL record: {e}"))?;
                    if !emit(value) {
                        return Ok(());
                    }
                }
                record.clear();
            } else {
                // Reserve one byte for this byte and one for the terminating LF.
                if record.len().saturating_add(2) > MAX_JSONL_RECORD_BYTES {
                    return Err(format!(
                        "PI JSONL record exceeded the {} MiB limit.",
                        MAX_JSONL_RECORD_BYTES / (1024 * 1024)
                    ));
                }
                record.push(*byte);
            }
        }
    }
}

fn supervise(
    launch: Launch,
    commands: Receiver<Charged<Value>>,
    output: &Queue,
    stop: &Arc<AtomicBool>,
    ctx: &eframe::egui::Context,
    budget: ConnectionBudget,
) -> Result<(), String> {
    let mut command = launch.command()?;
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (mut child, job) = launcher::spawn(command)?;
    let stdin = child.stdin.take().ok_or("PI stdin unavailable")?;
    let stdout = child.stdout.take().ok_or("PI stdout unavailable")?;
    let stderr = child.stderr.take().ok_or("PI stderr unavailable")?;
    let input = Mailbox::new(budget);
    let reader_queue = input.clone();
    let read_ctx = ctx.clone();
    let reader_stop = stop.clone();
    let reader = thread::spawn(move || {
        let result = read_records(stdout, |record| {
            let size = record.to_string().len().saturating_add(1);
            let mut mailbox = reader_queue.lock().unwrap();
            mailbox.push(Event::Record(record), size);
            let healthy = mailbox.fault.is_none();
            read_ctx.request_repaint();
            healthy
        });
        if let Err(error) = result {
            reader_queue.lock().unwrap().push(Event::Fault(error), 1024);
        } else if !reader_stop.load(Ordering::Acquire) {
            reader_queue.lock().unwrap().push(
                Event::Fault("PI closed its RPC stdout unexpectedly.".into()),
                1024,
            );
        }
        read_ctx.request_repaint();
    });
    // Diagnostics are drained independently. Retain only a bounded tail; never interpret as JSONL.
    let diagnostic_tail = Arc::new(Mutex::new(VecDeque::<u8>::new()));
    let tail = diagnostic_tail.clone();
    let diagnostics = thread::spawn(move || {
        let mut stderr = stderr;
        let mut bytes = [0_u8; 4096];
        while let Ok(count) = stderr.read(&mut bytes) {
            if count == 0 {
                break;
            }
            let mut tail = tail.lock().unwrap();
            for byte in &bytes[..count] {
                if tail.len() >= 16 * 1024 {
                    tail.pop_front();
                }
                tail.push_back(*byte);
            }
        }
    });
    let (writer_tx, writer_rx) = mpsc::sync_channel::<Charged<Value>>(32);
    let writer_queue = input.clone();
    let writer = thread::spawn(move || {
        let mut stdin = stdin;
        for value in writer_rx {
            let result = serde_json::to_writer(&mut stdin, &value.value)
                .map_err(std::io::Error::other)
                .and_then(|_| stdin.write_all(b"\n"))
                .and_then(|_| stdin.flush());
            if let Err(error) = result {
                writer_queue
                    .lock()
                    .unwrap()
                    .push(Event::Fault(format!("Write PI stdin: {error}")), 1024);
                break;
            }
        }
        // Closing stdin requests PI's orderly runtime cleanup.
    });
    let mut writer_tx = Some(writer_tx);
    let mut pending: HashMap<String, (String, Instant)> = HashMap::new();
    let mut closing = None;
    let mut faulted = false;
    output.lock().unwrap().push(
        Event::Started {
            pid: child.id(),
            executable: launch.executable.description,
        },
        4096,
    );
    ctx.request_repaint();
    let exit_code;
    loop {
        let mut events = Vec::new();
        {
            let mut input = input.lock().unwrap();
            while let Some(event) = input.take() {
                events.push(event);
            }
        }
        for event in events {
            if let Event::Record(value) = &event.value
                && value["type"] == "response"
                && let Some(id) = value["id"].as_str()
            {
                pending.remove(id);
            }
            if matches!(event.value, Event::Fault(_)) {
                faulted = true;
            }
            output.lock().unwrap().forward(event);
            ctx.request_repaint();
        }
        if output.lock().unwrap().fault.is_some() {
            faulted = true;
        }
        if closing.is_none() {
            loop {
                match commands.try_recv() {
                    Ok(value) => {
                        let id = value.value["id"].as_str().unwrap_or_default().to_string();
                        let name = value.value["type"].as_str().unwrap_or_default().to_string();
                        if writer_tx.as_ref().unwrap().try_send(value).is_err() {
                            output.lock().unwrap().push(
                                Event::Fault("PI stdin stopped accepting commands.".into()),
                                1024,
                            );
                            faulted = true;
                            break;
                        }
                        if name != "extension_ui_response" {
                            pending.insert(id, (name, Instant::now()));
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        stop.store(true, Ordering::Release);
                        break;
                    }
                }
            }
            if let Some((id, (name, _since))) = pending
                .iter()
                .find(|(_, (name, since))| {
                    name == "get_commands" && since.elapsed() > DISCOVERY_TIMEOUT
                })
                .map(|(id, value)| (id.clone(), value.clone()))
            {
                pending.remove(&id);
                output
                    .lock()
                    .unwrap()
                    .push(Event::RequestTimeout { id, command: name }, 512);
                ctx.request_repaint();
            }
            if let Some((name, _)) = pending
                .values()
                .find(|(_, since)| since.elapsed() > REQUEST_TIMEOUT)
            {
                output.lock().unwrap().push(Event::Fault(format!("PI did not acknowledge {name} within 30 seconds. Connection stopped; the task will not be retried automatically.")), 1024);
                faulted = true;
            }
            if stop.load(Ordering::Acquire) || faulted {
                closing = Some(Instant::now());
                writer_tx.take();
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_code = status.code();
                break;
            }
            Ok(None) => {}
            Err(error) => {
                output
                    .lock()
                    .unwrap()
                    .push(Event::Fault(format!("PI process status: {error}")), 1024);
                let _ = child.kill();
                let _ = child.wait();
                exit_code = None;
                break;
            }
        }
        if closing.is_some_and(|since| since.elapsed() > SHUTDOWN_TIMEOUT) {
            let _ = child.kill();
            let _ = child.wait();
            exit_code = None;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    writer_tx.take();
    // Closing this unique job also terminates any remaining descendants that hold pipe handles.
    drop(job);
    let _ = writer.join();
    let _ = reader.join();
    let _ = diagnostics.join();
    // Flush the final records before Exited; successful fast completions must not disappear at EOF.
    {
        let mut input = input.lock().unwrap();
        let mut output = output.lock().unwrap();
        while let Some(event) = input.take() {
            output.forward(event);
        }
        let bytes = diagnostic_tail
            .lock()
            .unwrap()
            .iter()
            .copied()
            .collect::<Vec<_>>();
        if !bytes.is_empty() {
            output.push(
                Event::Diagnostic(String::from_utf8_lossy(&bytes).into()),
                bytes.len(),
            );
        }
        output.push(
            Event::Exited {
                code: exit_code,
                requested: stop.load(Ordering::Acquire),
            },
            256,
        );
    }
    ctx.request_repaint();
    Ok(())
}
