//! Một tiến trình PowerShell sống lâu dài, nhận lệnh qua stdin và trả kết quả qua stdout,
//! để không phải khởi động lại `powershell.exe` cho mỗi nhịp đồng bộ và mỗi lần bấm nút.

use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use std::process::Stdio;
use std::time::Duration;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::Mutex,
    time::timeout,
};

const REPLY_OK: &str = "PP:OK:";
const REPLY_ERR: &str = "PP:ERR:";

// Mỗi lệnh và mỗi câu trả lời gói gọn trong một dòng base64 nên không phụ thuộc bảng mã console.
// Dọn rác sau mỗi lệnh để nhả tham chiếu COM: giữ lại thì PowerPoint không thoát hẳn khi bị đóng.
// PowerShell lưu mọi lệnh vào history nên phải giới hạn, nếu không bộ nhớ sẽ tăng dần.
const BOOTSTRAP: &str = concat!(
    "$MaximumHistoryCount = 1; ",
    "function Invoke-PocketPresenter([string]$Encoded) { ",
    "$status = 'OK'; $text = ''; ",
    "try { ",
    "$source = [Text.Encoding]::Unicode.GetString([Convert]::FromBase64String($Encoded)); ",
    "$text = @(& ([scriptblock]::Create($source))) -join \"`n\" ",
    "} catch { $status = 'ERR'; $text = [string]$_ }; ",
    "$reply = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($text)); ",
    "[Console]::Out.WriteLine('PP:' + $status + ':' + $reply); ",
    "$Error.Clear(); [GC]::Collect(); [GC]::WaitForPendingFinalizers() ",
    "}\n",
);

struct Session {
    child: Child,
    stdin: ChildStdin,
    replies: Lines<BufReader<ChildStdout>>,
}

impl Session {
    async fn start(program: &str) -> Result<Self, String> {
        let mut cmd = Command::new(program);
        cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        let mut stdin = child.stdin.take().ok_or("POWERSHELL_NO_STDIN")?;
        let stdout = child.stdout.take().ok_or("POWERSHELL_NO_STDOUT")?;
        stdin
            .write_all(BOOTSTRAP.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        Ok(Self {
            child,
            stdin,
            replies: BufReader::new(stdout).lines(),
        })
    }

    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// `Err` ngoài là hỏng kênh giao tiếp, `Err` trong là script tự báo lỗi.
    async fn request(&mut self, script: &str) -> Result<Result<String, String>, String> {
        let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let line = format!(
            "Invoke-PocketPresenter '{}'\n",
            BASE64_STANDARD.encode(utf16)
        );
        self.stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        self.stdin.flush().await.map_err(|e| e.to_string())?;

        while let Some(line) = self.replies.next_line().await.map_err(|e| e.to_string())? {
            // Tìm ở giữa dòng vì PowerShell có thể chèn mã điều khiển terminal vào trước
            if let Some((_, body)) = line.split_once(REPLY_OK) {
                return Ok(Ok(decode_reply(body)?));
            }
            if let Some((_, body)) = line.split_once(REPLY_ERR) {
                return Ok(Err(decode_reply(body)?));
            }
        }
        Err("POWERSHELL_EXITED".to_string())
    }
}

fn decode_reply(body: &str) -> Result<String, String> {
    let bytes = BASE64_STANDARD.decode(body.trim()).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).trim().to_string())
}

pub struct PowerShellWorker {
    program: String,
    session: Mutex<Option<Session>>,
}

impl PowerShellWorker {
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            session: Mutex::new(None),
        }
    }

    /// Chạy một script và trả về những gì nó xuất ra. Script phải dùng `return` thay cho `exit`,
    /// vì `exit` sẽ tắt luôn tiến trình dùng chung.
    pub async fn run(&self, script: &str, timeout_ms: u64) -> Result<String, String> {
        let mut slot = self.session.lock().await;
        // Lấy phiên ra khỏi slot trong lúc chạy: nếu quá giờ, lỗi hoặc bị hủy giữa chừng thì phiên
        // bị drop (kill) và lần sau mở phiên mới, không đọc nhầm câu trả lời của lệnh trước.
        let reusable = slot.take().and_then(|mut s| s.is_alive().then_some(s));
        let work = async {
            let mut session = match reusable {
                Some(s) => s,
                None => Session::start(&self.program).await?,
            };
            let reply = session.request(script).await?;
            Ok::<_, String>((session, reply))
        };
        let (session, reply) = timeout(Duration::from_millis(timeout_ms), work)
            .await
            .map_err(|_| "POWERSHELL_TIMEOUT".to_string())??;
        *slot = Some(session);
        reply
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Máy không phải Windows chạy được bằng cách trỏ `PP_TEST_POWERSHELL` tới `pwsh`
    /// rồi `cargo test -- --ignored`.
    fn worker() -> PowerShellWorker {
        PowerShellWorker::new(
            std::env::var("PP_TEST_POWERSHELL").unwrap_or_else(|_| "powershell.exe".to_string()),
        )
    }

    #[tokio::test]
    #[cfg_attr(not(windows), ignore = "cần PowerShell")]
    async fn reuses_one_process_and_keeps_unicode_output() {
        let w = worker();
        let first = w.run("Write-Output $PID", 20_000).await.unwrap();
        let text = w
            .run("$x = 'Trang Một 🎤'\nWrite-Output $x\nWrite-Output 'dòng 2'", 20_000)
            .await
            .unwrap();
        assert_eq!(text, "Trang Một 🎤\ndòng 2");
        assert_eq!(w.run("return", 20_000).await.unwrap(), "");
        assert_eq!(w.run("Write-Output $PID", 20_000).await.unwrap(), first);
    }

    #[tokio::test]
    #[cfg_attr(not(windows), ignore = "cần PowerShell")]
    async fn script_errors_do_not_break_the_session() {
        let w = worker();
        let pid = w.run("Write-Output $PID", 20_000).await.unwrap();
        let err = w.run("throw 'hỏng rồi'", 20_000).await.unwrap_err();
        assert!(err.contains("hỏng rồi"));
        assert!(w.run("if (", 20_000).await.is_err());
        assert_eq!(w.run("Write-Output $PID", 20_000).await.unwrap(), pid);
    }

    #[tokio::test]
    #[cfg_attr(not(windows), ignore = "cần PowerShell")]
    async fn recovers_after_timeout_cancel_and_exit() {
        let w = worker();
        w.run("return", 20_000).await.unwrap();

        let slow = "Start-Sleep -Seconds 5; Write-Output 'cũ'";
        assert_eq!(w.run(slow, 300).await.unwrap_err(), "POWERSHELL_TIMEOUT");
        assert_eq!(w.run("Write-Output 'mới'", 20_000).await.unwrap(), "mới");

        // Nhịp đồng bộ có thể bị hủy giữa chừng khi tạm dừng server
        let _ = timeout(Duration::from_millis(300), w.run(slow, 20_000)).await;
        assert_eq!(w.run("Write-Output 'mới'", 20_000).await.unwrap(), "mới");

        assert!(w.run("exit 0", 20_000).await.is_err());
        assert_eq!(w.run("Write-Output 'mới'", 20_000).await.unwrap(), "mới");
    }
}
