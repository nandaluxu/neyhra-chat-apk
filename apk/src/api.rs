// ===== api.rs: klien HTTP ke server neyhra-chat (Rust) =====
use once_cell::sync::OnceCell;
use serde_json::{json, Value};
use std::future::Future;

// reqwest WAJIB jalan di dalam tokio runtime. Slint (spawn_local) tidak punya tokio,
// jadi tanpa ini aplikasi panic -> "terhenti" begitu ada request jaringan.
static RT: OnceCell<tokio::runtime::Runtime> = OnceCell::new();

pub fn rt() -> &'static tokio::runtime::Runtime {
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

// jalankan future di runtime tokio, hasilnya bisa di-await dari event loop Slint
pub async fn run_net<F, T>(f: F) -> Result<T, String>
where
    F: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    rt().spawn(f).await.map_err(|_| "Tugas jaringan gagal".to_string())
}

pub struct Api {
    pub base: String, // https://host[:port] tanpa '/' di akhir
    pub token: String,
    pub http: reqwest::Client,
}

impl Api {
    pub fn new(base: &str, token: &str) -> Api {
        Api {
            base: base.trim_end_matches('/').to_string(),
            token: token.to_string(),
            http: {
                let _g = rt().enter();
                reqwest::Client::builder()
                    .user_agent("neyhra-apk/1.0")
                    .timeout(std::time::Duration::from_secs(100))
                    .build()
                    .unwrap_or_else(|_| reqwest::Client::new())
            },
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    fn auth(&self) -> Option<String> {
        if self.token.is_empty() {
            None
        } else {
            Some(format!("Bearer {}", self.token))
        }
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value, String> {
        let url = self.url(path);
        let http = self.http.clone();
        let auth = self.auth();
        run_net(async move {
            let mut req = http.post(url).header("Content-Type", "application/json");
            if let Some(a) = auth {
                req = req.header("Authorization", a);
            }
            let r = req.json(&body).send().await.map_err(|e| {
                if e.is_timeout() {
                    "Server terlalu lama menjawab".to_string()
                } else {
                    "Gagal terhubung ke server".to_string()
                }
            })?;
            let status = r.status().as_u16();
            let j: Value = r.json().await.map_err(|_| "Respons server tidak valid".to_string())?;
            if status >= 400 {
                return Err(j
                    .get("error")
                    .and_then(|e| e.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("Kesalahan server (HTTP {})", status)));
            }
            Ok(j)
        })
        .await
        .and_then(|r| r)
    }

    pub async fn get(&self, path: &str) -> Result<Value, String> {
        let url = self.url(path);
        let http = self.http.clone();
        let auth = self.auth();
        run_net(async move {
            let mut req = http.get(url);
            if let Some(a) = auth {
                req = req.header("Authorization", a);
            }
            let r = req.send().await.map_err(|_| "Gagal terhubung ke server".to_string())?;
            let status = r.status().as_u16();
            let j: Value = r.json().await.map_err(|_| "Respons server tidak valid".to_string())?;
            if status >= 400 {
                return Err(format!("Kesalahan server (HTTP {})", status));
            }
            Ok(j)
        })
        .await
        .and_then(|r| r)
    }

    // ---------- akun ----------
    pub async fn login(&self, username: &str, password: &str) -> Result<Value, String> {
        self.post("/api/auth/login", json!({ "username": username, "password": password })).await
    }

    pub async fn register(&self, username: &str, password: &str) -> Result<Value, String> {
        self.post("/api/auth/register", json!({ "username": username, "password": password })).await
    }

    // ---------- karakter ----------
    pub async fn chars(&self) -> Result<Value, String> {
        self.get("/api/chars").await
    }

    // ---------- chat 1-lawan-1 ----------
    pub async fn chat(
        &self,
        client_id: &str,
        char_id: &str,
        message: &str,
        user: &str,
        history: &[(String, String)],
        rel: i64,
    ) -> Result<Value, String> {
        let hist: Vec<Value> = history
            .iter()
            .map(|(r, t)| json!([r, t]))
            .collect();
        let mut body = json!({
            "clientId": client_id,
            "char": char_id,
            "message": message,
            "userName": user,
            "history": hist,
            "voice": { "on": false }
        });
        if rel > 0 {
            body["rel"] = json!({ "rel": rel, "mood": 50, "shift": "" });
        }
        self.post("/api/chat", body).await
    }

    // ---------- chat global ----------
    pub async fn gc_history(&self, client_id: &str) -> Result<Value, String> {
        self.post("/api/gc/history", json!({ "clientId": client_id, "limit": 30 })).await
    }

    pub async fn gc_sync(&self, client_id: &str, since: i64) -> Result<Value, String> {
        self.post("/api/gc/sync", json!({ "clientId": client_id, "since": since, "tombSince": 0 })).await
    }

    pub async fn gc_send(&self, client_id: &str, name: &str, text: &str) -> Result<Value, String> {
        self.post("/api/gc/send", json!({ "clientId": client_id, "name": name, "text": text })).await
    }
}
