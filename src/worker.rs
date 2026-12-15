use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Sender;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

pub enum WorkerMsg {
    Log(String),
    ToolsDownloaded { champollion: Option<String>, caprica: Option<String> },
    Finished(String),
}

fn hidden_cmd(exe: &str) -> Command {
    let mut cmd = Command::new(exe);
    #[cfg(target_os = "windows")]
    { cmd.creation_flags(0x08000000); }
    cmd
}

pub fn collect_inputs(paths: &[PathBuf], ext: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in paths {
        if p.is_file() {
            if p.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case(ext)).unwrap_or(false) {
                out.push(p.clone());
            }
        } else if p.is_dir() {
            collect_dir_rec(p, ext, &mut out);
        }
    }
    out.sort();
    out.dedup();
    out
}

fn collect_dir_rec(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() { collect_dir_rec(&p, ext, out); }
            else if p.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case(ext)).unwrap_or(false) {
                out.push(p);
            }
        }
    }
}

fn postprocess_psc(psc_path: &Path, tx: &Sender<WorkerMsg>) {
    let Ok(raw) = std::fs::read_to_string(psc_path) else { return; };
    let mut text = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw).to_string();
    text = text.replace("\r\n", "\n").replace('\r', "\n");
    #[cfg(target_os = "windows")]
    { text = text.replace('\n', "\r\n"); }
    let _ = std::fs::write(psc_path, &text);

    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("Guard ") || trimmed.eq_ignore_ascii_case("Guard") {
            let _ = tx.send(WorkerMsg::Log(format!("  [WARN] {} (line {}): Starfield 'Guard' block detected.", psc_path.file_name().unwrap_or_default().to_string_lossy(), idx + 1)));
        } else if trimmed.starts_with("Struct ") {
            let _ = tx.send(WorkerMsg::Log(format!("  [INFO] {} (line {}): 'Struct' block found.", psc_path.file_name().unwrap_or_default().to_string_lossy(), idx + 1)));
        }
    }
}

pub fn run_decompile(champollion: String, inputs: Vec<PathBuf>, out_dir: PathBuf, postprocess: bool, tx: Sender<WorkerMsg>) {
    if champollion.is_empty() || !Path::new(&champollion).is_file() {
        let _ = tx.send(WorkerMsg::Finished("Error: Champollion executable missing.".into()));
        return;
    }
    let files = collect_inputs(&inputs, "pex");
    if files.is_empty() {
        let _ = tx.send(WorkerMsg::Finished("No .pex files found.".into()));
        return;
    }
    let _ = std::fs::create_dir_all(&out_dir);
    let _ = tx.send(WorkerMsg::Log(format!("Decompiling {} .pex file(s) -> {}", files.len(), out_dir.display())));
    let mut ok = 0usize;
    for pex in &files {
        let fname = pex.file_name().unwrap_or_default().to_string_lossy().to_string();
        let _ = tx.send(WorkerMsg::Log(format!("--- {} ---", fname)));
        match hidden_cmd(&champollion).arg("-p").arg(&out_dir).arg(pex).output() {
            Ok(out) => {
                for s in [String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)] {
                    if !s.trim().is_empty() { let _ = tx.send(WorkerMsg::Log(s.trim().to_string())); }
                }
                if out.status.success() {
                    ok += 1;
                    if postprocess {
                        if let Some(stem) = pex.file_stem() {
                            let psc = out_dir.join(format!("{}.psc", stem.to_string_lossy()));
                            if psc.is_file() { postprocess_psc(&psc, &tx); }
                        }
                    }
                } else {
                    let _ = tx.send(WorkerMsg::Log(format!("Failed: {} (exit {:?})", fname, out.status.code())));
                }
            }
            Err(e) => { let _ = tx.send(WorkerMsg::Log(format!("Error on {}: {}", fname, e))); }
        }
    }
    let _ = tx.send(WorkerMsg::Finished(format!("Decompile complete: {}/{} succeeded.", ok, files.len())));
}

pub fn run_compile(compiler: String, compiler_type: String, import_dir: String, inputs: Vec<PathBuf>, out_dir: PathBuf, tx: Sender<WorkerMsg>) {
    if compiler.is_empty() || !Path::new(&compiler).is_file() {
        let _ = tx.send(WorkerMsg::Finished("Error: Compiler executable missing.".into()));
        return;
    }
    let files = collect_inputs(&inputs, "psc");
    if files.is_empty() {
        let _ = tx.send(WorkerMsg::Finished("No .psc files found.".into()));
        return;
    }
    let _ = std::fs::create_dir_all(&out_dir);
    let _ = tx.send(WorkerMsg::Log(format!("Compiling {} .psc file(s) via {} -> {}", files.len(), compiler_type, out_dir.display())));
    let mut ok = 0usize;
    for psc in &files {
        let fname = psc.file_name().unwrap_or_default().to_string_lossy().to_string();
        let _ = tx.send(WorkerMsg::Log(format!("--- {} ---", fname)));
        let mut cmd = hidden_cmd(&compiler);
        if compiler_type.eq_ignore_ascii_case("caprica") {
            cmd.arg("--game").arg("starfield");
            if !import_dir.is_empty() { cmd.arg("--import").arg(&import_dir); }
            cmd.arg("--output").arg(&out_dir).arg(psc);
        } else {
            cmd.arg("-f=Starfield_Papyrus_Flags.flg");
            if !import_dir.is_empty() { cmd.arg(format!("-i={}", import_dir)); }
            cmd.arg(format!("-o={}", out_dir.display())).arg(psc);
        }
        match cmd.output() {
            Ok(out) => {
                for s in [String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)] {
                    if !s.trim().is_empty() { let _ = tx.send(WorkerMsg::Log(s.trim().to_string())); }
                }
                if out.status.success() { ok += 1; }
                else { let _ = tx.send(WorkerMsg::Log(format!("Failed: {} (exit {:?})", fname, out.status.code()))); }
            }
            Err(e) => { let _ = tx.send(WorkerMsg::Log(format!("Error on {}: {}", fname, e))); }
        }
    }
    let _ = tx.send(WorkerMsg::Finished(format!("Compile complete: {}/{} succeeded.", ok, files.len())));
}
