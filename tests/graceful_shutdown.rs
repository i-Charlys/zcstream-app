use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

fn graceful_quit_child(
    child: &mut Child,
    stdin: Option<ChildStdin>,
    timeout: Duration,
) -> Option<ExitStatus> {
    if let Some(mut sin) = stdin {
        let _ = sin.write_all(b"QUIT\n");
        let _ = sin.flush();
        drop(sin);
    }
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(st)) => return Some(st),
            Ok(None) => thread::sleep(Duration::from_millis(15)),
            Err(_) => break,
        }
    }
    None
}

fn find_zcrudp_stream_binary() -> Option<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let bin = if cfg!(windows) {
        "zcrudp_stream.exe"
    } else {
        "zcrudp_stream"
    };
    let mut candidates = Vec::new();
    if let Ok(dir) = std::env::var("ZCSTREAM_BIN_DIR") {
        candidates.push(PathBuf::from(dir).join(bin));
    }
    candidates.push(manifest_dir.join("..").join("dist").join("bin").join(bin));
    candidates.push(manifest_dir.join("..").join("dist").join(bin));
    candidates.push(manifest_dir.join("..").join("zcstream").join("build").join(bin));
    candidates.into_iter().find(|p| p.is_file())
}

#[test]
fn cooperative_child_exits_gracefully_on_quit_without_kill() {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("powershell");
        c.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "while (($line = [Console]::In.ReadLine()) -ne $null) { if ($line -eq 'QUIT') { exit 0 } }",
        ]);
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("sh");
        c.args(["-c", "while IFS= read -r line; do [ \"$line\" = \"QUIT\" ] && exit 0; done"]);
        c
    };

    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn cooperative stdin reader child");
    let stdin = child.stdin.take();

    let t0 = Instant::now();
    let st = graceful_quit_child(&mut child, stdin, Duration::from_millis(1500));
    let elapsed = t0.elapsed();

    if st.is_none() {
        let _ = child.kill();
        let _ = child.wait();
        panic!("cooperative child did not exit within 1500 ms on QUIT\\n");
    }
    let status = st.unwrap();
    assert!(
        status.success(),
        "expected exit code 0 on graceful QUIT, got {status:?} (elapsed {elapsed:?})"
    );
}

#[test]
fn zcrudp_stream_sender_exits_gracefully_on_stdin_quit() {
    let Some(exe) = find_zcrudp_stream_binary() else {
        eprintln!("[SKIP] zcrudp_stream binary not found in dist/ or zcstream/build/");
        return;
    };
    let work_dir = exe
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    let mut cmd = Command::new(&exe);
    cmd.current_dir(&work_dir)
        .args([
            "--role",
            "sender",
            "--codec",
            "zcvid",
            "--host",
            "auto",
            "--port",
            "19912",
            "--width",
            "640",
            "--height",
            "480",
            "--fps",
            "60",
            "--no-audio",
            "--no-gamepad",
            "--no-beacon",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

    let mut child = cmd.spawn().expect("spawn zcrudp_stream sender");
    let stdin = child.stdin.take();
    let stdout = child.stdout.take().expect("piped stdout");

    // Wait until zcrudp_stream enters its standby loop (shader compilation done)
    let (tx_ready, rx_ready) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if line.contains("[SENDER] Standby") || line.contains("Target   : Standby/Auto") {
                let _ = tx_ready.send(true);
            }
        }
    });

    let _ = rx_ready.recv_timeout(Duration::from_secs(6));
    let t0 = Instant::now();
    let st = graceful_quit_child(&mut child, stdin, Duration::from_millis(1500));
    let elapsed = t0.elapsed();

    if st.is_none() {
        let _ = child.kill();
        let _ = child.wait();
        panic!("zcrudp_stream did not exit gracefully within 1500 ms after QUIT\\n");
    }
    let status = st.unwrap();
    assert!(
        status.success(),
        "zcrudp_stream exited with non-zero status {status:?} after QUIT\\n (elapsed {elapsed:?})"
    );
    eprintln!("[OK] zcrudp_stream graceful QUIT exit in {elapsed:?} with {status}");
}
