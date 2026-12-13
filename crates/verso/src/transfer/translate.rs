//! The Settings tab's Translation API: read and update the translation provider and DeepL
//! API key over Wi-Fi so readers can paste a 39-character key from a phone or
//! computer instead of typing it on e-ink. The stored key is never written to
//! logs, and responses carry only its last four characters (`key_hint`) so the
//! page can show which key is saved.

use std::sync::Arc;

use serde_json::{Value, json};

use super::http::{Body, Response};
use super::upload::{ActivitySink, err, read_json, restart_first};
use super::{Activity, SettingChange};
use crate::online::translate::{KeyError, deepl_tier, parse_deepl_key};
use crate::store::{Settings, Store, TranslateProvider};

const MAX_BODY: usize = 1024;

pub struct Translate {
    store: Store,
    activity: Arc<dyn ActivitySink>,
}

impl Translate {
    pub fn new(store: Store, activity: Arc<dyn ActivitySink>) -> Self {
        Self { store, activity }
    }

    /// `GET /api/translate`
    pub fn get(&self) -> Response {
        Response::json(200, &self.state(&self.store.settings()))
    }

    /// `PUT /api/translate`
    pub fn update(&self, body: &mut Body<'_>) -> Response {
        if self.store.live_data_edited() {
            return Response::json(
                409,
                &json!({
                    "error": restart_first(&self.store),
                    "restart": true,
                }),
            );
        }
        #[derive(serde::Deserialize)]
        struct Update {
            provider: Option<TranslateProvider>,
            api_key: Option<String>,
        }
        let update: Update = match read_json(body, MAX_BODY, "Invalid JSON body.") {
            Ok(update) => update,
            Err(response) => return response,
        };
        let parsed_key = match update.api_key {
            Some(raw_key) => match parse_deepl_key(&raw_key) {
                Ok(parsed) => Some(parsed),
                Err(why) => return err(400, &self.store.l10n().t(key_error(why))),
            },
            None => None,
        };
        let mut change = None;
        let mut updated = None;
        if let Err(e) = self.store.update_settings(|settings| {
            if let Some(parsed) = parsed_key {
                change =
                    Some(if parsed.is_some() { SettingChange::DeepLKeySaved } else { SettingChange::DeepLKeyRemoved });
                settings.deepl_api_key = parsed;
            }
            if let Some(provider) = update.provider {
                if change.is_none() && settings.translate_provider != provider {
                    change = Some(SettingChange::TranslateProvider(provider));
                }
                settings.translate_provider = provider;
            }
            updated = Some(settings.clone());
        }) {
            log::error!("web app: saving translation settings: {e:#}");
            return err(500, &self.store.l10n().t("web-translate-save-failed"));
        }
        let settings = updated.unwrap();
        log::info!(
            "web app: updated translation settings (provider={:?}, key_set={})",
            settings.translate_provider,
            settings.deepl_api_key.is_some()
        );
        if let Some(change) = change {
            self.activity.push(Activity::Setting(change));
        }
        Response::json(200, &self.state(&settings))
    }

    fn state(&self, settings: &Settings) -> Value {
        let key_tier = settings.deepl_api_key.as_deref().map(|k| deepl_tier(k).as_str());
        json!({
            "provider": settings.translate_provider,
            "has_key": settings.deepl_api_key.is_some(),
            "key_tier": key_tier,
            "key_hint": settings.deepl_api_key.as_deref().map(key_hint),
            "restart": self.store.live_data_edited(),
        })
    }
}

/// The last four characters of a key, keeping a Free key's `:fx` suffix, so
/// readers can recognize the saved key. Too short a key reveals nothing.
fn key_hint(key: &str) -> String {
    let (body, suffix) = key.strip_suffix(":fx").map_or((key, ""), |b| (b, ":fx"));
    let chars: Vec<char> = body.chars().collect();
    if chars.len() <= 8 {
        return suffix.to_owned();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{tail}{suffix}")
}

/// The message the web app shows for a refused key, the device's own.
fn key_error(why: KeyError) -> &'static str {
    match why {
        KeyError::TooLong => "translate-key-too-long",
        KeyError::Invalid => "translate-key-invalid",
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::transfer::api::{Api, Context};
    use crate::transfer::auth::Auth;
    use crate::transfer::progress_sync::ProgressSync;
    use crate::transfer::server::{Server, Timeouts};
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::Mutex;
    use std::time::Duration;

    #[derive(Default)]
    pub(crate) struct Recorded(pub Mutex<Vec<Activity>>);

    impl ActivitySink for Recorded {
        fn begin_receiving(&self, _name: String) -> u64 {
            0
        }
        fn finish_receiving(&self, _id: u64, _received: Option<Activity>) {}
        fn push(&self, activity: Activity) {
            self.0.lock().unwrap().push(activity);
        }
    }

    /// A web app with the Settings tab's Translation and Sync handlers, signed in.
    pub(crate) struct Env {
        dir: tempfile::TempDir,
        pub store: Store,
        server: Server,
        cookie: String,
        pub activity: Arc<Recorded>,
    }

    impl Env {
        pub fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let store = Store::at(dir.path().join("data"));
            let activity = Arc::new(Recorded::default());
            let translate = Translate::new(store.clone(), activity.clone());
            let progress_sync = ProgressSync::new(store.clone(), activity.clone());
            let api = Arc::new(Api::new(
                Auth::with_code("4827".into()),
                Context {
                    port: 80,
                    names: Box::new(|| vec!["verso.local".into()]),
                    status: Box::new(|| json!({})),
                    changed: Box::new(|| {}),
                    books: None,
                    dictionaries: None,
                    files: None,
                    translate: Some(translate),
                    screenshots: None,
                    progress_sync: Some(progress_sync),
                    catalogs: None,
                },
            ));
            let server = Server::start("127.0.0.1:0".parse().unwrap(), api, Timeouts::default()).unwrap();
            let mut env = Self { dir, store, server, cookie: String::new(), activity };
            let (status, head, _) = env
                .raw("POST /api/login HTTP/1.1\r\nHost: verso.local\r\nX-Verso-Request: 1\r\n", r#"{"code":"4827"}"#);
            assert_eq!(status, 200);
            env.cookie =
                head.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).unwrap().split(';').next().unwrap().into();
            env
        }

        fn raw(&self, head: &str, body: &str) -> (u16, String, String) {
            let mut stream = TcpStream::connect(self.server.addr()).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let req = format!("{head}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            stream.write_all(req.as_bytes()).unwrap();
            let mut resp = String::new();
            stream.read_to_string(&mut resp).unwrap();
            let (h, b) = resp.split_once("\r\n\r\n").unwrap();
            (h[9..12].parse().unwrap(), h.to_owned(), b.to_owned())
        }

        pub fn dir(&self) -> &std::path::Path {
            self.dir.path()
        }

        pub fn get(&self, path: &str) -> (u16, Value) {
            let head = format!("GET {path} HTTP/1.1\r\nHost: verso.local\r\nCookie: {}\r\n", self.cookie);
            let (code, _, body) = self.raw(&head, "");
            (code, serde_json::from_str(&body).unwrap())
        }

        pub fn put(&self, path: &str, payload: Value) -> (u16, Value) {
            let head = format!(
                "PUT {path} HTTP/1.1\r\nHost: verso.local\r\nCookie: {}\r\nX-Verso-Request: 1\r\n",
                self.cookie
            );
            let (code, _, body) = self.raw(&head, &payload.to_string());
            (code, serde_json::from_str(&body).unwrap())
        }
    }

    #[test]
    fn saves_validates_clears_and_echoes_only_a_hint_of_the_deepl_key() {
        let env = Env::new();
        let (code, body) = env.get("/api/translate");
        assert_eq!(code, 200);
        assert_eq!(
            body,
            json!({"provider": "google", "has_key": false, "key_tier": null, "key_hint": null, "restart": false})
        );

        // Save a Free key (with whitespace trimmed) and switch to DeepL.
        let key = "12345678-1234-1234-1234-1234567890ab:fx";
        let (code, body) = env.put("/api/translate", json!({"provider": "deepl", "api_key": format!("  {key}\n")}));
        assert_eq!(code, 200);
        assert_eq!(
            body,
            json!({"provider": "deepl", "has_key": true, "key_tier": "free", "key_hint": "90ab:fx", "restart": false})
        );
        assert!(!body.to_string().contains("12345678"), "GET/PUT must never echo the raw key");
        assert_eq!(env.store.settings().deepl_api_key.as_deref(), Some(key));
        assert_eq!(env.store.settings().translate_provider, TranslateProvider::DeepL);

        // GET reports Pro tier for a Pro key and echoes only its last four
        // characters; a short key echoes none.
        let (code, body) = env.put("/api/translate", json!({"api_key": "pro-key-12345678"}));
        assert_eq!(code, 200);
        assert_eq!(body["key_tier"], "pro");
        let (code, body) = env.get("/api/translate");
        assert_eq!(code, 200);
        assert_eq!(body["key_hint"], "5678");
        assert!(!body.to_string().contains("pro-key"));
        assert_eq!(env.put("/api/translate", json!({"api_key": "short:fx"})).1["key_hint"], ":fx");

        // Rejects control chars / whitespace inside a key.
        assert_eq!(env.put("/api/translate", json!({"api_key": "bad key\r\nX: 1"})).0, 400);

        // Clearing with empty string removes the key cleanly.
        let (code, body) = env.put("/api/translate", json!({"api_key": ""}));
        assert_eq!(code, 200);
        assert_eq!(body["has_key"], false);
        assert_eq!(env.store.settings().deepl_api_key, None);
        assert!(!env.activity.0.lock().unwrap().is_empty());

        // Live-data edits lock writes with 409.
        env.store.note_live_data_edit();
        assert_eq!(env.put("/api/translate", json!({"provider": "google"})).0, 409);
    }
}
