// ===== lib.rs: aplikasi Android native neyhra chat (Slint + Rust) =====
// Klien aplikasi chat: login -> Beranda (daftar karakter) -> chat 1-lawan-1 + Chat Global.
// Data obrolan milik akun di server: login akun yang sama seperti di web.
pub mod api;
pub mod store;
#[cfg(target_os = "android")]
mod libcxx_shim;

use once_cell::sync::OnceCell;
use slint::{ComponentHandle, Model, ModelRc, VecModel, Weak};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

slint::include_modules!();

static APP: OnceCell<Weak<AppWindow>> = OnceCell::new();
static CLIENT_ID: OnceCell<String> = OnceCell::new();

// model UI: hidup di thread UI (VecModel tidak Sync)
thread_local! {
    static CHARS_MODEL: Rc<VecModel<CharItem>> = Rc::new(VecModel::default());
    static MSG_MODEL: Rc<VecModel<Msg>> = Rc::new(VecModel::default());
    static GC_MODEL: Rc<VecModel<Msg>> = Rc::new(VecModel::default());
}
pub fn chars_model() -> Rc<VecModel<CharItem>> { CHARS_MODEL.with(|m| m.clone()) }
pub fn msg_model() -> Rc<VecModel<Msg>> { MSG_MODEL.with(|m| m.clone()) }
pub fn gc_model() -> Rc<VecModel<Msg>> { GC_MODEL.with(|m| m.clone()) }

// ganti seluruh isi model (VecModel tidak punya set_row_data_vec)
pub fn set_rows<T: Clone + 'static>(m: &VecModel<T>, items: Vec<T>) {
    m.clear();
    for it in items {
        m.push(it);
    }
}

fn ui() -> Option<AppWindow> {
    APP.get().and_then(|w| w.upgrade())
}

fn toast(a: &AppWindow, msg: &str) {
    a.set_toast(msg.into());
    let w = a.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(2600), move || {
        if let Some(a) = w.upgrade() {
            a.set_toast("".into());
        }
    });
}

fn hhmm(ms: i64) -> String {
    let secs = ms.div_euclid(1000) + 7 * 3600;
    let h = (secs / 3600) % 24;
    let m = (secs % 3600) / 60;
    format!("{:02}:{:02}", h, m)
}

// ---------- state ----------
#[derive(Clone)]
struct CharInfo {
    id: String,
    name: String,
    tagline: String,
    avatar_url: String,
}

// Alamat server dikunci ke satu domain (tidak bisa diubah dari aplikasi)
const SERVER_URL: &str = "https://neyhraplayground.my.id";

struct State {
    token: String,
    username: String,
    name: String,
    server: String,
    chat: Mutex<store::ChatStore>,
    chars: Mutex<Vec<CharInfo>>,
}

static STATE: OnceCell<Arc<Mutex<Option<Arc<State>>>>> = OnceCell::new();

fn state_slot() -> &'static Arc<Mutex<Option<Arc<State>>>> {
    STATE.get_or_init(|| Arc::new(Mutex::new(None)))
}

fn state() -> Option<Arc<State>> {
    state_slot().lock().unwrap().clone()
}

fn set_state(s: State) {
    *state_slot().lock().unwrap() = Some(Arc::new(s));
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn first_upper(s: &str) -> String {
    s.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
}

// ---------- diagnostik: log ke logcat + jejak panic ----------
#[cfg(target_os = "android")]
mod alog {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int};
    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }
    pub fn write(prio: i32, msg: &str) {
        let tag = CString::new("neyhra").unwrap_or_default();
        let text = CString::new(msg.replace('\0', " ")).unwrap_or_default();
        unsafe {
            __android_log_write(prio, tag.as_ptr(), text.as_ptr());
        }
    }
}

pub fn log_info(msg: &str) {
    #[cfg(target_os = "android")]
    alog::write(4, msg);
    #[cfg(not(target_os = "android"))]
    eprintln!("[neyhra] {}", msg);
}

pub fn log_error(msg: &str) {
    #[cfg(target_os = "android")]
    alog::write(6, msg);
    #[cfg(not(target_os = "android"))]
    eprintln!("[neyhra][ERROR] {}", msg);
}

pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {}", info);
        log_error(&msg);
        store::write_crash(&msg);
    }));
}

// ---------- aplikasi ----------
pub fn app_main() {
    log_info("app_main: membuat jendela");
    let a = match AppWindow::new() {
        Ok(a) => a,
        Err(e) => {
            log_error(&format!("AppWindow::new gagal: {}", e));
            store::write_crash(&format!("AppWindow::new gagal: {}", e));
            return;
        }
    };
    log_info("app_main: jendela dibuat");
    let _ = APP.set(a.as_weak());

    let cfg0 = store::load_config();
    let _ = CLIENT_ID.set(cfg0.client_id.clone());

    // model UI
    a.set_chars(ModelRc::new(chars_model()));
    a.set_messages(ModelRc::new(msg_model()));
    a.set_gc_messages(ModelRc::new(gc_model()));

    // layar awal: sudah punya token -> langsung Beranda
    a.set_server_url(SERVER_URL.into());
    if !cfg0.token.is_empty() {
        a.set_username(cfg0.username.clone().into());
        a.set_me_name(cfg0.name.clone().into());
        a.set_letter_me(first_upper(&cfg0.name).into());
        a.set_logged_in(true);
        a.set_screen("home".into());
        enter_state(&cfg0);
        boot(&a);
    } else {
        a.set_screen("login".into());
    }

    // tampilkan jejak crash dari sesi sebelumnya (kalau ada)
    if let Some(c) = store::take_crash() {
        let short: String = c.chars().take(260).collect();
        a.set_login_msg(format!("Crash sebelumnya: {}", short).into());
        if a.get_logged_in() {
            toast(&a, &format!("Crash sebelumnya: {}", short));
        }
    }
    log_info("app_main: UI siap, menjalankan event loop");

    // ---- login / daftar ----
    {
        let w = a.as_weak();
        a.on_login_tap(move || {
            let a = w.unwrap();
            if a.get_busy() {
                return;
            }
            let server = SERVER_URL.to_string();
            let user = a.get_username().to_string().trim().to_lowercase();
            let pass = a.get_password().to_string();
            let reg = a.get_reg_mode();
            if user.len() < 3 || pass.len() < 6 {
                a.set_login_msg("Username minimal 3 karakter, password minimal 6.".into());
                return;
            }
            a.set_busy(true);
            a.set_login_msg(if reg { "Mendaftar…" } else { "Masuk…" }.into());
            let w2 = w.clone();
            slint::spawn_local(async move {
                let api = api::Api::new(&server, "");
                let res = if reg {
                    api.register(&user, &pass).await
                } else {
                    api.login(&user, &pass).await
                };
                let a = match w2.upgrade() {
                    Some(a) => a,
                    None => return,
                };
                a.set_busy(false);
                match res {
                    Ok(r) => {
                        let token = r.get("token").and_then(|t| t.as_str()).unwrap_or("").to_string();
                        let name = r.get("name").and_then(|t| t.as_str()).unwrap_or("").to_string();
                        if token.is_empty() {
                            a.set_login_msg("Server menjawab tanpa token.".into());
                            return;
                        }
                        let cfg = store::Config {
                            server: server.clone(),
                            token,
                            username: user.clone(),
                            name: name.clone(),
                            client_id: CLIENT_ID.get().unwrap().clone(),
                        };
                        store::save_config(&cfg);
                        enter_state(&cfg);
                        a.set_me_name(name.clone().into());
                        a.set_letter_me(first_upper(&name).into());
                        a.set_logged_in(true);
                        a.set_login_msg("".into());
                        a.set_screen("home".into());
                        boot(&a);
                    }
                    Err(e) => a.set_login_msg(e.into()),
                }
            })
            .unwrap();
        });
    }

    // ---- buka chat karakter ----
    {
        let w = a.as_weak();
        a.on_open_char(move |id| {
            let a = w.unwrap();
            let st = match state() {
                Some(s) => s,
                None => return,
            };
            let cid = id.to_string();
            let c = st.chars.lock().unwrap().iter().find(|c| c.id == cid).cloned();
            let c = match c {
                Some(c) => c,
                None => return,
            };
            a.set_chat_id(id.clone());
            a.set_chat_name(c.name.clone().into());
            a.set_chat_status("online".into());
            let msgs = st.chat.lock().unwrap().msgs(&cid);
            let model = msg_model();
            set_rows(&model, msgs.iter()
                .map(|(mine, text, t)| Msg {
                    mine: *mine,
                    sender: "".into(),
                    text: text.as_str().into(),
                    time: hhmm(*t).into(),
                })
                .collect());
            a.set_screen("chat".into());
        });
    }

    // ---- kirim pesan chat ----
    {
        let w = a.as_weak();
        a.on_send_tap(move || {
            let a = w.unwrap();
            if a.get_busy() {
                return;
            }
            let text = a.get_draft().to_string().trim().to_string();
            if text.is_empty() {
                return;
            }
            let st = match state() {
                Some(s) => s,
                None => return,
            };
            let char_id = a.get_chat_id().to_string();
            let user = st.name.clone();
            let now = now_ms();
            let client_id = CLIENT_ID.get().unwrap().clone();
            a.set_busy(true);
            a.set_draft("".into());
            msg_model().push(Msg {
                mine: true,
                sender: "".into(),
                text: text.clone().into(),
                time: hhmm(now).into(),
            });
            st.chat.lock().unwrap().push_msg(&char_id, true, &text, now);
            a.set_chat_typing(true);

            // riwayat untuk prompt (maks 24 terakhir)
            let msgs = st.chat.lock().unwrap().msgs(&char_id);
            let mut hist: Vec<(String, String)> = Vec::new();
            for (mine, t, _) in msgs.iter().rev().take(24).rev() {
                hist.push((if *mine { "user".into() } else { "char".into() }, t.clone()));
            }
            let rel = st.chat.lock().unwrap().rel(&char_id);
            let api = api::Api::new(&st.server, &st.token);
            let w2 = w.clone();
            slint::spawn_local(async move {
                let res = api.chat(&client_id, &char_id, &text, &user, &hist, rel).await;
                let a = match w2.upgrade() {
                    Some(a) => a,
                    None => return,
                };
                a.set_busy(false);
                a.set_chat_typing(false);
                match res {
                    Ok(r) => {
                        let reply = r.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        if reply.is_empty() {
                            toast(&a, "Balasan kosong, coba lagi.");
                            return;
                        }
                        let now2 = now_ms();
                        msg_model().push(Msg {
                            mine: false,
                            sender: "".into(),
                            text: reply.clone().into(),
                            time: hhmm(now2).into(),
                        });
                        if let Some(s2) = state() {
                            s2.chat.lock().unwrap().push_msg(&char_id, false, &reply, now2);
                            let dexp = r.get("dExp").and_then(|x| x.as_i64()).unwrap_or(0);
                            if dexp != 0 {
                                s2.chat.lock().unwrap().add_rel(&char_id, dexp);
                            }
                        }
                    }
                    Err(e) => {
                        toast(&a, &e);
                        a.set_draft(text.into());
                    }
                }
            })
            .unwrap();
        });
    }

    // ---- buka chat global ----
    {
        let w = a.as_weak();
        a.on_gc_open(move || {
            let a = w.unwrap();
            a.set_screen("gc".into());
            let st = match state() {
                Some(s) => s,
                None => return,
            };
            let client_id = CLIENT_ID.get().unwrap().clone();
            let api = api::Api::new(&st.server, &st.token);
            let w2 = w.clone();
            slint::spawn_local(async move {
                if let Ok(r) = api.gc_history(&client_id).await {
                    if let Some(a) = w2.upgrade() {
                        let msgs = r.get("msgs").and_then(|x| x.as_array()).map(|x| x.as_slice()).unwrap_or(&[]);
                        let items: Vec<Msg> = msgs
                            .iter()
                            .map(|m| Msg {
                                mine: false,
                                sender: m.get("senderName").and_then(|t| t.as_str()).unwrap_or("Tamu").into(),
                                text: m.get("text").and_then(|t| t.as_str()).unwrap_or("").into(),
                                time: hhmm(m.get("ts").and_then(|t| t.as_i64()).unwrap_or(0)).into(),
                            })
                            .collect();
                        set_rows(&gc_model(), items);
                    }
                }
            })
            .unwrap();
        });
    }

    // ---- kirim pesan chat global ----
    {
        let w = a.as_weak();
        a.on_send_gc_tap(move || {
            let a = w.unwrap();
            if a.get_gc_busy() {
                return;
            }
            let text = a.get_draft().to_string().trim().to_string();
            if text.is_empty() {
                return;
            }
            let st = match state() {
                Some(s) => s,
                None => return,
            };
            let client_id = CLIENT_ID.get().unwrap().clone();
            let name = if st.name.is_empty() { "Tamu".to_string() } else { st.name.clone() };
            let api = api::Api::new(&st.server, &st.token);
            a.set_gc_busy(true);
            a.set_draft("".into());
            let w2 = w.clone();
            slint::spawn_local(async move {
                let res = api.gc_send(&client_id, &name, &text).await;
                if let Some(a) = w2.upgrade() {
                    a.set_gc_busy(false);
                    match res {
                        Ok(r) => {
                            if let Some(m) = r.get("m") {
                                let text = m.get("text").and_then(|t| t.as_str()).unwrap_or("");
                                let sender = m.get("senderName").and_then(|t| t.as_str()).unwrap_or("Tamu");
                                let ts = m.get("ts").and_then(|t| t.as_i64()).unwrap_or(0);
                                gc_model().push(Msg {
                                    mine: false,
                                    sender: sender.into(),
                                    text: text.into(),
                                    time: hhmm(ts).into(),
                                });
                            }
                        }
                        Err(e) => {
                            toast(&a, &e);
                            a.set_draft(text.into());
                        }
                    }
                }
            })
            .unwrap();
        });
    }

    // ---- kembali / keluar ----
    a.on_back_tap({
        let w = a.as_weak();
        move || {
            let a = w.unwrap();
            a.set_screen("home".into());
        }
    });
    a.on_logout_tap({
        let w = a.as_weak();
        move || {
            let a = w.unwrap();
            let cfg = store::Config {
                server: SERVER_URL.to_string(),
                token: "".into(),
                username: "".into(),
                name: "".into(),
                client_id: CLIENT_ID.get().unwrap().clone(),
            };
            store::save_config(&cfg);
            *state_slot().lock().unwrap() = None;
            a.set_logged_in(false);
            a.set_me_name("".into());
            a.set_password("".into());
            a.set_screen("login".into());
        }
    });

    // ---- pencarian karakter ----
    a.on_search_changed({
        let w = a.as_weak();
        move || {
            let a = w.unwrap();
            let st = match state() {
                Some(s) => s,
                None => return,
            };
            let q = a.get_search().to_lowercase();
            let items: Vec<CharItem> = st
                .chars
                .lock()
                .unwrap()
                .iter()
                .filter(|c| {
                    q.is_empty()
                        || c.name.to_lowercase().contains(&q)
                        || c.tagline.to_lowercase().contains(&q)
                })
                .map(|c| CharItem {
                    id: c.id.clone().into(),
                    name: c.name.clone().into(),
                    tagline: c.tagline.clone().into(),
                    letter: first_upper(&c.name).into(),
                    avatar: slint::Image::default(),
                })
                .collect();
            let n = items.len();
            set_rows(&chars_model(), items);
            let _ = n;
        }
    });

    // polling chat global tiap 5 detik saat layarnya terbuka
    let poll_timer = slint::Timer::default();
    {
        let w = a.as_weak();
        let pt = &poll_timer;
        pt.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(5), move || {
            let a = match w.upgrade() {
                Some(a) => a,
                None => return,
            };
            if a.get_screen() != "gc" {
                return;
            }
            let st = match state() {
                Some(s) => s,
                None => return,
            };
            let client_id = CLIENT_ID.get().unwrap().clone();
            let api = api::Api::new(&st.server, &st.token);
            let w2 = w.clone();
            slint::spawn_local(async move {
                if let Ok(r) = api.gc_sync(&client_id, 0).await {
                    if let Some(a) = w2.upgrade() {
                        let count = r.get("count").and_then(|x| x.as_i64()).unwrap_or(0);
                        a.set_gc_online(count as i32);
                        let msgs = r.get("msgs").and_then(|x| x.as_array()).map(|x| x.as_slice()).unwrap_or(&[]);
                        if !msgs.is_empty() {
                            let model = gc_model();
                            let existing: Vec<String> =
                                model.iter().map(|m| m.text.to_string()).collect();
                            for g in msgs.iter() {
                                let text = g.get("text").and_then(|t| t.as_str()).unwrap_or("");
                                if !existing.contains(&text.to_string()) {
                                    model.push(Msg {
                                        mine: false,
                                        sender: g.get("senderName").and_then(|t| t.as_str()).unwrap_or("Tamu").into(),
                                        text: text.into(),
                                        time: hhmm(g.get("ts").and_then(|t| t.as_i64()).unwrap_or(0)).into(),
                                    });
                                }
                            }
                        }
                    }
                }
            })
            .ok();
        });
    }

    if let Err(e) = a.run() {
        log_error(&format!("event loop berhenti dengan error: {}", e));
    }
    log_info("app_main: event loop selesai");
    drop(poll_timer);
}

fn enter_state(cfg: &store::Config) {
    set_state(State {
        token: cfg.token.clone(),
        username: cfg.username.clone(),
        name: cfg.name.clone(),
        server: SERVER_URL.to_string(),
        chat: Mutex::new(store::ChatStore::load()),
        chars: Mutex::new(Vec::new()),
    });
}

// muat daftar karakter + avatar
fn boot(a: &AppWindow) {
    let st = match state() {
        Some(s) => s,
        None => return,
    };
    let api = api::Api::new(&st.server, &st.token);
    let w = a.as_weak();
    slint::spawn_local(async move {
        match api.chars().await {
            Ok(r) => {
                let mut list: Vec<CharInfo> = Vec::new();
                if let Some(arr) = r.as_array() {
                    for c in arr {
                        let id = c.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let name = c.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let tagline = c.get("tagline").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let mut avatar = c.get("avatar").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        // avatar AI buatan user berupa path relatif (/media/..., /api/auth/aichar-av/...) -> tambah alamat server
                        if avatar.starts_with('/') {
                            avatar = format!("{}{}", SERVER_URL, avatar);
                        }
                        if !id.is_empty() && !name.is_empty() {
                            list.push(CharInfo { id, name, tagline, avatar_url: avatar });
                        }
                    }
                }
                if let Some(st) = state() {
                    *st.chars.lock().unwrap() = list.clone();
                    // tampilkan kartu (avatar menyusul)
                    let items: Vec<CharItem> = list
                        .iter()
                        .map(|c| CharItem {
                            id: c.id.clone().into(),
                            name: c.name.clone().into(),
                            tagline: c.tagline.clone().into(),
                            letter: first_upper(&c.name).into(),
                            avatar: slint::Image::default(),
                        })
                        .collect();
                    set_rows(&chars_model(), items);
                    // muat avatar satu per satu di belakang (data piksel dikirim ke UI thread)
                    for (i, c) in list.iter().enumerate() {
                        let url = c.avatar_url.clone();
                        let w2 = w.clone();
                        slint::spawn_local(async move {
                            let px = fetch_pixels(&url).await;
                            if let Some((data, ww, hh)) = px {
                                let _ = slint::invoke_from_event_loop(move || {
                                    if let Some(a) = w2.upgrade() {
                                        let _ = a;
                                        let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&data, ww, hh);
                                        let img = slint::Image::from_rgba8(buf);
                                        let model = chars_model();
                                        if let Some(mut it) = model.row_data(i) {
                                            it.avatar = img;
                                            model.set_row_data(i, it);
                                        }
                                    }
                                });
                            }
                        })
                        .ok();
                    }
                }
            }
            Err(e) => {
                if let Some(a) = w.upgrade() {
                    toast(&a, &format!("Gagal memuat karakter: {}", e));
                }
            }
        }
    })
    .unwrap();
}

// unduh + decode avatar menjadi piksel RGBA (data Send bisa lintas thread)
async fn fetch_pixels(url: &str) -> Option<(Vec<u8>, u32, u32)> {
    if url.is_empty() {
        return None;
    }
    let url = url.to_string();
    api::run_net(async move {
        let r = reqwest::get(&url).await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        let b = r.bytes().await.ok()?;
        let img = image::load_from_memory(&b).ok()?;
        let rgba = img.to_rgba8();
        Some((rgba.as_raw().clone(), rgba.width(), rgba.height()))
    })
    .await
    .ok()
    .flatten()
}

// ---------- titik masuk Android ----------
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: slint::android::AndroidApp) {
    install_panic_hook();
    log_info("android_main: mulai");
    if let Some(p) = app.internal_data_path() {
        store::set_data_dir(p);
    } else if let Some(p) = app.external_data_path() {
        let p = p.join("data");
        std::fs::create_dir_all(&p).ok();
        store::set_data_dir(p);
    }
    log_info("android_main: data dir siap, init Slint");
    if let Err(e) = slint::android::init(app.clone()) {
        log_error(&format!("slint::android::init gagal: {}", e));
        store::write_crash(&format!("slint::android::init gagal: {}", e));
        return;
    }
    log_info("android_main: Slint init ok");
    app_main();
    log_info("android_main: selesai");
}
