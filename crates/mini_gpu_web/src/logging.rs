//! A `log` backend that writes to the browser console.
//!
//! Without this every `log::warn!` inside the engine — the shader preprocessor,
//! the surface handshake, a material that failed to build — goes nowhere, and
//! the only symptom is a canvas that stays the clear colour. That silence is
//! expensive: it turns a one-line diagnostic into a bisect.
//!
//! Two deliberate choices:
//!
//! * **No extra dependency.** A `log::Log` impl over `web_sys::console` is about
//!   twenty lines; pulling in `console_log` for it would be a poor trade in a
//!   library whose whole selling point is a small wasm bundle.
//! * **Gated at `Warn` by default.** `log::debug!` in the render loop would be
//!   thousands of console lines per second. Call
//!   [`Engine::setLogLevel`](crate::Engine::set_log_level) to widen it.
//!
//! `console_error_panic_hook` covers panics; this covers everything else.

use std::sync::atomic::{AtomicUsize, Ordering};

use wasm_bindgen::JsValue;

/// Verbosity, ordered so that a smaller index is noisier.
///
/// Kept as a plain integer rather than a [`log::LevelFilter`] so the comparison
/// in `enabled()` is a single atomic load.
static MAX_LEVEL: AtomicUsize = AtomicUsize::new(4);

const LEVELS: [log::LevelFilter; 5] = [
    log::LevelFilter::Off,
    log::LevelFilter::Error,
    log::LevelFilter::Warn,
    log::LevelFilter::Info,
    log::LevelFilter::Debug,
];

struct ConsoleLogger;

impl log::Log for ConsoleLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        let filter = LEVELS[MAX_LEVEL.load(Ordering::Relaxed)];
        metadata.level() <= filter
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }

        let message = JsValue::from_str(&format!(
            "mini_gpu [{}] {}: {}",
            record.level(),
            record.target(),
            record.args()
        ));

        match record.level() {
            log::Level::Error => web_sys::console::error_1(&message),
            log::Level::Warn => web_sys::console::warn_1(&message),
            log::Level::Info => web_sys::console::info_1(&message),
            log::Level::Debug | log::Level::Trace => web_sys::console::debug_1(&message),
        }
    }

    fn flush(&self) {}
}

static LOGGER: ConsoleLogger = ConsoleLogger;

/// Install the console logger. Safe to call more than once.
pub fn install() {
    // `set_logger` fails if another logger is already installed; that is fine —
    // it means someone else owns logging and we should not fight them.
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(LEVELS[MAX_LEVEL.load(Ordering::Relaxed)]);
}

/// Set the verbosity: `"off"`, `"error"`, `"warn"`, `"info"` or `"debug"`.
///
/// An unrecognised name is treated as `"debug"` — asking for more detail and
/// getting less would be the wrong failure direction.
pub fn set_level(name: &str) {
    let filter = match name.to_ascii_lowercase().as_str() {
        "off" | "none" | "silent" => log::LevelFilter::Off,
        "error" => log::LevelFilter::Error,
        "warn" | "warning" => log::LevelFilter::Warn,
        "info" => log::LevelFilter::Info,
        _ => log::LevelFilter::Debug,
    };

    let index = LEVELS.iter().position(|level| *level == filter).unwrap_or(4);
    MAX_LEVEL.store(index, Ordering::Relaxed);
    log::set_max_level(filter);
}
