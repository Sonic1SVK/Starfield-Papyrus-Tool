use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub champollion_path: String,
    pub compiler_path: String,
    pub compiler_type: String,
    pub import_dir: String,
    pub last_output_dir: String,
    pub postprocess_starfield: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            champollion_path: String::new(),
            compiler_path: String::new(),
            compiler_type: "caprica".to_string(),
            import_dir: String::new(),
            last_output_dir: String::new(),
            postprocess_starfield: true,
        }
    }
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

impl AppSettings {
    pub fn load() -> Self {
        let mut s = Self::default();
        let cfg = exe_dir().join("settings.json");
        if let Ok(txt) = std::fs::read_to_string(&cfg) {
            if let Ok(parsed) = serde_json::from_str::<AppSettings>(&txt) {
                s = parsed;
            }
        }
        s.auto_detect();
        s
    }

    pub fn save(&self) {
        let cfg = exe_dir().join("settings.json");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(cfg, json);
        }
    }

    pub fn auto_detect(&mut self) {
        let tools = exe_dir().join("tools");
        if self.champollion_path.is_empty() || !Path::new(&self.champollion_path).is_file() {
            for name in ["Champollion.exe", "champollion"] {
                let p = tools.join(name);
                if p.is_file() {
                    self.champollion_path = p.to_string_lossy().to_string();
                    break;
                }
            }
        }
        if self.compiler_path.is_empty() || !Path::new(&self.compiler_path).is_file() {
            let bundled_caprica = tools.join("Caprica.exe");
            let bundled_ck = tools.join("PapyrusCompiler.exe");
            if bundled_caprica.is_file() {
                self.compiler_path = bundled_caprica.to_string_lossy().to_string();
                self.compiler_type = "caprica".to_string();
            } else if bundled_ck.is_file() {
                self.compiler_path = bundled_ck.to_string_lossy().to_string();
                self.compiler_type = "papyrus".to_string();
            } else {
                for drive in ["C", "D", "E", "F", "G"] {
                    for base in ["Program Files (x86)\\Steam", "SteamLibrary"] {
                        let cand = format!("{}:\\{}\\steamapps\\common\\Starfield\\Tools\\Papyrus Compiler\\PapyrusCompiler.exe", drive, base);
                        if Path::new(&cand).is_file() {
                            self.compiler_path = cand;
                            self.compiler_type = "papyrus".to_string();
                            break;
                        }
                    }
                    if !self.compiler_path.is_empty() { break; }
                }
            }
        }
        if self.import_dir.is_empty() || !Path::new(&self.import_dir).is_dir() {
            for drive in ["C", "D", "E", "F", "G"] {
                for base in ["Program Files (x86)\\Steam", "SteamLibrary"] {
                    let cand = format!("{}:\\{}\\steamapps\\common\\Starfield\\Data\\Scripts\\Source", drive, base);
                    if Path::new(&cand).is_dir() {
                        self.import_dir = cand;
                        break;
                    }
                }
                if !self.import_dir.is_empty() { break; }
            }
        }
    }
}
