//! The update check's decisions, without the network: when an automatic
//! check is due, what a verified manifest offers this device, whether an
//! optional module can be installed from it, and the saved result
//! (`state.json`).
//!
//! A module (an optional component) installs only on a device that is up to
//! date with the manifest, because archives exist only for the newest
//! release; installing or removing one keeps the release version.
use crate::{Component, Installed, Manifest, Version};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Where the last check's result lives, relative to the storage root.
pub const STATE_PATH: &str = "verso/update/state.json";
/// The component holding the app itself. Its version is the release version.
pub const APP: &str = "app";
/// Automatic checks run at most this often (seconds, whole hours)…
pub const CHECK_EVERY: u64 = 6 * 60 * 60;
/// …and after a failed one, wait at least this long before trying again.
pub const RETRY_AFTER: u64 = 60 * 60;

/// The last check, as saved in `state.json`. Times are Unix seconds.
/// Older builds read this file after going back, and one that doesn't parse
/// is replaced by the default: add fields, never change an existing one's type.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// The last check that reached the server and got a verified answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<u64>,
    /// The last check that tried the network, whether or not it worked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attempted: Option<u64>,
    /// The last time an automatic check set out to turn Wi-Fi on (Automatic
    /// Wi-Fi), saved before knowing whether a network is in range. Without
    /// it, a check that finds none would turn Wi-Fi on at every wake.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub woke_wifi: Option<u64>,
    /// Why the last attempt failed, as the app's code for it (older files
    /// hold an English sentence). Cleared by a success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The newest release a verified manifest has named. A signed but older
    /// manifest served later (a replay) is refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub newest_seen: Option<Version>,
    /// What the last successful check found to install.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available: Option<Offer>,
    /// Versions the person chose to skip, or that were rolled back.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<Version>,
    /// When the person chose "Later": the notice stays hidden until a check
    /// that succeeds after this time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postponed: Option<u64>,
    /// The optional components of the last verified manifest, in manifest
    /// order. Whether each is installed comes from `installed.json`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<Module>,
}

/// An optional component a verified manifest offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Module {
    pub id: String,
    /// Empty in a `state.json` from before it was saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub description: String,
    /// The archive's size in bytes.
    pub download: u64,
    /// Its files' total size once unpacked.
    pub unpacked: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_app: Option<Version>,
    /// The component's hash: an installed module with another one is out of date.
    pub hash: String,
    /// Its folder, relative to the storage root: fonts change book layouts.
    /// Empty in a `state.json` from before it was saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub install: String,
}

impl Module {
    fn of(c: &Component) -> Self {
        Module {
            id: c.id.clone(),
            name: c.name.clone(),
            description: c.description.clone(),
            download: c.archive.size,
            unpacked: c.files.iter().map(|f| f.size).sum(),
            min_app: c.min_app.clone(),
            hash: c.hash.clone(),
            install: c.install.clone(),
        }
    }

    /// Installs fonts, which crengine registers at start: every book lays
    /// out again once after the module is installed or removed.
    pub fn has_fonts(&self) -> bool {
        self.install == "verso/fonts" || self.install.starts_with("verso/fonts/")
    }
}

/// What Settings → Updates & downloads → Downloads offers for a module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleState {
    /// Installed (at any hash): Remove.
    Installed,
    /// Install.
    Available,
    /// Not installed, and the device isn't up to date with the release that
    /// lists it, or the module needs a newer app: "Update Verso first".
    UpdateFirst,
}

/// An update this device can install.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub version: Version,
    /// `YYYY-MM-DD`.
    pub released: String,
    pub notes: String,
    /// The components to download, in manifest order.
    pub components: Vec<String>,
    /// Their archives' total size in bytes.
    pub download: u64,
    /// Their files' total size once unpacked.
    pub unpacked: u64,
}

/// What a verified manifest means for this device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The release isn't newer than what's installed.
    UpToDate,
    Available(Offer),
}

/// A verified manifest this device won't act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Older than a release seen before: an old manifest served again.
    Stale { offered: Version, seen: Version },
    /// A changed component needs an app newer than the one it would run with.
    NeedsNewerApp { component: String, min_app: Version },
}

/// Why a module can't be installed from a manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModuleRefusal {
    /// The manifest has no optional component by that id.
    Unknown,
    /// It is installed already, at the manifest's hash.
    Installed,
    /// The device isn't up to date with the manifest, or the module needs a
    /// newer app: "Update Verso first".
    UpdateFirst,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Stale { offered, seen } => write!(f, "offered {offered}, older than {seen} seen before"),
            Refusal::NeedsNewerApp { component, min_app } => {
                write!(f, "component {component:?} needs Verso {min_app} or newer")
            }
        }
    }
}

impl std::error::Error for Refusal {}

/// Whether an automatic check should run at `now`: no successful check in
/// the last [`CHECK_EVERY`] and no attempt in the last [`RETRY_AFTER`]. A
/// time in the future (the clock was set back) doesn't count as recent.
pub fn auto_check_due(state: &State, now: u64) -> bool {
    let recent = |time: Option<u64>, within: u64| time.is_some_and(|t| t <= now && now - t < within);
    !recent(state.checked, CHECK_EVERY) && !recent(state.attempted, RETRY_AFTER)
}

/// Decides what a verified `manifest` offers. `installed` is the device's
/// `installed.json` (None when there is none: every required component
/// counts as changed), `app` the running app's version.
pub fn evaluate(
    manifest: &Manifest,
    installed: Option<&Installed>,
    app: &Version,
    newest_seen: Option<&Version>,
) -> Result<Outcome, Refusal> {
    let current = installed.map_or(app, |i| &i.version);
    // First: an old manifest served again must not count as a check that
    // found nothing, which would clear the offer it replays over.
    if let Some(seen) = newest_seen
        && manifest.version < *seen
    {
        return Err(Refusal::Stale { offered: manifest.version.clone(), seen: seen.clone() });
    }
    // Never offer the installed release or an older one: going back is only
    // the launcher's local rollback.
    if manifest.version <= *current {
        return Ok(Outcome::UpToDate);
    }
    let changed = changed(manifest, installed);
    // A release that changes only modules this device doesn't have.
    if changed.is_empty() {
        return Ok(Outcome::UpToDate);
    }
    // Changed components are switched over together, so they run with the
    // new app if it is among them and with the running one otherwise.
    let app_after = if changed.iter().any(|c| c.id == APP) { &manifest.version } else { app };
    if let Some(c) = changed.iter().find(|c| c.min_app.as_ref().is_some_and(|min| min > app_after)) {
        return Err(Refusal::NeedsNewerApp { component: c.id.clone(), min_app: c.min_app.clone().unwrap() });
    }
    Ok(Outcome::Available(Offer {
        version: manifest.version.clone(),
        released: manifest.released.clone(),
        notes: manifest.shown_notes().to_owned(),
        components: changed.iter().map(|c| c.id.clone()).collect(),
        download: changed.iter().map(|c| c.archive.size).sum(),
        unpacked: changed.iter().flat_map(|c| &c.files).map(|f| f.size).sum(),
    }))
}

/// The manifest's components that differ from `installed`: required ones
/// (all of them when nothing is recorded) and installed optional ones.
fn changed<'a>(manifest: &'a Manifest, installed: Option<&Installed>) -> Vec<&'a Component> {
    manifest
        .components
        .iter()
        .filter(|c| match installed.and_then(|i| i.component(&c.id)) {
            Some(had) => had.hash != c.hash,
            // Optional components are updated only once installed.
            None => c.required,
        })
        .collect()
}

/// The module `id` of a verified `manifest`, if it can be installed:
/// no component differs from `installed` and the module's `min_app` is at
/// most `app`, the running app. The release versions don't matter: a
/// release changing only modules this device doesn't have leaves it up to date.
pub fn installable_module<'a>(
    manifest: &'a Manifest,
    installed: Option<&Installed>,
    app: &Version,
    id: &str,
) -> Result<&'a Component, ModuleRefusal> {
    let module = manifest.component(id).filter(|c| !c.required).ok_or(ModuleRefusal::Unknown)?;
    if installed.and_then(|i| i.component(id)).is_some_and(|had| had.hash == module.hash) {
        return Err(ModuleRefusal::Installed);
    }
    if installed.is_none()
        || !changed(manifest, installed).is_empty()
        || module.min_app.as_ref().is_some_and(|m| m > app)
    {
        return Err(ModuleRefusal::UpdateFirst);
    }
    Ok(module)
}

impl State {
    /// Records a verified manifest's outcome at `now`. Skipped versions at
    /// or below `current` (the installed release) are forgotten.
    pub fn record_success(&mut self, manifest: &Manifest, outcome: Outcome, current: &Version, now: u64) {
        self.checked = Some(now);
        self.attempted = Some(now);
        self.error = None;
        if self.newest_seen.as_ref().is_none_or(|seen| manifest.version > *seen) {
            self.newest_seen = Some(manifest.version.clone());
        }
        self.set_modules(manifest);
        self.available = match outcome {
            Outcome::UpToDate => None,
            Outcome::Available(offer) => Some(offer),
        };
        self.skipped.retain(|v| v > current);
    }

    /// Sets `modules` from a verified manifest, and nothing else: no check
    /// time, no newest release, no offer.
    pub fn set_modules(&mut self, manifest: &Manifest) {
        self.modules = manifest.components.iter().filter(|c| !c.required).map(Module::of).collect();
    }

    /// Records a check that tried the network and failed. The previous
    /// offer stays: it was verified, and a flaky network doesn't undo it.
    pub fn record_failure(&mut self, error: String, now: u64) {
        self.attempted = Some(now);
        self.error = Some(error);
    }

    /// Hides `version`'s notice until a newer version appears.
    pub fn skip(&mut self, version: &Version) {
        if !self.skipped.contains(version) {
            self.skipped.push(version.clone());
        }
    }

    pub fn is_skipped(&self, version: &Version) -> bool {
        self.skipped.contains(version)
    }

    /// "Later": hides the notice until the next successful check.
    pub fn postpone(&mut self, now: u64) {
        self.postponed = Some(now);
    }

    /// "Later" was chosen after the last successful check.
    pub fn is_postponed(&self) -> bool {
        self.postponed.is_some_and(|later| self.checked.is_none_or(|checked| checked <= later))
    }

    /// An update newer than `current`, whether or not its notice is hidden
    /// (Settings shows a dot until it is installed).
    pub fn update(&self, current: &Version) -> Option<&Offer> {
        self.available.as_ref().filter(|o| o.version > *current)
    }

    /// The update to tell the person about: the offer, unless it was
    /// skipped, postponed until the next check, or is no longer newer than
    /// `current` (it was installed since).
    pub fn notice(&self, current: &Version) -> Option<&Offer> {
        self.update(current).filter(|o| !self.is_skipped(&o.version) && !self.is_postponed())
    }

    /// Each module of the last verified manifest and what can be done with
    /// it, from `installed` (`installed.json`) and `app`, the running app.
    /// The state's view of [`installable_module`]: up to date means an
    /// `installed.json`, no update offered and every installed module at
    /// the listed hash. The download checks again against a fresh manifest.
    pub fn module_states(&self, installed: Option<&Installed>, app: &Version) -> Vec<(&Module, ModuleState)> {
        let had = |m: &Module| installed.and_then(|i| i.component(&m.id));
        let up_to_date = installed.is_some_and(|i| self.update(&i.version).is_none())
            && self.modules.iter().all(|m| had(m).is_none_or(|c| c.hash == m.hash));
        self.modules
            .iter()
            .map(|m| {
                let state = if had(m).is_some() {
                    ModuleState::Installed
                } else if up_to_date && m.min_app.as_ref().is_none_or(|min| min <= app) {
                    ModuleState::Available
                } else {
                    ModuleState::UpdateFirst
                };
                (m, state)
            })
            .collect()
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Archive, Component, FORMAT, FileEntry, InstalledComponent, MODE_EXEC, MODE_FILE, component_hash, sha256_hex,
    };

    fn v(s: &str) -> Version {
        s.parse().unwrap()
    }

    fn component(id: &str, install: &str, content: &[u8], size: u64) -> Component {
        let files = vec![FileEntry {
            path: format!("{id}.bin"),
            size: content.len() as u64 * 1000,
            sha256: sha256_hex(content),
            mode: if id == APP { MODE_EXEC } else { MODE_FILE },
        }];
        Component {
            id: id.into(),
            hash: component_hash(install, &files),
            required: true,
            min_app: None,
            install: install.into(),
            name: String::new(),
            description: String::new(),
            archive: Archive { url: format!("{id}.tar.gz"), size, sha256: sha256_hex(id.as_bytes()) },
            files,
        }
    }

    /// A release whose components have content `<id><tag>`.
    fn release(version: &str, tags: &[(&str, &str)]) -> Manifest {
        let components = tags
            .iter()
            .enumerate()
            .map(|(i, (id, tag))| component(id, "verso", format!("{id}{tag}").as_bytes(), 100 * (i as u64 + 1)))
            .collect();
        let m = Manifest {
            format: FORMAT,
            version: v(version),
            released: "2026-12-01".into(),
            notes: format!("Verso {version}"),
            details: String::new(),
            components,
        };
        m.validate().unwrap();
        m
    }

    fn installed_from(m: &Manifest) -> Installed {
        let ids: Vec<&str> = m.components.iter().map(|c| c.id.as_str()).collect();
        Installed::from_manifest(m, &ids, false)
    }

    fn offer(outcome: Result<Outcome, Refusal>) -> Offer {
        match outcome {
            Ok(Outcome::Available(offer)) => offer,
            other => panic!("expected an offer, got {other:?}"),
        }
    }

    const EVERY: u64 = CHECK_EVERY;
    const HOUR: u64 = RETRY_AFTER;

    #[test]
    fn schedules_checks_and_retries_failures_after_an_hour() {
        let now = 1_800_000_000;
        assert!(auto_check_due(&State::default(), now), "never checked");
        let ok = |checked: u64| State { checked: Some(checked), attempted: Some(checked), ..State::default() };
        assert!(!auto_check_due(&ok(now), now));
        assert!(!auto_check_due(&ok(now - EVERY + 1), now));
        assert!(auto_check_due(&ok(now - EVERY), now));
        // A failure after an old success: retry after an hour, not a whole interval.
        let failed = |at: u64| State { attempted: Some(at), error: Some("x".into()), ..ok(now - 2 * EVERY) };
        assert!(!auto_check_due(&failed(now - HOUR + 1), now));
        assert!(auto_check_due(&failed(now - HOUR), now));
        // Times in the future: the clock went back, so check.
        assert!(auto_check_due(&ok(now + 10), now));
        assert!(auto_check_due(&State { attempted: Some(now + 10), ..ok(now + 10) }, now));
    }

    #[test]
    fn offers_only_changed_components() {
        let old = release("0.2.0", &[("app", "1"), ("fonts", "1"), ("wordforms-ru", "1")]);
        let new = release("0.3.0", &[("app", "2"), ("fonts", "1"), ("wordforms-ru", "2"), ("scriptlet", "1")]);
        let installed = installed_from(&old);
        // Existing installed.json without a newly added required component
        // (`scriptlet`) is offered it alongside changed components.
        let o = offer(evaluate(&new, Some(&installed), &v("0.2.0"), None));
        assert_eq!(o.version, v("0.3.0"));
        assert_eq!(o.components, ["app", "wordforms-ru", "scriptlet"]);
        assert_eq!(o.download, 100 + 300 + 400);
        assert_eq!(o.unpacked, 4000 + 13000 + 10000);
        assert_eq!(o.notes, "Verso 0.3.0");
        // The full notes, when the manifest has them, are what's shown.
        let detailed = Manifest { details: "## Reading\n- Faster".into(), ..new.clone() };
        assert_eq!(offer(evaluate(&detailed, Some(&installed), &v("0.2.0"), None)).notes, detailed.details);
        // No installed.json: every required component.
        let o = offer(evaluate(&new, None, &v("0.2.0"), None));
        assert_eq!(o.components, ["app", "fonts", "wordforms-ru", "scriptlet"]);
    }

    #[test]
    fn optional_components_update_only_when_installed() {
        let old = release("0.2.0", &[("app", "1"), ("wordforms-de", "1")]);
        let mut new = release("0.3.0", &[("app", "2"), ("wordforms-de", "2")]);
        new.components[1].required = false;
        let without = Installed::from_manifest(&old, &["app"], false);
        assert_eq!(offer(evaluate(&new, Some(&without), &v("0.2.0"), None)).components, ["app"]);
        let with = installed_from(&old);
        assert_eq!(offer(evaluate(&new, Some(&with), &v("0.2.0"), None)).components, ["app", "wordforms-de"]);
    }

    #[test]
    fn modules_install_only_on_a_device_up_to_date_with_the_release() {
        let module =
            |m: &mut Manifest, id: &str| m.components.iter_mut().find(|c| c.id == id).unwrap().required = false;
        let old = release("0.2.0", &[("app", "1"), ("wordforms-ru", "1"), ("fonts-serif", "1")]);
        let installed = Installed::from_manifest(&old, &["app", "wordforms-ru"], false);
        // A release changing only a module this device doesn't have is no
        // update, and its module can be installed.
        let mut modules_only = release("0.2.1", &[("app", "1"), ("wordforms-ru", "1"), ("fonts-serif", "2")]);
        module(&mut modules_only, "wordforms-ru");
        module(&mut modules_only, "fonts-serif");
        assert_eq!(evaluate(&modules_only, Some(&installed), &v("0.2.0"), None), Ok(Outcome::UpToDate));
        let ok = |m: &Manifest, i: Option<&Installed>, id: &str| {
            installable_module(m, i, &v("0.2.0"), id).map(|c| c.id.clone())
        };
        assert_eq!(ok(&modules_only, Some(&installed), "fonts-serif"), Ok("fonts-serif".into()));
        assert_eq!(ok(&modules_only, Some(&installed), "wordforms-ru"), Err(ModuleRefusal::Installed));
        assert_eq!(ok(&modules_only, Some(&installed), "app"), Err(ModuleRefusal::Unknown), "required");
        assert_eq!(ok(&modules_only, Some(&installed), "nope"), Err(ModuleRefusal::Unknown));
        assert_eq!(ok(&modules_only, None, "fonts-serif"), Err(ModuleRefusal::UpdateFirst), "nothing recorded");
        // Update first: a required component differs…
        let mut new_app = release("0.3.0", &[("app", "2"), ("wordforms-ru", "1"), ("fonts-serif", "2")]);
        module(&mut new_app, "wordforms-ru");
        module(&mut new_app, "fonts-serif");
        assert_eq!(ok(&new_app, Some(&installed), "fonts-serif"), Err(ModuleRefusal::UpdateFirst));
        // …or an installed module does…
        let mut new_data = release("0.3.0", &[("app", "1"), ("wordforms-ru", "2"), ("fonts-serif", "2")]);
        module(&mut new_data, "wordforms-ru");
        module(&mut new_data, "fonts-serif");
        assert_eq!(ok(&new_data, Some(&installed), "fonts-serif"), Err(ModuleRefusal::UpdateFirst));
        // …or the module needs a newer app than the running one.
        let mut newer = modules_only.clone();
        newer.components[2].min_app = Some(v("0.2.1"));
        assert_eq!(ok(&newer, Some(&installed), "fonts-serif"), Err(ModuleRefusal::UpdateFirst));
        newer.components[2].min_app = Some(v("0.2.0"));
        assert!(ok(&newer, Some(&installed), "fonts-serif").is_ok());
    }

    #[test]
    fn refuses_downgrades_and_replays() {
        let m = |version: &str| release(version, &[("app", version)]);
        let installed = installed_from(&m("0.3.0"));
        // The installed release, or an older one, is never offered.
        for version in ["0.3.0", "0.2.9", "0.3.0-rc.1", "0.1.0"] {
            assert_eq!(evaluate(&m(version), Some(&installed), &v("0.3.0"), None), Ok(Outcome::UpToDate), "{version}");
        }
        // Without installed.json the running app's version counts.
        assert_eq!(evaluate(&m("0.3.0"), None, &v("0.3.0"), None), Ok(Outcome::UpToDate));
        // Newer than installed, but older than a release seen before.
        assert_eq!(
            evaluate(&m("0.3.1"), Some(&installed), &v("0.3.0"), Some(&v("0.3.2"))),
            Err(Refusal::Stale { offered: v("0.3.1"), seen: v("0.3.2") })
        );
        // Older than both: refused, so it can't clear an offer of 0.3.2.
        assert_eq!(
            evaluate(&m("0.2.9"), Some(&installed), &v("0.3.0"), Some(&v("0.3.2"))),
            Err(Refusal::Stale { offered: v("0.2.9"), seen: v("0.3.2") })
        );
        // The release seen before, served again, is still offered.
        assert_eq!(offer(evaluate(&m("0.3.2"), Some(&installed), &v("0.3.0"), Some(&v("0.3.2")))).version, v("0.3.2"));
    }

    #[test]
    fn minimum_app_version() {
        let old = release("0.2.0", &[("app", "1"), ("wordforms-ru", "1")]);
        let installed = installed_from(&old);
        // Data that needs the new app, shipped with it: fine.
        let mut new = release("0.3.0", &[("app", "2"), ("wordforms-ru", "2")]);
        new.components[1].min_app = Some(v("0.3.0"));
        assert_eq!(offer(evaluate(&new, Some(&installed), &v("0.2.0"), None)).components, ["app", "wordforms-ru"]);
        // Data that needs an app newer than the one it would run with.
        let mut data_only = release("0.3.0", &[("app", "1"), ("wordforms-ru", "2")]);
        data_only.components[1].min_app = Some(v("0.3.0"));
        assert_eq!(
            evaluate(&data_only, Some(&installed), &v("0.2.0"), None),
            Err(Refusal::NeedsNewerApp { component: "wordforms-ru".into(), min_app: v("0.3.0") })
        );
        // The same data-only release is fine for an app already new enough.
        data_only.components[1].min_app = Some(v("0.2.0"));
        assert_eq!(offer(evaluate(&data_only, Some(&installed), &v("0.2.0"), None)).components, ["wordforms-ru"]);
        // A release whose own app claims to need a newer one is broken.
        let mut broken = release("0.3.0", &[("app", "2")]);
        broken.components[0].min_app = Some(v("0.4.0"));
        assert!(matches!(evaluate(&broken, Some(&installed), &v("0.2.0"), None), Err(Refusal::NeedsNewerApp { .. })));
    }

    #[test]
    fn skipped_versions_hide_the_notice_until_a_newer_one() {
        let installed = v("0.2.0");
        let m = |version: &str| release(version, &[("app", version)]);
        let mut state = State::default();
        let check = |state: &mut State, version: &str| {
            let manifest = m(version);
            let outcome = evaluate(&manifest, None, &installed, state.newest_seen.as_ref()).unwrap();
            state.record_success(&manifest, outcome, &installed, 1000);
        };
        check(&mut state, "0.3.0");
        assert_eq!(state.notice(&installed).unwrap().version, v("0.3.0"));
        state.skip(&v("0.3.0"));
        state.skip(&v("0.3.0"));
        assert_eq!(state.skipped, [v("0.3.0")]);
        assert!(state.notice(&installed).is_none());
        check(&mut state, "0.3.0");
        assert!(state.notice(&installed).is_none(), "still skipped after another check");
        check(&mut state, "0.3.1");
        assert_eq!(state.notice(&installed).unwrap().version, v("0.3.1"));
        // Once a newer release is installed, old skips are forgotten.
        let manifest = m("0.3.1");
        state.record_success(&manifest, Outcome::UpToDate, &v("0.3.1"), 2000);
        assert!(state.skipped.is_empty());
        assert!(state.notice(&v("0.3.1")).is_none());
    }

    #[test]
    fn later_hides_the_notice_until_the_next_successful_check() {
        let installed = v("0.2.0");
        let manifest = release("0.3.0", &[("app", "2")]);
        let mut state = State::default();
        let check = |state: &mut State, now: u64| {
            let outcome = evaluate(&manifest, None, &installed, state.newest_seen.as_ref()).unwrap();
            state.record_success(&manifest, outcome, &installed, now);
        };
        check(&mut state, 1000);
        state.postpone(1500);
        assert!(state.notice(&installed).is_none());
        assert_eq!(state.update(&installed).unwrap().version, v("0.3.0"), "the Settings dot stays");
        // A failed check doesn't bring it back; a successful one does.
        state.record_failure("x".into(), 2000);
        assert!(state.notice(&installed).is_none());
        check(&mut state, 3000);
        assert_eq!(state.notice(&installed).unwrap().version, v("0.3.0"));
        // Skipped stays hidden, Later or not; installed means no dot.
        state.skip(&v("0.3.0"));
        assert!(state.notice(&installed).is_none());
        assert!(state.update(&v("0.3.0")).is_none());
        let json = serde_json::to_vec(&state).unwrap();
        assert_eq!(State::parse(&json).unwrap(), state);
    }

    #[test]
    fn failures_keep_the_last_offer_and_successes_clear_errors() {
        let installed = v("0.2.0");
        let manifest = release("0.3.0", &[("app", "2")]);
        let mut state = State::default();
        let outcome = evaluate(&manifest, None, &installed, None).unwrap();
        state.record_success(&manifest, outcome, &installed, 1000);
        state.record_failure("Couldn't reach the update server.".into(), 5000);
        assert_eq!((state.checked, state.attempted), (Some(1000), Some(5000)));
        assert!(state.error.is_some());
        assert_eq!(state.notice(&installed).unwrap().version, v("0.3.0"));
        // Installed since: no notice even before the next check.
        assert!(state.notice(&v("0.3.0")).is_none());
        state.record_success(&manifest, Outcome::UpToDate, &v("0.3.0"), 9000);
        assert_eq!(state.error, None);
        assert_eq!(state.newest_seen, Some(v("0.3.0")));
    }

    #[test]
    fn state_round_trips_and_tolerates_old_or_partial_files() {
        let mut state = State { checked: Some(1), attempted: Some(2), error: Some("x".into()), ..State::default() };
        state.skip(&v("0.3.0"));
        let json = serde_json::to_vec(&state).unwrap();
        assert_eq!(State::parse(&json).unwrap(), state);
        assert_eq!(State::parse(b"{}").unwrap(), State::default());
        // A check fills the module list from the manifest's optional components.
        let mut m = release("0.3.0", &[("app", "2"), ("fonts-serif", "1")]);
        m.components[1].required = false;
        m.components[1].name = "Serif fonts".into();
        m.components[1].description = "Charis".into();
        m.components[1].min_app = Some(v("0.3.0"));
        state.record_success(&m, Outcome::UpToDate, &v("0.3.0"), 10);
        let modules = &state.modules;
        assert_eq!(modules.len(), 1);
        assert_eq!(
            (modules[0].id.as_str(), modules[0].name.as_str(), modules[0].description.as_str()),
            ("fonts-serif", "Serif fonts", "Charis")
        );
        assert_eq!((modules[0].download, modules[0].unpacked), (200, 12000));
        assert_eq!((&modules[0].min_app, &modules[0].hash), (&Some(v("0.3.0")), &m.components[1].hash));
        assert_eq!(modules[0].install, "verso");
        assert_eq!(State::parse(&serde_json::to_vec(&state).unwrap()).unwrap(), state);
        // A state.json from before modules: an empty list.
        let old = br#"{"checked":5,"attempted":5,"newest_seen":"0.2.0","skipped":["0.1.0"]}"#;
        assert!(State::parse(old).unwrap().modules.is_empty());
        assert_eq!(State::parse(br#"{"checked":5,"future":true}"#).unwrap().checked, Some(5));
        assert!(State::parse(b"{broken").is_err());
    }

    #[test]
    fn module_rows_follow_the_module_list_and_installed_json() {
        use ModuleState::{Available, UpdateFirst};
        let mut m = release("0.3.0", &[("app", "1"), ("wordforms-ru", "1"), ("fonts-serif", "1"), ("fonts-new", "1")]);
        for c in &mut m.components[1..] {
            c.required = false;
        }
        m.components[3].min_app = Some(v("0.4.0"));
        let mut state = State::default();
        state.record_success(&m, Outcome::UpToDate, &v("0.3.0"), 10);
        let rows = |state: &State, installed: Option<&Installed>| -> Vec<(String, ModuleState)> {
            state.module_states(installed, &v("0.3.0")).into_iter().map(|(m, s)| (m.id.clone(), s)).collect()
        };
        let row = |id: &str, s| (id.to_owned(), s);
        let installed = Installed::from_manifest(&m, &["app", "wordforms-ru"], false);
        // Up to date: installed ones are removable, the rest installable
        // unless they need a newer app.
        assert_eq!(
            rows(&state, Some(&installed)),
            [row("wordforms-ru", ModuleState::Installed), row("fonts-serif", Available), row("fonts-new", UpdateFirst)]
        );
        // No installed.json: nothing can be installed.
        assert_eq!(rows(&state, None)[1], row("fonts-serif", UpdateFirst));
        // An installed module out of date, or an update offered: update first,
        // and installed ones can still be removed.
        let mut old = installed.clone();
        old.components[1].hash = "old".into();
        assert_eq!(
            rows(&state, Some(&old))[..2],
            [row("wordforms-ru", ModuleState::Installed), row("fonts-serif", UpdateFirst)]
        );
        let mut behind = installed.clone();
        behind.version = v("0.2.0");
        behind.components[0].hash = "old".into();
        let mut offered = state.clone();
        offered.record_success(&m, evaluate(&m, Some(&behind), &v("0.2.0"), None).unwrap(), &v("0.2.0"), 20);
        assert_eq!(rows(&offered, Some(&behind))[1], row("fonts-serif", UpdateFirst));
        // No check yet: no rows.
        assert!(rows(&State::default(), Some(&installed)).is_empty());
    }

    // --- Tear PBT: auto_check_due, evaluate, State transitions ---

    /// Tear prelude, brought in inside the module so the plain tests above
    /// keep their `use super::*` shape.
    use tear_pbt::prelude::*;

    /// `now`, biased to land near the two windows so boundaries collide.
    fn due_now_gen() -> Gen<u64> {
        r#gen::frequency([
            (2, r#gen::u64_range(0..=10u64)),
            (
                2,
                r#gen::constant_from([
                    CHECK_EVERY - 1,
                    CHECK_EVERY,
                    CHECK_EVERY + 1,
                    RETRY_AFTER - 1,
                    RETRY_AFTER,
                    RETRY_AFTER + 1,
                ]),
            ),
            (1, r#gen::u64_range(0..=40_000u64)),
        ])
    }

    /// A timestamp near `now`: some exact boundary neighborhood, some small
    /// span, some absolute small values (which are often in the future).
    fn due_time_gen(now: u64) -> Gen<Option<u64>> {
        let base = now;
        let near = r#gen::constant_from([0i64, 1, -1, 2, -2]).map(move |d| {
            let t = base as i64 + d;
            if t < 0 { 0 } else { t as u64 }
        });
        let window_edge = r#gen::tuple((r#gen::constant_from([CHECK_EVERY, RETRY_AFTER]), r#gen::i32_range(-2..=2)))
            .map(move |(w, d)| {
                let t = base as i64 - w as i64 + d as i64;
                if t < 0 { 0 } else { t as u64 }
            });
        let small_span = r#gen::u64_range(0..=40_000u64);
        let inner = r#gen::frequency([(3, near), (3, window_edge), (2, small_span), (1, r#gen::constant(0u64))]);
        r#gen::frequency([(3, inner.map(Some)), (1, r#gen::constant(None))])
    }

    // Due exactly when neither timestamp is recent: nothing counts as recent
    // if it is absent, in the future, or at least its window old
    // (CHECK_EVERY for a success, RETRY_AFTER for an attempt). Boundary:
    // age == window means due again.
    #[tear_pbt::test]
    fn auto_check_due_matches_its_windows() {
        let cases = due_now_gen().flat_map(|now| {
            let checked = due_time_gen(now);
            let attempted = due_time_gen(now);
            r#gen::tuple((checked, attempted, r#gen::constant(now)))
                .map(|(checked, attempted, now)| (checked, attempted, now))
        });
        property(cases, |cx, (checked, attempted, now)| {
            let state = State { checked, attempted, ..State::default() };
            let recent_checked = checked.is_some_and(|t| t <= now && now - t < CHECK_EVERY);
            let recent_attempted = attempted.is_some_and(|t| t <= now && now - t < RETRY_AFTER);
            let expected = !recent_checked && !recent_attempted;
            if recent_checked {
                cx.collect("checked-recent");
            }
            if recent_attempted {
                cx.collect("attempted-recent");
            }
            if expected {
                cx.collect("due");
            }
            prop_assert_eq!(
                auto_check_due(&state, now),
                expected,
                "checked={checked:?} attempted={attempted:?} now={now}"
            );
            // A check that just succeeded (checked == attempted == now) is
            // never due at the same instant.
            if checked == Some(now) {
                prop_assert!(!auto_check_due(&state, now));
            }
            // Symmetry sanity: with both absent, always due.
            prop_assert!(auto_check_due(&State::default(), now));
        })
        .check();
    }

    /// A component for the evaluate oracle: id from a small pool, hash from a
    /// small pool (so installed-vs-manifest collisions are common), one file
    /// whose size drives the unpacked sum.
    fn oracle_component_gen() -> Gen<Component> {
        let id = r#gen::constant_from(["app", "fonts", "wordforms-ru", "scriptlet"]);
        let hash = r#gen::constant_from(["h0", "h1"]);
        let required = r#gen::bool();
        let min_app = r#gen::option(r#gen::constant_from([v("0.2.0"), v("0.3.0"), v("0.4.0")]));
        let archive_size = r#gen::u64_range(0..=3u64);
        let file_size = r#gen::u64_range(0..=5u64);
        r#gen::tuple((id, hash, required, min_app, archive_size, file_size)).map(
            |(id, hash, required, min_app, archive_size, file_size)| Component {
                id: id.to_string(),
                hash: hash.to_string(),
                required,
                min_app,
                install: "verso".to_string(),
                name: String::new(),
                description: String::new(),
                archive: Archive { url: "x.tar.gz".to_string(), size: archive_size, sha256: "0".repeat(64) },
                files: vec![FileEntry {
                    path: format!("{id}.bin"),
                    size: file_size,
                    sha256: sha256_hex(id.as_bytes()),
                    mode: MODE_FILE,
                }],
            },
        )
    }

    /// A manifest with unique ids, plus the installed record, the app version
    /// and the newest-seen version drawn from a small pool.
    fn evaluate_case_gen() -> Gen<(Manifest, Option<Installed>, Version, Option<Version>)> {
        let comps = r#gen::unique_vec_by(oracle_component_gen(), 1..=3usize, |c| c.id.clone());
        let manifest_version = r#gen::constant_from([v("0.2.0"), v("0.3.0"), v("0.4.0")]);
        let app = r#gen::constant_from([v("0.2.0"), v("0.3.0")]);
        let installed_version = r#gen::constant_from([v("0.2.0"), v("0.3.0"), v("0.4.0")]);
        let has_installed = r#gen::bool();
        let seen = r#gen::option(r#gen::constant_from([v("0.2.0"), v("0.3.0"), v("0.4.0"), v("0.5.0")]));
        let details = r#gen::constant_from(["", "Some details"]);
        r#gen::tuple((comps, manifest_version, app, installed_version, has_installed, seen, details)).map(
            |(comps, manifest_version, app, installed_version, has_installed, seen, details)| {
                let manifest = Manifest {
                    format: FORMAT,
                    version: manifest_version.clone(),
                    released: "2026-12-01".to_string(),
                    notes: "notes".to_string(),
                    details: details.to_string(),
                    components: comps.clone(),
                };
                let installed = if has_installed {
                    // Record the same ids with hashes that collide with the
                    // manifest's often (both pools are {h0, h1}).
                    let components = comps
                        .iter()
                        .map(|c| InstalledComponent {
                            id: c.id.clone(),
                            hash: c.hash.clone(),
                            install: c.install.clone(),
                            files: c.files.iter().map(|f| f.path.clone()).collect(),
                        })
                        .collect();
                    Some(Installed { format: FORMAT, version: installed_version, dev: false, components })
                } else {
                    None
                };
                (manifest, installed, app, seen)
            },
        )
    }

    // evaluate's decision order, restated as an oracle: Stale first, then
    // UpToDate for a manifest not newer than current, then the changed set
    // (required-or-installed, hash differs) in manifest order, then
    // NeedsNewerApp for the first changed component past app_after.
    #[tear_pbt::test]
    fn evaluate_matches_its_decision_order() {
        property(evaluate_case_gen(), |cx, (manifest, installed, app, seen)| {
            let result = evaluate(&manifest, installed.as_ref(), &app, seen.as_ref());
            let current = installed.as_ref().map_or(&app, |i| &i.version);

            // Oracle, mirroring the documented decision order.
            let expected: Result<Outcome, Refusal> = if let Some(seen) = &seen {
                if manifest.version < *seen {
                    Err(Refusal::Stale { offered: manifest.version.clone(), seen: seen.clone() })
                } else if manifest.version <= *current {
                    Ok(Outcome::UpToDate)
                } else {
                    evaluate_oracle_rest(&manifest, installed.as_ref(), &app)
                }
            } else if manifest.version <= *current {
                Ok(Outcome::UpToDate)
            } else {
                evaluate_oracle_rest(&manifest, installed.as_ref(), &app)
            };

            match (&result, &expected) {
                (Ok(Outcome::Available(o)), Ok(Outcome::Available(e))) => {
                    cx.collect("available");
                    prop_assert_eq!(&o.version, &e.version);
                    prop_assert_eq!(&o.released, &e.released);
                    prop_assert_eq!(&o.notes, &e.notes);
                    prop_assert_eq!(&o.components, &e.components);
                    prop_assert_eq!(o.download, e.download);
                    prop_assert_eq!(o.unpacked, e.unpacked);
                    // Offer hygiene: a newer version, listed components.
                    prop_assert!(o.version > *current);
                    prop_assert!(!o.components.is_empty());
                }
                (Ok(Outcome::UpToDate), Ok(Outcome::UpToDate)) => cx.collect("uptodate"),
                (Err(r), Err(e)) => {
                    cx.collect("refused");
                    prop_assert_eq!(r, e);
                }
                _ => prop_assert!(false, "evaluate {result:?} != oracle {expected:?}"),
            }

            // Stale is checked first: whenever the manifest is older than
            // seen, the answer is Stale whatever else holds.
            if let Some(seen) = &seen
                && manifest.version < *seen
            {
                cx.collect("stale-first");
                prop_assert!(matches!(result, Err(Refusal::Stale { .. })));
            }

            // Fixed point: a device already at this manifest (installed from
            // it, all ids) sees UpToDate, for any app/seen that does not make
            // the manifest itself stale.
            let all_ids: Vec<&str> = manifest.components.iter().map(|c| c.id.as_str()).collect();
            let from_manifest = Installed::from_manifest(&manifest, &all_ids, false);
            let fixed = evaluate(&manifest, Some(&from_manifest), &app, seen.as_ref());
            if seen.as_ref().is_none_or(|s| manifest.version >= *s) {
                prop_assert_eq!(fixed, Ok(Outcome::UpToDate), "installed-from-manifest must be up to date");
            }
        })
        .check();
    }

    /// The part of the oracle after the Stale and not-newer guards: changed
    /// set, NeedsNewerApp against app_after, then the offer.
    fn evaluate_oracle_rest(
        manifest: &Manifest,
        installed: Option<&Installed>,
        app: &Version,
    ) -> Result<Outcome, Refusal> {
        let changed: Vec<&Component> = manifest
            .components
            .iter()
            .filter(|c| match installed.and_then(|i| i.component(&c.id)) {
                Some(had) => had.hash != c.hash,
                None => c.required,
            })
            .collect();
        if changed.is_empty() {
            return Ok(Outcome::UpToDate);
        }
        let app_after = if changed.iter().any(|c| c.id == APP) { &manifest.version } else { app };
        if let Some(c) = changed.iter().find(|c| c.min_app.as_ref().is_some_and(|min| min > app_after)) {
            return Err(Refusal::NeedsNewerApp { component: c.id.clone(), min_app: c.min_app.clone().unwrap() });
        }
        Ok(Outcome::Available(Offer {
            version: manifest.version.clone(),
            released: manifest.released.clone(),
            notes: manifest.shown_notes().to_owned(),
            components: changed.iter().map(|c| c.id.clone()).collect(),
            download: changed.iter().map(|c| c.archive.size).sum(),
            unpacked: changed.iter().flat_map(|c| &c.files).map(|f| f.size).sum(),
        }))
    }

    /// One generated operation on a `State`.
    #[derive(Debug, Clone)]
    enum StateOp {
        Success { version: Version, now: u64 },
        Failure { now: u64 },
        Skip(Version),
        Postpone(u64),
    }

    fn state_op_gen() -> Gen<StateOp> {
        let version = r#gen::constant_from([v("0.2.0"), v("0.3.0"), v("0.4.0")]);
        let now = r#gen::u64_range(0..=5u64);
        r#gen::one_of([
            r#gen::tuple((version.clone(), now.clone())).map(|(version, now)| StateOp::Success { version, now }),
            now.clone().map(|now| StateOp::Failure { now }),
            version.map(StateOp::Skip),
            now.map(StateOp::Postpone),
        ])
    }

    /// A manifest at `version` with an optional component, for record_success.
    fn state_manifest(version: &Version) -> Manifest {
        let mut m = release(&version.to_string(), &[("app", "x"), ("wordforms-ru", "y")]);
        m.components[1].required = false;
        m
    }

    // State transitions over generated op sequences: success stamps
    // checked == attempted == now and clears the error; failure touches only
    // attempted/error; newest_seen never decreases; skip is idempotent;
    // is_postponed means postponed at/after the last success; notice implies
    // update, not skipped, not postponed, and a newer version. Plus the
    // serde round-trip preserves the state.
    #[tear_pbt::test]
    fn state_transitions_keep_their_invariants() {
        let ops = r#gen::vec(state_op_gen(), 0..=6usize);
        let current = r#gen::constant_from([v("0.2.0"), v("0.3.0"), v("0.4.0")]);
        let cases = r#gen::tuple((ops, current));
        property(cases, |cx, (ops, current)| {
            let mut state = State::default();
            let mut prev_newest: Option<Version> = None;
            for op in &ops {
                let before = state.clone();
                match op {
                    StateOp::Success { version, now } => {
                        let manifest = state_manifest(version);
                        let outcome = if *version > current {
                            Outcome::Available(Offer {
                                version: version.clone(),
                                released: "2026-12-01".to_string(),
                                notes: "n".to_string(),
                                components: vec!["app".to_string()],
                                download: 1,
                                unpacked: 2,
                            })
                        } else {
                            Outcome::UpToDate
                        };
                        state.record_success(&manifest, outcome, &current, *now);
                        cx.collect("success");
                        prop_assert_eq!(state.checked, Some(*now));
                        prop_assert_eq!(state.attempted, Some(*now));
                        prop_assert_eq!(state.error, None);
                        let expected_newest = if before.newest_seen.as_ref().is_none_or(|s| version > s) {
                            Some(version.clone())
                        } else {
                            before.newest_seen.clone()
                        };
                        prop_assert_eq!(state.newest_seen, expected_newest);
                    }
                    StateOp::Failure { now } => {
                        cx.collect("failure");
                        state.record_failure("boom".to_string(), *now);
                        prop_assert_eq!(state.attempted, Some(*now));
                        prop_assert_eq!(state.error.as_deref(), Some("boom"));
                        prop_assert_eq!(state.checked, before.checked);
                        prop_assert_eq!(state.available, before.available);
                        prop_assert_eq!(state.newest_seen, before.newest_seen);
                        prop_assert_eq!(state.skipped, before.skipped);
                        prop_assert_eq!(state.postponed, before.postponed);
                        prop_assert_eq!(state.modules, before.modules);
                        prop_assert_eq!(state.woke_wifi, before.woke_wifi);
                    }
                    StateOp::Skip(version) => {
                        cx.collect("skip");
                        state.skip(version);
                        prop_assert!(state.is_skipped(version));
                        prop_assert_eq!(
                            state.skipped.iter().filter(|v| *v == version).count(),
                            1,
                            "skip is idempotent"
                        );
                        let after_first = state.clone();
                        state.skip(version);
                        prop_assert_eq!(state, after_first, "second skip changes nothing");
                    }
                    StateOp::Postpone(now) => {
                        cx.collect("postpone");
                        state.postpone(*now);
                        prop_assert_eq!(state.postponed, Some(*now));
                    }
                }
                // newest_seen is monotone non-decreasing.
                if let (Some(new_newest), Some(prev)) = (&state.newest_seen, &prev_newest) {
                    prop_assert!(new_newest >= prev, "newest_seen decreased {prev} -> {new_newest}");
                }
                prev_newest = state.newest_seen.clone();
                // is_postponed ⇔ postponed at/after the last successful check
                // (or no successful check yet).
                let expected_postponed =
                    state.postponed.is_some_and(|later| state.checked.is_none_or(|checked| checked <= later));
                prop_assert_eq!(state.is_postponed(), expected_postponed);
                // notice(cur) ⇒ update(cur) the same offer, not skipped, not
                // postponed, strictly newer than cur.
                if let Some(offer) = state.notice(&current) {
                    let updated = state.update(&current).expect("notice implies update");
                    prop_assert_eq!(updated, offer);
                    prop_assert!(!state.is_skipped(&offer.version));
                    prop_assert!(!state.is_postponed());
                    prop_assert!(offer.version > current);
                }
            }
            // Round-trip: parse(to_vec(s)) == s.
            let json = serde_json::to_vec(&state).unwrap();
            prop_assert_eq!(State::parse(&json).unwrap(), state, "state serde round-trip");
        })
        .runs(200)
        .check();
    }
}
