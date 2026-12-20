//! 跨平台真实 PTY 会话（Windows ConPTY / macOS & Linux `openpty`，P1-5 / §6.9）。
//!
//! 通过 `portable-pty` 保持 `apex-terminal` 自身 `#![forbid(unsafe_code)]`，提供真实伪终端
//! 子进程派生、非阻塞有界通道读泵、输入写入、窗口尺寸变更（`resize` / `SIGWINCH`）与退出回收。

use std::io::{Read, Write};
use std::sync::mpsc::SyncSender;
use std::thread::JoinHandle;

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

/// 跨平台真实 PTY 会话句柄。
pub struct PtySession {
    master: Option<Box<dyn MasterPty + Send>>,
    writer: Option<Box<dyn Write + Send>>,
    child: Box<dyn Child + Send + Sync>,
    reader: Option<JoinHandle<()>>,
}

impl PtySession {
    /// 派生带真实伪终端的子进程并启动有界输出读线程。
    ///
    /// # Errors
    /// 当 PTY 分配、子进程启动或读线程创建失败时返回 [`std::io::Error`]。
    pub fn spawn(
        program: &str,
        args: &[&str],
        cols: u16,
        rows: u16,
        tx: SyncSender<Vec<u8>>,
    ) -> std::io::Result<Self> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(1),
                cols: cols.max(1),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let mut cmd = CommandBuilder::new(program);
        cmd.args(args);
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        drop(pair.slave);
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let reader_handle = std::thread::Builder::new()
            .name(String::from("apex-term-pty-reader"))
            .spawn(move || {
                let mut buf = [0u8; 4096];
                while let Ok(n) = reader.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            master: Some(pair.master),
            writer: Some(writer),
            child,
            reader: Some(reader_handle),
        })
    }

    /// 向伪终端写入键盘/输入字节流。
    ///
    /// # Errors
    /// 写入或刷新失败时返回 [`std::io::Error`]。
    pub fn write_input(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        let writer = self
            .writer
            .as_mut()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "pty closed"))?;
        writer.write_all(bytes)?;
        writer.flush()
    }

    /// 通知伪终端调整列数与行数（Unix 触发 `SIGWINCH`，Windows 调整 ConPTY 缓冲）。
    ///
    /// # Errors
    /// 调整尺寸失败时返回 [`std::io::Error`]。
    pub fn resize(&self, cols: u16, rows: u16) -> std::io::Result<()> {
        let master = self
            .master
            .as_ref()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "pty closed"))?;
        master
            .resize(PtySize {
                rows: rows.max(1),
                cols: cols.max(1),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| std::io::Error::other(e.to_string()))
    }

    /// 非阻塞检查子进程是否仍在运行。
    #[must_use]
    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// 等待子进程退出、释放主端句柄以关闭输出管道并回收读线程。
    pub fn wait(&mut self) -> Option<u32> {
        let code = self.child.wait().ok().map(|s| s.exit_code());
        // 必须先释放 writer 与 master（Windows ConPTY 只有在主端关闭后读线程才会收到 EOF）。
        self.writer.take();
        self.master.take();
        if let Some(handle) = self.reader.take() {
            let _ = handle.join();
        }
        code
    }

    /// 强制终止子进程。
    ///
    /// # Errors
    /// 终止失败时返回 [`std::io::Error`]。
    pub fn kill(&mut self) -> std::io::Result<()> {
        self.child.kill()
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        self.writer.take();
        self.master.take();
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::terminal::TerminalModel;

    #[test]
    fn real_pty_executes_shell_and_feeds_terminal_model() -> std::io::Result<()> {
        let (tx, rx) = std::sync::mpsc::sync_channel(64);
        let is_windows = cfg!(target_os = "windows");
        let (program, args): (&str, &[&str]) = if is_windows {
            ("cmd.exe", &["/C", "echo apex-pty-ok"])
        } else {
            // 等待一行输入后再退出，确保 `resize()` 执行期间 slave PTY 仍然存活，消除短命子进程竞态。
            (
                "sh",
                &["-c", "printf '\\033[31mapex-pty-ok\\033[0m\\n'; read _"],
            )
        };
        let mut pty = PtySession::spawn(program, args, 80, 24, tx)?;
        pty.resize(100, 30)?;
        let mut out = Vec::new();
        let mut cpr_replied = false;
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(chunk) => {
                    out.extend_from_slice(&chunk);
                    // Windows ConPTY 启动时会先发送 `ESC [ 6 n`（CPR 光标位置查询）等待终端回传 `ESC [ 1 ; 1 R`。
                    if !cpr_replied && out.windows(4).any(|w| w == b"\x1b[6n") {
                        let _ = pty.write_input(b"\x1b[1;1R");
                        cpr_replied = true;
                    }
                    if String::from_utf8_lossy(&out).contains("apex-pty-ok") {
                        if !is_windows {
                            let _ = pty.write_input(b"\n");
                        }
                        break;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if !pty.is_running() {
                        while let Ok(chunk) = rx.try_recv() {
                            out.extend_from_slice(&chunk);
                        }
                        break;
                    }
                }
            }
        }
        let mut model = TerminalModel::new(100, 30, 128);
        model.feed(&out);
        let text = String::from_utf8_lossy(&out);
        assert!(
            text.contains("apex-pty-ok"),
            "expected PTY output to contain marker, got: {text:?}"
        );
        let _ = pty.wait();
        Ok(())
    }
}
