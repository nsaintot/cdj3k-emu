//! CtrlStream, the two-way connection to the `ctrl.sock` virtio-serial port.
//!
//! It connects to `{socket_dir}/ctrl.sock`, a Unix socket server that QEMU
//! creates. A background thread owns the UnixStream, reads MOSI LED frames of
//! the model's length and stores the latest in `state`. The write half is
//! cloned and shared, so `inject()` can send MISO frames from any thread.

use cdj3k_emu_platform::local_socket::LocalStream as UnixStream;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use cdj3k_emu_panel::mosi_frame::MOSI_SIZE;

/// The wait before retrying `connect()` when `ctrl.sock` is missing or refuses
/// the connection.
const RECONNECT_DELAY: Duration = Duration::from_secs(2);

/// Code that sees every MOSI frame the guest sends, on the stream thread.
pub type FrameObserver = Box<dyn FnMut(&[u8]) + Send>;

#[derive(Clone)]
pub struct LedState {
    pub frame: Vec<u8>,
}

impl Default for LedState {
    fn default() -> Self {
        Self {
            frame: vec![0u8; MOSI_SIZE],
        }
    }
}

/// The LED frames handed from the stream thread to [`CtrlStream::take_into`].
#[derive(Default)]
struct Exchange {
    /// The latest changed frame, until it is taken.
    fresh: Option<LedState>,
    /// The buffer the last take replaced, which the stream thread reads into
    /// next.
    spare: Vec<u8>,
}

/// Locks `m`. A panic on another thread while it held the lock leaves the
/// data usable, so the poison is ignored.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct CtrlStream {
    state: Arc<Mutex<Exchange>>,
    writer: Arc<Mutex<Option<UnixStream>>>,
    sock_path: PathBuf,
    /// The most recently received MOSI frame, updated whether or not the
    /// repaint gate updates `state`. Observers such as the deferred debug
    /// viewport read live wire bytes from it without depending on the main
    /// viewport's update cycle.
    latest_mosi: Arc<Mutex<Vec<u8>>>,
    /// Whether the guest sent an LED frame with a lamp lit since the socket
    /// last connected; see [`Self::panel_driven`].
    driven: Arc<AtomicBool>,
    /// The length of a MOSI frame; see [`Self::set_mosi_len`].
    mosi_len: Arc<AtomicUsize>,
    /// See [`Self::set_frame_observer`].
    observer: Arc<Mutex<Option<FrameObserver>>>,
}

impl CtrlStream {
    /// Spawn the reader and writer thread and return a handle.
    /// `socket_dir` is the slot's runtime directory, such as
    /// `/tmp/cdj3k-emu-501/instance-1`, and the socket is
    /// `{socket_dir}/ctrl.sock`.
    pub fn new(socket_dir: &str, gate: crate::RepaintGate) -> Self {
        let sock_path = PathBuf::from(socket_dir.trim_end_matches('/')).join("ctrl.sock");
        let state: Arc<Mutex<Exchange>> = Arc::default();
        let writer: Arc<Mutex<Option<UnixStream>>> = Arc::new(Mutex::new(None));
        let latest_mosi = Arc::new(Mutex::new(vec![0u8; MOSI_SIZE]));
        let driven = Arc::new(AtomicBool::new(false));
        let mosi_len = Arc::new(AtomicUsize::new(MOSI_SIZE));
        let observer: Arc<Mutex<Option<FrameObserver>>> = Arc::new(Mutex::new(None));

        let link = Link {
            state: Arc::clone(&state),
            writer: Arc::clone(&writer),
            latest_mosi: Arc::clone(&latest_mosi),
            driven: Arc::clone(&driven),
            mosi_len: Arc::clone(&mosi_len),
            observer: Arc::clone(&observer),
            gate,
        };
        let path = sock_path.clone();

        thread::Builder::new()
            .name("ctrl-stream".into())
            .spawn(move || stream_loop(path, link))
            .expect("the ctrl-stream thread could not be started");

        Self {
            state,
            writer,
            sock_path,
            latest_mosi,
            driven,
            mosi_len,
            observer,
        }
    }

    /// Run `observer` on every MOSI frame from now on, including frames equal
    /// to the one before; `None` stops it. A model whose guest sends messages
    /// in pieces, such as the XDJ-AZ's jog displays, reads them here, since
    /// [`Self::take_into`] gives only the latest frame.
    pub fn set_frame_observer(&self, observer: Option<FrameObserver>) {
        *lock(&self.observer) = observer;
    }

    /// Set the length of the MOSI frames the guest sends, which is the model's
    /// [`Model::mosi_len`](cdj3k_emu_panel::Model::mosi_len). Set it before
    /// the guest boots; a frame already being read keeps the old length.
    pub fn set_mosi_len(&self, len: usize) {
        self.mosi_len.store(len, Ordering::Relaxed);
        *lock(&self.latest_mosi) = vec![0u8; len];
    }

    /// Whether the player app drives the panel, that is, whether the guest has
    /// sent an LED frame that is not all zero since the socket last connected.
    /// A QEMU restart reconnects the socket.
    pub fn panel_driven(&self) -> bool {
        self.driven.load(Ordering::Relaxed)
    }

    /// Returns a copy of the most recently received MOSI frame. It does not
    /// affect the [`Self::take_into`] and repaint flow.
    pub fn peek_latest_mosi(&self) -> Vec<u8> {
        lock(&self.latest_mosi).clone()
    }

    /// A shared handle to the live MOSI buffer, for callers such as deferred
    /// viewports that cannot borrow `&self`.
    pub fn latest_mosi_arc(&self) -> Arc<Mutex<Vec<u8>>> {
        Arc::clone(&self.latest_mosi)
    }

    pub fn addr_str(&self) -> &str {
        self.sock_path.to_str().unwrap_or("")
    }

    pub fn is_ready(&self) -> bool {
        lock(&self.writer).is_some()
    }

    /// Replaces `led` with the latest LED frame if one has arrived since the
    /// last call, and returns whether it did. The stream thread reads into the
    /// replaced frame's buffer next.
    pub fn take_into(&self, led: &mut LedState) -> bool {
        let mut exchange = lock(&self.state);
        let Some(fresh) = exchange.fresh.take() else {
            return false;
        };
        exchange.spare = std::mem::replace(led, fresh).frame;
        true
    }

    /// Send one MISO frame to the guest. Returns false if the socket is not
    /// connected.
    pub fn inject(&self, frame: &[u8]) -> bool {
        puffin::profile_function!();
        let mut guard = lock(&self.writer);
        let Some(w) = guard.as_mut() else {
            return false;
        };
        puffin::profile_scope!("write_all_miso");
        match w.write_all(frame) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("[ctrl] Writing a MISO frame failed: {e}");
                *guard = None;
                false
            }
        }
    }
}

/// What the stream thread shares with [`CtrlStream`].
struct Link {
    state: Arc<Mutex<Exchange>>,
    writer: Arc<Mutex<Option<UnixStream>>>,
    latest_mosi: Arc<Mutex<Vec<u8>>>,
    driven: Arc<AtomicBool>,
    mosi_len: Arc<AtomicUsize>,
    observer: Arc<Mutex<Option<FrameObserver>>>,
    gate: crate::RepaintGate,
}

fn stream_loop(sock_path: PathBuf, link: Link) {
    // The thread connects only while QEMU runs. A connect can still fail
    // before QEMU has created the socket: log the first failure for each
    // guest, then every 10th.
    let mut failed_attempts: u32 = 0;
    loop {
        if crate::guest::wait_until_running() {
            failed_attempts = 0;
        }
        match UnixStream::connect(&sock_path) {
            Ok(stream) => {
                eprintln!("[ctrl] Connected to {}.", sock_path.display());
                failed_attempts = 0;
                if let Ok(write_half) = stream.try_clone() {
                    link.driven.store(false, Ordering::Relaxed);
                    *lock(&link.writer) = Some(write_half);
                    read_loop(stream, &link);
                    *lock(&link.writer) = None;
                    link.driven.store(false, Ordering::Relaxed);
                }
                eprintln!("[ctrl] The control socket closed; reconnecting.");
            }
            Err(e) => {
                failed_attempts = failed_attempts.saturating_add(1);
                if failed_attempts == 1 || failed_attempts.is_multiple_of(10) {
                    eprintln!(
                        "[ctrl] Connecting to {} failed: {} (attempt {failed_attempts}); retrying in {:?}.",
                        sock_path.display(),
                        e,
                        RECONNECT_DELAY
                    );
                }
                thread::sleep(RECONNECT_DELAY);
            }
        }
    }
}

fn read_loop(mut stream: UnixStream, link: &Link) {
    let Link {
        state,
        latest_mosi,
        driven,
        mosi_len,
        observer,
        gate,
        ..
    } = link;
    let mut frames: u64 = 0;
    // The last MOSI frame that requested a repaint. The guest sends about 100
    // frames a second, and they are identical while no LED changes; comparing
    // them here keeps the main viewport asleep through those frames.
    // `latest_mosi` is updated for every frame, so the debug viewport's live
    // peek still sees all of them.
    let mut last_repaint_mosi: Vec<u8> = Vec::new();
    // The frame being read. It moves into `state` when it changed. The next
    // read goes into the frame `state` still held, or else into the buffer
    // the last take replaced.
    let mut buf: Vec<u8> = Vec::new();
    // With `CDJ3K_MOSI_DUMP=<file>`, append every changed frame as one hex line
    // (`<unix ms> <frame number> <frame bytes>`), to map a model's LED layout
    // against scripted presses offline.
    let mut dump = std::env::var_os("CDJ3K_MOSI_DUMP").and_then(|p| {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
            .ok()
    });
    loop {
        buf.resize(mosi_len.load(Ordering::Relaxed), 0);
        if let Err(e) = stream.read_exact(&mut buf) {
            if e.kind() != std::io::ErrorKind::UnexpectedEof {
                eprintln!("[ctrl] Reading from the control socket failed: {}", e);
            }
            eprintln!("[ctrl] The stream ended after {} frames.", frames);
            break;
        }
        puffin::profile_scope!("ctrl_rx_frame");
        frames += 1;
        // Update the live peek for every frame.
        lock(latest_mosi).clone_from(&buf);
        if let Some(observe) = lock(observer).as_mut() {
            observe(&buf);
        }
        if buf.iter().any(|&b| b != 0) {
            driven.store(true, Ordering::Relaxed);
        }
        // Request a repaint only when the bytes changed.
        let changed = last_repaint_mosi != buf;
        if changed {
            if let Some(f) = dump.as_mut() {
                use std::io::Write as _;
                let hex: String = buf.iter().map(|b| format!("{b:02x}")).collect();
                let ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                let _ = writeln!(f, "{ms} {frames} {hex}");
            }
            last_repaint_mosi.clone_from(&buf);
            let frame = std::mem::take(&mut buf);
            let mut exchange = lock(state);
            buf = match exchange.fresh.replace(LedState { frame }) {
                Some(untaken) => untaken.frame,
                None => std::mem::take(&mut exchange.spare),
            };
            drop(exchange);
            gate.request();
        }
    }
}
