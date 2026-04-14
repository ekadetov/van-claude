use notify::RecursiveMode;
use notify_debouncer_mini::{new_debouncer, DebouncedEvent};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;
use tokio::sync::mpsc as tokio_mpsc;

pub enum WatchEvent {
    Changed(PathBuf),
    Deleted(PathBuf),
}

/// Spawn a background thread that watches `base_path` recursively.
/// Sends `WatchEvent` to the returned channel.
/// Debounces bursts with a 200ms stability window.
///
/// Note: `WatchEvent::Deleted` is detected via `path.exists()` after the debounce window.
/// If a file is atomically replaced (delete+create) within the debounce window,
/// the event may be classified as `Changed` rather than `Deleted`.
pub fn start(base_path: PathBuf) -> tokio_mpsc::UnboundedReceiver<WatchEvent> {
    let (tx, rx) = tokio_mpsc::unbounded_channel::<WatchEvent>();

    std::thread::spawn(move || {
        let (debounce_tx, debounce_rx) =
            mpsc::channel::<notify_debouncer_mini::DebounceEventResult>();

        let mut debouncer = match new_debouncer(Duration::from_millis(200), debounce_tx) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("van-claude: failed to create debouncer: {e}");
                return;
            }
        };

        if let Err(e) = debouncer
            .watcher()
            .watch(&base_path, RecursiveMode::Recursive)
        {
            eprintln!("van-claude: failed to watch {:?}: {e}", base_path);
            return;
        }

        eprintln!("van-claude: watching {:?}", base_path);

        for result in debounce_rx {
            let events: Vec<DebouncedEvent> = match result {
                Ok(events) => events,
                Err(e) => {
                    eprintln!("van-claude: watch error: {e}");
                    continue;
                }
            };

            for event in events {
                let path = event.path;
                // Only care about .jsonl files; ignore subagent files
                let path_str = path.to_string_lossy();
                if !path_str.ends_with(".jsonl") {
                    continue;
                }
                if path_str.contains("/subagents/") || path_str.contains("\\subagents\\") {
                    continue;
                }

                // The debouncer does not preserve the original notify EventKind, so we
                // check whether the file still exists to distinguish Remove from Change.
                let watch_event = if path.exists() {
                    WatchEvent::Changed(path)
                } else {
                    WatchEvent::Deleted(path)
                };

                if tx.send(watch_event).is_err() {
                    break; // receiver dropped, stop watching
                }
            }
        }
    });

    rx
}
