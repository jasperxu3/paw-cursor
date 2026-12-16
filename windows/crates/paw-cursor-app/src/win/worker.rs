//! Single background serial executor for all cursor/registry writes.
//! UI thread only sends commands + increments `op_gen`; `SPIF_SENDCHANGE`
//! (which can block on other apps) never runs on the message loop.

use paw_cursor_core::windows_registry::WindowsCursorRegistry;
use paw_cursor_core::{
    apply_theme_checked, decide_update, format_run_command, restore_theme, ApplyOptions,
    CursorRegistry, CursorScale, RegStringKind, Theme, UpdateChannel, UpdateDecision,
    CURRENT_VERSION, RUN_SUBKEY, RUN_VALUE_NAME,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_EVENT: u32 = WM_APP + 3;
pub const WM_APP_SHOW: u32 = WM_APP + 1;
pub const WM_APP_TRAY: u32 = WM_APP + 2;

/// Cursor operation failure carried to the UI thread with its Win32 error
/// code (when available) for the concise one-line error banner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppError {
    pub message: String,
    pub code: Option<u32>,
}

impl AppError {
    fn from_error(err: paw_cursor_core::CoreError) -> Self {
        Self {
            message: err.to_string(),
            code: err.code(),
        }
    }
}

#[derive(Debug)]
pub enum AppEvent {
    ApplyDone {
        ticket: u64,
        theme_id: String,
        scale: f64,
        error: Option<AppError>,
    },
    RestoreDone {
        ticket: u64,
        error: Option<AppError>,
    },
    AutostartDone {
        enable: bool,
        error: Option<String>,
    },
    UpdateChecked {
        seq: u64,
        silent: bool,
        result: Result<UpdateDecision, String>,
    },
}

pub enum WorkerCmd {
    Apply {
        ticket: u64,
        theme: Box<Theme>,
        scale: CursorScale,
    },
    Restore {
        ticket: u64,
    },
    SetAutostart {
        enable: bool,
        exe_path: String,
    },
    Shutdown {
        restore: bool,
        reply: Sender<()>,
    },
}

pub struct WorkerHandle {
    pub tx: Sender<WorkerCmd>,
    pub join: Option<JoinHandle<()>>,
}

impl WorkerHandle {
    pub fn send(&self, cmd: WorkerCmd) {
        let _ = self.tx.send(cmd);
    }
}

pub fn push_event(events: &Arc<Mutex<Vec<AppEvent>>>, hwnd: isize, event: AppEvent) {
    if let Ok(mut queue) = events.lock() {
        queue.push(event);
    }
    unsafe {
        PostMessageW(hwnd as HWND, WM_APP_EVENT, 0, 0);
    }
}

fn run_apply(
    root: &PathBuf,
    gen: &Arc<AtomicU64>,
    ticket: u64,
    theme: &Theme,
    scale: CursorScale,
) -> Option<AppEvent> {
    if gen.load(Ordering::SeqCst) != ticket {
        return None;
    }
    let mut registry = WindowsCursorRegistry::with_data_root(root);
    let result = apply_theme_checked(
        theme,
        scale,
        root,
        &mut registry,
        ApplyOptions::default(),
        &|| gen.load(Ordering::SeqCst) == ticket,
    );
    if gen.load(Ordering::SeqCst) != ticket {
        // Superseded; never report stale error to the UI.
        return None;
    }
    Some(AppEvent::ApplyDone {
        ticket,
        theme_id: theme.id.clone(),
        scale: scale.value(),
        error: result.err().map(AppError::from_error),
    })
}

fn run_restore(root: &PathBuf, report_missing: bool) -> Option<AppError> {
    let mut registry = WindowsCursorRegistry::with_data_root(root);
    match restore_theme(root, &mut registry) {
        Ok(_) => None,
        Err(err) => {
            let message = err.to_string();
            if !report_missing
                && (message.contains("no active cursor session")
                    || message.contains("no backup.json found"))
            {
                None
            } else {
                Some(AppError::from_error(err))
            }
        }
    }
}

fn run_autostart(root: &PathBuf, enable: bool, exe_path: &str) -> Option<String> {
    let mut registry = WindowsCursorRegistry::with_data_root(root);
    let result = if enable {
        let command = format_run_command(exe_path);
        registry.write_string(RUN_SUBKEY, RUN_VALUE_NAME, RegStringKind::RegSz, &command)
    } else {
        registry.delete_value(RUN_SUBKEY, RUN_VALUE_NAME)
    };
    result.err().map(|err| err.to_string())
}

pub fn spawn_worker(
    root: PathBuf,
    hwnd: isize,
    gen: Arc<AtomicU64>,
    events: Arc<Mutex<Vec<AppEvent>>>,
) -> WorkerHandle {
    let (tx, rx) = mpsc::channel::<WorkerCmd>();
    let join = thread::spawn(move || {
        while let Ok(cmd) = rx.recv() {
            match cmd {
                WorkerCmd::Apply {
                    ticket,
                    theme,
                    scale,
                } => {
                    if let Some(event) = run_apply(&root, &gen, ticket, &theme, scale) {
                        push_event(&events, hwnd, event);
                    }
                }
                WorkerCmd::Restore { ticket } => {
                    // Restore is authoritative; the UI drops this event if a
                    // newer op generation superseded `ticket` while queued.
                    let error = run_restore(&root, false);
                    push_event(&events, hwnd, AppEvent::RestoreDone { ticket, error });
                }
                WorkerCmd::SetAutostart { enable, exe_path } => {
                    let error = run_autostart(&root, enable, &exe_path);
                    push_event(&events, hwnd, AppEvent::AutostartDone { enable, error });
                }
                WorkerCmd::Shutdown { restore, reply } => {
                    if restore {
                        // Any in-flight apply was invalidated by op_gen; it has
                        // already finished (or aborted) before we get here.
                        let _ = run_restore(&root, false);
                    }
                    let _ = reply.send(());
                    break;
                }
            }
        }
    });
    WorkerHandle {
        tx,
        join: Some(join),
    }
}

pub fn spawn_update_check(
    hwnd: isize,
    events: Arc<Mutex<Vec<AppEvent>>>,
    channel: UpdateChannel,
    seq: u64,
    silent: bool,
) {
    thread::spawn(move || {
        let result = super::http::fetch_releases()
            .map(|releases| decide_update(CURRENT_VERSION, &releases, channel));
        push_event(&events, hwnd, AppEvent::UpdateChecked { seq, silent, result });
    });
}
