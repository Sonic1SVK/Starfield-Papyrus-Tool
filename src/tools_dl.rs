use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use crate::worker::WorkerMsg;

fn download_direct(url: &str, archive_name: &str, target_exe: &str, tools_dir: &Path, tx: &Sender<WorkerMsg>) -> Result<PathBuf, String> {
    let _ = tx.send(WorkerMsg::Log(format!("Downloading {}...", archive_name)));
    let dl = ureq::get(url)
        .set("User-Agent", "StarfieldPapyrusTool/2.0")
        .call()
        .map_err(|e| format!("Download failed ({}): {}", url, e))?;

    let mut bytes = Vec::new();
    dl.into_reader()
        .take(100 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Read stream error: {}", e))?;

    std::fs::create_dir_all(tools_dir).map_err(|e| e.to_string())?;
    let archive_path = tools_dir.join(archive_name);
    std::fs::write(&archive_path, &bytes).map_err(|e| e.to_string())?;

    if archive_name.ends_with(".zip") {
        let file = std::fs::File::open(&archive_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("ZIP error: {}", e))?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            if entry.is_dir() { continue; }
            if let Some(fname) = Path::new(entry.name()).file_name().map(|f| f.to_os_string()) {
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
                std::fs::write(tools_dir.join(fname), buf).map_err(|e| e.to_string())?;
            }
        }
        let _ = std::fs::remove_file(&archive_path);
    } else if archive_name.ends_with(".7z") {
        let tmp_dir = tools_dir.join("_extract_tmp");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        sevenz_rust::decompress_file(&archive_path, &tmp_dir)
            .map_err(|e| format!("7z extract error: {}", e))?;
        copy_files_flat(&tmp_dir, tools_dir)?;
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let _ = std::fs::remove_file(&archive_path);
    }

    let final_exe = tools_dir.join(target_exe);
    if final_exe.is_file() {
        let _ = tx.send(WorkerMsg::Log(format!("Ready: {}", final_exe.display())));
        Ok(final_exe)
    } else {
        Err(format!("{} not found after extracting {}", target_exe, archive_name))
    }
}

fn copy_files_flat(src: &Path, dst: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
        let p = entry.map_err(|e| e.to_string())?.path();
        if p.is_dir() { copy_files_flat(&p, dst)?; }
        else if let Some(name) = p.file_name() { std::fs::copy(&p, dst.join(name)).map_err(|e| e.to_string())?; }
    }
    Ok(())
}

pub fn download_champollion_and_caprica(tools_dir: PathBuf, tx: Sender<WorkerMsg>) {
    let champ = download_direct(
        "https://github.com/Orvid/Champollion/releases/download/v1.3.2/Champollion.v1.3.2.zip",
        "Champollion.v1.3.2.zip",
        "Champollion.exe",
        &tools_dir,
        &tx,
    );
    let caprica = download_direct(
        "https://github.com/Orvid/Caprica/releases/download/v0.3.0/Caprica.v0.3.0.7z",
        "Caprica.v0.3.0.7z",
        "Caprica.exe",
        &tools_dir,
        &tx,
    );

    if let Err(e) = &champ { let _ = tx.send(WorkerMsg::Log(format!("ERROR (Champollion): {}", e))); }
    if let Err(e) = &caprica { let _ = tx.send(WorkerMsg::Log(format!("ERROR (Caprica): {}", e))); }

    let ok_all = champ.is_ok() && caprica.is_ok();
    let _ = tx.send(WorkerMsg::ToolsDownloaded {
        champollion: champ.ok().map(|p| p.to_string_lossy().to_string()),
        caprica: caprica.ok().map(|p| p.to_string_lossy().to_string()),
    });
    let _ = tx.send(WorkerMsg::Finished(if ok_all {
        "All tools downloaded and configured.".to_string()
    } else {
        "Download finished with warnings (see log).".to_string()
    }));
}
