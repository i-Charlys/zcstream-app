use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

use crate::state::{find_binary, zcstream_dir};

static BOOTSTRAP_LOCK: Mutex<()> = Mutex::new(());

fn apply_no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

fn tool_in_path(name: &str) -> bool {
    let mut cmd = Command::new(name);
    cmd.arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    apply_no_window(&mut cmd);
    cmd.status().is_ok()
}

fn ensure_repo_present(repo_name: &str, dir: &Path, log: &mut dyn FnMut(String)) {
    if dir.is_dir() {
        return;
    }
    let url = format!("https://github.com/i-Charlys/{repo_name}.git");
    log(format!("Info: dépôt `{repo_name}` absent localement. Clonage de {url}..."));
    if let Some(parent) = dir.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if !tool_in_path("git") {
        log(format!(
            "Erreur: `git` introuvable dans le PATH — impossible de cloner `{repo_name}`."
        ));
        return;
    }
    let mut cmd = Command::new("git");
    cmd.args(["clone", "--depth", "1", &url]).arg(dir);
    apply_no_window(&mut cmd);
    match cmd.output() {
        Ok(out) if out.status.success() => {
            log(format!("Info: `{repo_name}` cloné dans {}", dir.display()));
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            log(if err.is_empty() {
                format!("Erreur git clone `{repo_name}` (code {:?})", out.status.code())
            } else {
                err
            });
        }
        Err(e) => {
            log(format!("Erreur git clone `{repo_name}`: {e}"));
        }
    }
}

fn log_process_output(out: &std::process::Output, include_stdout: bool, log: &mut dyn FnMut(String)) {
    if include_stdout {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if !line.trim().is_empty() {
                log(line.to_owned());
            }
        }
    }
    for line in String::from_utf8_lossy(&out.stderr).lines() {
        if !line.trim().is_empty() {
            log(line.to_owned());
        }
    }
}

fn run_cmake_configure_and_build(dir: &Path, label: &str, log: &mut dyn FnMut(String)) {
    let build_dir = dir.join("build");
    if !build_dir.join("CMakeCache.txt").is_file() {
        log(format!("Info: configuration CMake pour {label}..."));
        let mut cfg_cmd = Command::new("cmake");
        if cfg!(windows) {
            if tool_in_path("clang") && tool_in_path("mingw32-make") {
                cfg_cmd.args([
                    "-S", ".", "-B", "build", "-G", "MinGW Makefiles",
                    "-DCMAKE_C_COMPILER=clang", "-DCMAKE_CXX_COMPILER=clang++",
                    "-DCMAKE_BUILD_TYPE=Release",
                ]);
            } else if tool_in_path("gcc") && tool_in_path("mingw32-make") {
                cfg_cmd.args([
                    "-S", ".", "-B", "build", "-G", "MinGW Makefiles",
                    "-DCMAKE_C_COMPILER=gcc", "-DCMAKE_CXX_COMPILER=g++",
                    "-DCMAKE_BUILD_TYPE=Release",
                ]);
            } else if tool_in_path("clang") && tool_in_path("ninja") {
                cfg_cmd.args([
                    "-S", ".", "-B", "build", "-G", "Ninja",
                    "-DCMAKE_C_COMPILER=clang", "-DCMAKE_CXX_COMPILER=clang++",
                    "-DCMAKE_BUILD_TYPE=Release",
                ]);
            } else {
                cfg_cmd.args(["-S", ".", "-B", "build"]);
            }
        } else {
            cfg_cmd.args(["-S", ".", "-B", "build", "-DCMAKE_BUILD_TYPE=Release"]);
        }
        cfg_cmd.current_dir(dir);
        apply_no_window(&mut cfg_cmd);
        match cfg_cmd.output() {
            Ok(out) => {
                log_process_output(&out, true, log);
                if !out.status.success() {
                    log(format!(
                        "Erreur: configuration CMake échouée (code {:?}).",
                        out.status.code()
                    ));
                    return;
                }
            }
            Err(e) => {
                log(format!("Erreur lancement CMake configure: {e}"));
                return;
            }
        }
    }

    let jobs = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .to_string();
    let mut bld_cmd = Command::new("cmake");
    bld_cmd
        .args(["--build", "build", "--config", "Release", "-j", &jobs])
        .current_dir(dir);
    apply_no_window(&mut bld_cmd);
    match bld_cmd.output() {
        Ok(out) if !out.status.success() => {
            log_process_output(&out, true, log);
            log(format!(
                "Erreur: compilation {label} échouée (code {:?}).",
                out.status.code()
            ));
        }
        Err(e) => log(format!("Erreur lancement CMake build: {e}")),
        Ok(_) => {}
    }
}

pub fn ensure_binary_available(
    base_exe: &str,
    mut log: impl FnMut(String),
) -> Option<PathBuf> {
    if let Some(p) = find_binary(base_exe) {
        return Some(p);
    }
    let _guard = BOOTSTRAP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = find_binary(base_exe) {
        return Some(p);
    }
    if !tool_in_path("cmake") {
        return None;
    }
    let dir = zcstream_dir();
    ensure_repo_present("zcstream", &dir, &mut log);
    if dir.is_dir() {
        run_cmake_configure_and_build(&dir, "zcstream/build", &mut log);
    }
    find_binary(base_exe)
}
