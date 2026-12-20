//! 真实基于 `std::process::Command` stdio 管道的 LSP JSON-RPC 子进程客户端（Jalium.UI LSP 闭环）。
//!
//! 复用 [`crate::editor::encode_lsp_frame`] 与 [`crate::editor::LspFramingDecoder`] 处理 `Content-Length` 帧编解码，
//! 支持发送请求/通知、读取完整 JSON-RPC 帧与优雅关闭子进程。

use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use crate::editor::{LspFramingDecoder, encode_lsp_frame};

/// 通过标准输入/输出管道与真实语言服务器子进程通信的 LSP 客户端。
pub struct StdioLspClient {
    child: Child,
    stdin: ChildStdin,
    stdout: ChildStdout,
    decoder: LspFramingDecoder,
    next_id: u64,
}

impl std::fmt::Debug for StdioLspClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StdioLspClient")
            .field("pid", &self.child.id())
            .field("next_id", &self.next_id)
            .finish()
    }
}

impl StdioLspClient {
    /// 启动一个 LSP 语言服务器子进程并接管其 `stdin`/`stdout` 管道。
    ///
    /// # Errors
    /// 子进程无法启动或无法获取 stdio 句柄时返回 [`io::Error`]。
    pub fn spawn(program: &str, args: &[&str]) -> io::Result<Self> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("LSP child stdin unavailable"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("LSP child stdout unavailable"))?;
        Ok(Self {
            child,
            stdin,
            stdout,
            decoder: LspFramingDecoder::default(),
            next_id: 1,
        })
    }

    /// 发送一条 JSON-RPC 请求并返回分配的单调递增请求 ID。
    ///
    /// # Errors
    /// 管道写入失败时返回 [`io::Error`]。
    pub fn send_request(&mut self, method: &str, params_json: &str) -> io::Result<u64> {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let body = format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"{method}\",\"params\":{params_json}}}"
        );
        self.send_raw_json(&body)?;
        Ok(id)
    }

    /// 发送一条无需响应的 JSON-RPC 通知。
    ///
    /// # Errors
    /// 管道写入失败时返回 [`io::Error`]。
    pub fn send_notification(&mut self, method: &str, params_json: &str) -> io::Result<()> {
        let body =
            format!("{{\"jsonrpc\":\"2.0\",\"method\":\"{method}\",\"params\":{params_json}}}");
        self.send_raw_json(&body)
    }

    /// 发送原始 JSON 负载（自动封装 `Content-Length` 帧头并 flush）。
    ///
    /// # Errors
    /// 写入失败时返回 [`io::Error`]。
    pub fn send_raw_json(&mut self, json: &str) -> io::Result<()> {
        let frame = encode_lsp_frame(json);
        self.stdin.write_all(&frame)?;
        self.stdin.flush()
    }

    /// 从子进程 `stdout` 阻塞读取下一条完整的 JSON-RPC 载荷帧；EOF 时返回 `Ok(None)`。
    ///
    /// # Errors
    /// 读管道错误或帧头非法时返回 [`io::Error`]。
    pub fn read_message(&mut self) -> io::Result<Option<String>> {
        let mut buf = [0u8; 4096];
        loop {
            if let Some(frame) = self.decoder.next_frame().map_err(io::Error::other)? {
                return Ok(Some(frame));
            }
            let n = self.stdout.read(&mut buf)?;
            if n == 0 {
                return Ok(None);
            }
            self.decoder.push(&buf[..n]);
        }
    }

    /// 终止子进程并回收退出状态。
    ///
    /// # Errors
    /// 结束或等待子进程失败时返回 [`io::Error`]。
    pub fn shutdown(mut self) -> io::Result<()> {
        let _ = self.child.kill();
        let _ = self.child.wait()?;
        Ok(())
    }
}
