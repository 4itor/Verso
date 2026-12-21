//! The Settings tab's Sync API: read and update progress sync's server address,
//! username and password over Wi-Fi, so readers can paste them from a phone
//! or computer instead of typing them on e-ink. As on the Kindle, only the
//! password's MD5 is saved (kosync's key), and responses never carry it:
//! only whether one is saved. Turning sync on, the server and Readest's
//! account (signed in on the Kindle) stay on the Kindle.

use std::sync::Arc;

use serde_json::{Value, json};

use super::http::{Body, Response};
use super::upload::{ActivitySink, err, read_json, restart_first};
use super::{Activity, SettingChange};
use crate::store::{Settings, Store};
use crate::sync::{AddressError, parse_address, password_key};

const MAX_BODY: usize = 2048;
/// The longest address, username and password, as the Kindle's fields take.
const MAX_ADDRESS: usize = 512;
const MAX_LOGIN: usize = 256;

pub struct ProgressSync {
    store: Store,
    activity: Arc<dyn ActivitySink>,
}

impl ProgressSync {
    pub fn new(store: Store, activity: Arc<dyn ActivitySink>) -> Self {
        Self { store, activity }
    }

    /// `GET /api/sync`
    pub fn get(&self) -> Response {
        Response::json(200, &self.state(&self.store.settings()))
    }

    /// `PUT /api/sync`: each field given replaces the saved one; an empty
    /// address or username clears it.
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
            address: Option<String>,
            username: Option<String>,
            password: Option<String>,
        }
        let update: Update = match read_json(body, MAX_BODY, "Invalid JSON body.") {
            Ok(update) => update,
            Err(response) => return response,
        };
        let l10n = self.store.l10n();
        let address = match update.address.as_deref().map(parse_address) {
            Some(Ok(address)) if address.len() > MAX_ADDRESS => return err(400, &l10n.t("sync-web-address-too-long")),
            Some(Ok(address)) => Some(address),
            Some(Err(why)) => return err(400, &l10n.t(address_error(why))),
            None => None,
        };
        let username = update.username.map(|u| u.trim().to_owned());
        if let Some(username) = &username
            && (username.len() > MAX_LOGIN || username.chars().any(char::is_control))
        {
            return err(400, &l10n.t("sync-web-invalid-username"));
        }
        let key = match update.password.as_deref() {
            Some("") => return err(400, &l10n.t("sync-web-password-empty")),
            Some(p) if p.len() > MAX_LOGIN => return err(400, &l10n.t("sync-web-password-too-long")),
            Some(p) => Some(password_key(p)),
            None => None,
        };
        // A different server must not receive the saved key with the login.
        let saved = self.store.settings().progress_sync;
        if key.is_none() && !saved.key.is_empty() && address.as_deref().is_some_and(|a| a != saved.address) {
            return err(400, &l10n.t("sync-web-address-needs-password"));
        }
        let changed = address.is_some() || username.is_some() || key.is_some();
        let mut updated = None;
        if let Err(e) = self.store.update_settings(|settings| {
            let sync = &mut settings.progress_sync;
            if let Some(address) = address {
                sync.address = address;
            }
            if let Some(username) = username {
                sync.username = username;
            }
            if let Some(key) = key {
                sync.key = key;
            }
            updated = Some(settings.clone());
        }) {
            log::error!("web app: saving progress sync settings: {e:#}");
            return err(500, &l10n.t("web-sync-save-failed"));
        }
        let settings = updated.unwrap();
        // Never the address or the login: reports would have to redact them.
        log::info!("web app: updated the progress sync login");
        if changed {
            self.activity.push(Activity::Setting(SettingChange::SyncLogin));
        }
        Response::json(200, &self.state(&settings))
    }

    fn state(&self, settings: &Settings) -> Value {
        let sync = &settings.progress_sync;
        json!({
            "on": sync.on,
            "preset": sync.preset,
            "address": sync.address,
            "username": sync.username,
            "has_password": !sync.key.is_empty(),
            "readest_signed_in": sync.readest_signed_in(),
            "restart": self.store.live_data_edited(),
        })
    }
}

/// The message the web app shows for a refused address. Not a `web-`
/// message: those go into the page, which must name no `http://`.
fn address_error(why: AddressError) -> &'static str {
    match why {
        AddressError::Spaces => "sync-web-address-spaces",
        AddressError::Scheme => "sync-web-address-scheme",
    }
}

#[cfg(test)]
mod tests {
    use crate::transfer::translate::tests::Env;
    use serde_json::json;

    #[test]
    fn saves_the_login_rejects_bad_addresses_and_never_echoes_the_key() {
        let env = Env::new();
        let (code, body) = env.get("/api/sync");
        assert_eq!(code, 200);
        assert_eq!(
            body,
            json!({"on": false, "preset": "book_orbit", "address": "", "username": "", "has_password": false, "readest_signed_in": false, "restart": false})
        );

        // An address needs its scheme and holds no spaces; nothing is saved.
        for bad in ["sync.example.lan", "http://", "https://a b", "http://x\r\nX: 1"] {
            let (code, body) = env.put("/api/sync", json!({"address": bad, "username": "reader"}));
            assert_eq!(code, 400, "{bad}: {body}");
        }
        assert_eq!(env.store.settings().progress_sync, Default::default());
        assert_eq!(env.put("/api/sync", json!({"password": ""})).0, 400);
        assert_eq!(env.put("/api/sync", json!({"username": "a\nb"})).0, 400);

        let (code, body) = env.put(
            "/api/sync",
            json!({"address": " http://sync.example.lan:3000\n", "username": " reader ", "password": "hunter2"}),
        );
        assert_eq!(code, 200);
        assert_eq!(
            body,
            json!({"on": false, "preset": "book_orbit", "address": "http://sync.example.lan:3000", "username": "reader", "has_password": true, "readest_signed_in": false, "restart": false})
        );
        let sync = env.store.settings().progress_sync;
        assert_eq!(sync.key, "2ab96390c7dbe3439de74d0c9b0b1767", "only the password's MD5 is saved");
        assert!(!sync.on, "turning sync on stays on the Kindle");
        let saved = std::fs::read_to_string(env.dir().join("data/settings.json")).unwrap();
        assert!(!saved.contains("hunter2"), "{saved}");
        for (_, body) in [env.get("/api/sync"), env.put("/api/sync", json!({"username": "reader"}))] {
            let text = body.to_string();
            assert!(!text.contains("hunter2") && !text.contains(&sync.key), "{text}");
        }
        assert!(!env.activity.0.lock().unwrap().is_empty());

        // A new server must not inherit the saved key: an address change
        // without the password is refused and saves nothing; supplying
        // the password accepts it.
        let (code, body) = env.put("/api/sync", json!({"address": "http://other.example.lan:3000"}));
        assert_eq!(code, 400, "{body}");
        assert_eq!(body, json!({"error": "Enter the password again for the new server."}));
        assert_eq!(env.store.settings().progress_sync.address, "http://sync.example.lan:3000");
        // The page always sends the address, so resending the saved one
        // without the password still saves.
        assert_eq!(env.put("/api/sync", json!({"address": "http://sync.example.lan:3000"})).0, 200);
        let (code, body) =
            env.put("/api/sync", json!({"address": "http://other.example.lan:3000", "password": "hunter2"}));
        assert_eq!(code, 200, "{body}");
        assert_eq!(env.store.settings().progress_sync.address, "http://other.example.lan:3000");

        // Live-data edits lock writes with 409.
        env.store.note_live_data_edit();
        assert_eq!(env.put("/api/sync", json!({"username": "other"})).0, 409);
    }

    #[test]
    fn readest_login_is_reported_and_left_alone_by_puts() {
        use crate::sync::{Preset, ReadestLogin};
        let env = Env::new();
        let login = ReadestLogin {
            username: "reader@example.com".into(),
            key: "5f4dcc3b5aa765d61d8327deb882cf99".into(),
            key_id: "12345678-1234-5678-9abc-def012345678".into(),
        };
        env.store
            .update_settings(|s| {
                s.progress_sync.preset = Preset::Readest;
                s.progress_sync.readest = login.clone();
            })
            .unwrap();
        let (code, body) = env.get("/api/sync");
        assert_eq!(code, 200);
        assert_eq!(body["preset"], "readest");
        assert_eq!(body["readest_signed_in"], true);
        assert!(!body.to_string().contains(&login.username), "the account is not echoed");
        assert!(!body.to_string().contains(&login.key_id), "the key id is not echoed");

        let (code, body) = env
            .put("/api/sync", json!({"address": "https://other.example", "username": "other", "password": "hunter2"}));
        assert_eq!(code, 200, "{body}");
        let sync = env.store.settings().progress_sync;
        assert_eq!(sync.readest, login, "the Readest login is left alone");
        assert_eq!(sync.address, "https://other.example");
        assert_eq!(sync.username, "other");
        assert_eq!(sync.key, crate::sync::password_key("hunter2"));
        assert_eq!(body["readest_signed_in"], true);
    }
}
