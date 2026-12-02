// ===== store.rs: penyimpanan lokal APK (konfigurasi + riwayat chat) =====
use once_cell::sync::OnceCell;
use serde_json::{json, Value};
use std::path::PathBuf;

static DATA_DIR: OnceCell<PathBuf> = OnceCell::new();

pub fn set_data_dir(p: PathBuf) {
    let _ = DATA_DIR.set(p);
}

fn dir() -> PathBuf {
    DATA_DIR
        .get()
        .cloned()
        .unwrap_or_else(|| std::env::temp_dir().join("neyhra"))
}

// ---------- konfigurasi ----------
pub struct Config {
    pub server: String,
    pub token: String,
    pub username: String,
    pub name: String,
    pub client_id: String,
}

fn cfg_path() -> PathBuf {
    dir().join("config.json")
}

pub fn load_config() -> Config {
    let d = std::fs::read_to_string(cfg_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or(Value::Null);
    Config {
        server: d.get("server").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        token: d.get("token").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        username: d.get("username").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        name: d.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        client_id: d
            .get("clientId")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
    }
}

pub fn save_config(c: &Config) {
    std::fs::create_dir_all(dir()).ok();
    let v = json!({
        "server": c.server,
        "token": c.token,
        "username": c.username,
        "name": c.name,
        "clientId": c.client_id
    });
    std::fs::write(cfg_path(), v.to_string()).ok();
}

// ---------- riwayat chat per karakter ----------
// bentuk: { "charId": { "msgs": [[mine, text, time-ms], ...], "rel": 0 } }
fn hist_path() -> PathBuf {
    dir().join("history.json")
}

pub struct ChatStore {
    pub data: Value,
}

impl ChatStore {
    pub fn load() -> ChatStore {
        let data = std::fs::read_to_string(hist_path())
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .unwrap_or_else(|| json!({}));
        ChatStore { data }
    }

    pub fn save(&self) {
        std::fs::create_dir_all(dir()).ok();
        std::fs::write(hist_path(), self.data.to_string()).ok();
    }

    pub fn msgs(&self, char_id: &str) -> Vec<(bool, String, i64)> {
        self.data
            .pointer(&format!("/{}", char_id))
            .and_then(|c| c.get("msgs"))
            .and_then(|m| m.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| {
                        Some((
                            m.get(0)?.as_bool()?,
                            m.get(1)?.as_str()?.to_string(),
                            m.get(2)?.as_i64()?,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn rel(&self, char_id: &str) -> i64 {
        self.data
            .pointer(&format!("/{}", char_id))
            .and_then(|c| c.get("rel"))
            .and_then(|r| r.as_i64())
            .unwrap_or(0)
    }

    pub fn push_msg(&mut self, char_id: &str, mine: bool, text: &str, t: i64) {
        if self.data.get(char_id).is_none() {
            self.data[char_id] = json!({ "msgs": [], "rel": 0 });
        }
        let arr = self
            .data
            .pointer_mut(&format!("/{}/msgs", char_id))
            .and_then(|m| m.as_array_mut().map(|a| a));
        if let Some(a) = arr {
            a.push(json!([mine, text, t]));
            // simpan maksimal 150 pesan terakhir (sama seperti web)
            let n = a.len();
            if n > 150 {
                a.drain(..n - 150);
            }
        }
        self.save();
    }

    pub fn add_rel(&mut self, char_id: &str, d: i64) {
        if self.data.get(char_id).is_none() {
            self.data[char_id] = json!({ "msgs": [], "rel": 0 });
        }
        if let Some(r) = self.data.pointer_mut(&format!("/{}/rel", char_id)) {
            let cur = r.as_i64().unwrap_or(0);
            *r = json!((cur + d).max(0));
        }
        self.save();
    }
}

// ---------- jejak crash (dibaca lagi saat aplikasi dibuka berikutnya) ----------
fn crash_path() -> PathBuf {
    dir().join("crash.txt")
}

pub fn write_crash(msg: &str) {
    std::fs::create_dir_all(dir()).ok();
    std::fs::write(crash_path(), msg).ok();
}

pub fn take_crash() -> Option<String> {
    let s = std::fs::read_to_string(crash_path()).ok()?;
    std::fs::remove_file(crash_path()).ok();
    if s.trim().is_empty() { None } else { Some(s) }
}
