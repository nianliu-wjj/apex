//! Single-instance launch handoff gate (`SingleInstanceGate`) and built-in startup observability
//! flags (`StartupFlags`: `APEX_SMOKE`, `APEX_STALLS`, `APEX_FRAMES`, `APEX_REVEAL_BUDGET_MS`)
//! (`docs/IMPLEMENTATION.md` §19.4).

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use apex::components::widgets::SplashScreen;
use apex::runtime::ViewObserver;

use thiserror::Error;

/// Default splash/cloak budget before the primary window must reveal regardless of document readiness.
const DEFAULT_REVEAL_BUDGET_MS: u64 = 1500;

/// Error returned by [`SingleInstanceGate`].
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum InstanceError {
    /// Underlying filesystem error.
    #[error("single-instance gate I/O error at {path}: {source}")]
    Io {
        /// Path involved.
        path: String,
        /// OS error.
        #[source]
        source: io::Error,
    },
}

/// Active primary instance handle holding the exclusive lock file and draining handed-off files.
///
/// Dropping this handle removes the lock file so future launches can become primary.
#[derive(Debug)]
pub struct PrimaryInstance {
    lock_path: PathBuf,
    handoff_dir: PathBuf,
    initial_files: Vec<PathBuf>,
}

impl PrimaryInstance {
    /// Launch file paths passed to this primary instance at startup.
    #[must_use]
    pub fn initial_files(&self) -> &[PathBuf] {
        &self.initial_files
    }

    /// Drains any launch file paths handed off by secondary instances since the last poll,
    /// sorted deterministically by enqueue order.
    ///
    /// # Errors
    /// Returns [`InstanceError::Io`] if reading or removing handoff packets fails.
    pub fn poll_handed_files(&mut self) -> Result<Vec<PathBuf>, InstanceError> {
        if !self.handoff_dir.exists() {
            return Ok(Vec::new());
        }
        let mut entries: Vec<PathBuf> = fs::read_dir(&self.handoff_dir)
            .map_err(|source| InstanceError::Io {
                path: self.handoff_dir.display().to_string(),
                source,
            })?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("handoff"))
            .collect();
        entries.sort();

        let mut handed = Vec::new();
        for packet in entries {
            let text = fs::read_to_string(&packet).map_err(|source| InstanceError::Io {
                path: packet.display().to_string(),
                source,
            })?;
            for line in text.lines() {
                if !line.is_empty() {
                    handed.push(PathBuf::from(line));
                }
            }
            let _ = fs::remove_file(&packet);
        }
        #[cfg(feature = "logging")]
        if !handed.is_empty() {
            apex::log::info!(
                target: "apex::app::instance",
                count = handed.len(),
                "received launch files from secondary instance"
            );
        }
        Ok(handed)
    }
}

impl Drop for PrimaryInstance {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.lock_path);
    }
}

/// Outcome of acquiring a [`SingleInstanceGate`].
#[derive(Debug)]
pub enum InstanceRole {
    /// This process is the primary running instance and owns the gate until dropped.
    Primary(PrimaryInstance),
    /// Another primary instance is already running; launch files were handed off atomically.
    HandedOff,
}

/// Cross-platform file-lock + atomic handoff directory gate (`docs/IMPLEMENTATION.md` §19.4).
///
/// Secondary launches (double-click, CLI open, dock drop) forward their paths into the primary
/// instance's handoff queue and exit cleanly instead of spawning duplicate windows or failing.
#[derive(Debug, Clone, Copy)]
pub struct SingleInstanceGate;

impl SingleInstanceGate {
    /// Attempts to become the primary instance for `app_id` under `state_dir`.
    ///
    /// If another active instance already holds the lock, writes `launch_files` atomically into
    /// the handoff queue and returns [`InstanceRole::HandedOff`].
    ///
    /// # Errors
    /// Returns [`InstanceError::Io`] on filesystem failure.
    pub fn acquire(
        state_dir: &Path,
        app_id: &str,
        launch_files: Vec<PathBuf>,
    ) -> Result<InstanceRole, InstanceError> {
        fs::create_dir_all(state_dir).map_err(|source| InstanceError::Io {
            path: state_dir.display().to_string(),
            source,
        })?;
        let sanitized: String = app_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let lock_path = state_dir.join(format!("{sanitized}.lock"));
        let handoff_dir = state_dir.join(format!("{sanitized}.handoff"));
        fs::create_dir_all(&handoff_dir).map_err(|source| InstanceError::Io {
            path: handoff_dir.display().to_string(),
            source,
        })?;

        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_path)
        {
            Ok(mut file) => {
                let _ = writeln!(file, "{}", std::process::id());
                #[cfg(feature = "logging")]
                apex::log::info!(
                    target: "apex::app::instance",
                    app_id = app_id,
                    pid = std::process::id(),
                    "acquired primary single-instance lock"
                );
                Ok(InstanceRole::Primary(PrimaryInstance {
                    lock_path,
                    handoff_dir,
                    initial_files: launch_files,
                }))
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                // 已有主实例运行：将本次启动参数原子写入 handoff 目录后优雅退出。
                if !launch_files.is_empty() {
                    let nanos = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_or(0, |d| d.as_nanos());
                    let stem = format!("{nanos:020}_{}", std::process::id());
                    let tmp = handoff_dir.join(format!("{stem}.tmp"));
                    let target = handoff_dir.join(format!("{stem}.handoff"));
                    let mut body = String::new();
                    for path in &launch_files {
                        body.push_str(&path.to_string_lossy());
                        body.push('\n');
                    }
                    fs::write(&tmp, body).map_err(|source| InstanceError::Io {
                        path: tmp.display().to_string(),
                        source,
                    })?;
                    fs::rename(&tmp, &target).map_err(|source| InstanceError::Io {
                        path: target.display().to_string(),
                        source,
                    })?;
                }
                #[cfg(feature = "logging")]
                apex::log::info!(
                    target: "apex::app::instance",
                    app_id = app_id,
                    handed_files = launch_files.len(),
                    "handed off launch arguments to primary instance"
                );
                Ok(InstanceRole::HandedOff)
            }
            Err(source) => Err(InstanceError::Io {
                path: lock_path.display().to_string(),
                source,
            }),
        }
    }
}

/// Built-in startup observability and reveal-budget configuration (`docs/IMPLEMENTATION.md` §19.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupFlags {
    smoke: bool,
    stalls_log: Option<PathBuf>,
    frames_log: Option<PathBuf>,
    reveal_budget: Duration,
}

impl Default for StartupFlags {
    fn default() -> Self {
        Self {
            smoke: false,
            stalls_log: None,
            frames_log: None,
            reveal_budget: Duration::from_millis(DEFAULT_REVEAL_BUDGET_MS),
        }
    }
}

impl StartupFlags {
    /// Reads `APEX_SMOKE`, `APEX_STALLS`, `APEX_FRAMES`, and `APEX_REVEAL_BUDGET_MS` from the
    /// current process environment.
    #[must_use]
    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Parses startup flags from a custom environment lookup function (deterministic in tests).
    #[must_use]
    pub fn from_lookup<F>(lookup: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let smoke = lookup("APEX_SMOKE").is_some_and(|v| {
            matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes")
        });
        let stalls_log = lookup("APEX_STALLS")
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from);
        let frames_log = lookup("APEX_FRAMES")
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from);
        let reveal_ms = lookup("APEX_REVEAL_BUDGET_MS")
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|&ms| ms > 0)
            .unwrap_or(DEFAULT_REVEAL_BUDGET_MS);
        Self {
            smoke,
            stalls_log,
            frames_log,
            reveal_budget: Duration::from_millis(reveal_ms),
        }
    }

    /// True when `APEX_SMOKE=1` requests exiting immediately after the first frame prints `ready`.
    #[must_use]
    pub const fn smoke(&self) -> bool {
        self.smoke
    }

    /// Optional destination path for main-thread stall telemetry (`APEX_STALLS`).
    #[must_use]
    pub fn stalls_log(&self) -> Option<&Path> {
        self.stalls_log.as_deref()
    }

    /// Optional destination path for input-to-frame latency telemetry (`APEX_FRAMES`).
    #[must_use]
    pub fn frames_log(&self) -> Option<&Path> {
        self.frames_log.as_deref()
    }

    /// Maximum splash/cloak wait before revealing the primary window (`APEX_REVEAL_BUDGET_MS`).
    #[must_use]
    pub const fn reveal_budget(&self) -> Duration {
        self.reveal_budget
    }

    /// Supplies a one-shot observer for [`apex::runtime::run_view_with_observer`]. The same
    /// splash should wrap the main view. At the budget deadline the observer reveals that
    /// content even if it is not ready, so the host must handle its own loading state.
    /// `started` is the monotonic application startup time.
    pub fn splash_observer(
        &self,
        splash: SplashScreen,
        started: Instant,
    ) -> impl ViewObserver + use<> {
        StartupSplash {
            splash,
            // If a configured budget cannot be represented, reveal instead of hanging.
            deadline: started.checked_add(self.reveal_budget).unwrap_or(started),
        }
    }
}

struct StartupSplash {
    splash: SplashScreen,
    deadline: Instant,
}

impl ViewObserver for StartupSplash {
    fn on_frame(&mut self, now: Instant) -> bool {
        now >= self.deadline && self.splash.finish()
    }

    fn next_frame_deadline(&mut self, _now: Instant) -> Option<Instant> {
        self.splash.progress().map(|_| self.deadline)
    }
}
