//! What Settings and Home read about updates, and "Later" and "Skip".

use super::*;

impl Status {
    /// The update Home tells about, with where it comes from: none once it
    /// was skipped, or "Later" was chosen (online: since the last check; a
    /// file: until the next start or another file).
    pub fn notice(&self) -> Option<(&Offer, OfferSource)> {
        let online = self.state.notice(&self.current);
        let file = self.file_offer().filter(|(o, _)| !self.state.is_skipped(&o.version) && !self.file_later);
        newer(online, file)
    }

    /// [`Status::notice`] with the file offer it comes from, if it does.
    pub fn notice_with_file(&self) -> Option<(&Offer, Option<Arc<FileOffer>>)> {
        self.notice().map(|(offer, source)| (offer, self.file.clone().filter(|_| source == OfferSource::File)))
    }

    /// An update newer than the installed version, even if skipped or
    /// postponed: the dot on the Settings icon, and Settings' Update button.
    pub fn update(&self) -> Option<(&Offer, OfferSource)> {
        newer(self.state.update(&self.current), self.file_offer())
    }

    /// The file offer, if newer than the installed version, and whether it's blocked.
    fn file_offer(&self) -> Option<(&Offer, bool)> {
        let file = self.file.as_deref()?;
        file.offer().filter(|o| o.version > self.current).map(|o| (o, file.blocked()))
    }
}

/// The newer of an online and a file offer (`blocked`: the file waits for a
/// part file). On a tie the file wins, nothing needs downloading, unless it's
/// blocked.
fn newer<'a>(online: Option<&'a Offer>, file: Option<(&'a Offer, bool)>) -> Option<(&'a Offer, OfferSource)> {
    match (online, file) {
        (Some(on), Some((off, blocked))) => {
            if off.version > on.version || off.version == on.version && !blocked {
                Some((off, OfferSource::File))
            } else {
                Some((on, OfferSource::Online))
            }
        }
        (Some(on), None) => Some((on, OfferSource::Online)),
        (None, Some((off, _))) => Some((off, OfferSource::File)),
        (None, None) => None,
    }
}

impl Updates {
    pub fn status(&self) -> Status {
        let inner = self.lock();
        let installed = inner.installed.as_ref().and_then(Option::as_ref);
        Status {
            checking: inner.checking,
            state: inner.state.clone(),
            current: installed.map_or_else(|| self.app.clone(), |i| i.version.clone()),
            dev: installed.is_none_or(|i| i.dev),
            problem: inner.problem.clone(),
            download: inner.download.clone(),
            file: inner.file.clone(),
            file_later: inner.file.as_ref().zip(inner.file_later.as_ref()).is_some_and(|(f, s)| f.is(s)),
            cancelling: inner.downloading && self.cancel.load(Ordering::Relaxed),
            revision: self.revision(),
        }
    }

    /// Settings → Updates & downloads → Downloads: the modules and what can
    /// be done with each (`State::module_states`). From the installed
    /// version's kept release manifest while no newer online offer is
    /// known, else from the last check's.
    pub fn modules(&self) -> Vec<(Module, ModuleState)> {
        let inner = self.lock();
        let installed = inner.installed.as_ref().and_then(Option::as_ref);
        match Self::kept(&inner) {
            Some(manifest) => {
                let mut kept = State::default();
                kept.set_modules(manifest);
                kept.module_states(installed, &self.app).into_iter().map(|(m, s)| (m.clone(), s)).collect()
            }
            None => Self::checked_modules(&inner, &self.app),
        }
    }

    /// The kept manifest that supplies Downloads' rows: none when an online
    /// offer is newer than the installed version, or a newer release was seen
    /// (one that changes only parts this device lacks is no offer).
    fn kept(inner: &Inner) -> Option<&Manifest> {
        let installed = inner.installed.as_ref().and_then(Option::as_ref)?;
        inner.kept.as_deref().filter(|m| {
            m.version == installed.version
                && inner.state.update(&installed.version).is_none()
                && inner.state.newest_seen.as_ref().is_none_or(|n| *n <= installed.version)
        })
    }

    /// The last check's modules, as Downloads shows them online.
    fn checked_modules(inner: &Inner, app: &Version) -> Vec<(Module, ModuleState)> {
        let installed = inner.installed.as_ref().and_then(Option::as_ref);
        inner.state.module_states(installed, app).into_iter().map(|(m, s)| (m.clone(), s)).collect()
    }

    /// Whether a kept release manifest supplies Downloads' rows, so it needs
    /// no check to show them.
    pub fn has_kept_rows(&self) -> bool {
        Self::kept(&self.lock()).is_some()
    }

    /// The part file and kept release that install `module` without
    /// Wi-Fi, when Downloads' row comes from the kept manifest and the
    /// module isn't installed.
    pub fn module_file(&self, module: &Module) -> Option<Arc<ModuleFile>> {
        let inner = self.lock();
        let kept = Self::kept(&inner)?;
        if kept.component(&module.id).is_none_or(|c| c.hash != module.hash) {
            return None;
        }
        let part = inner.file.as_ref()?.found.module_parts.iter().find(|p| p.id == module.id)?;
        Some(Arc::new(ModuleFile { manifest: inner.kept.clone()?, part: part.clone() }))
    }

    /// The modules a hint may offer: those Downloads shows as Install, when
    /// this launcher can install them. Reads the last check, no network.
    /// Every hint where a download helps (the font list, Dictionaries, a
    /// lookup) goes through this or [`Updates::offer`].
    pub fn offers(&self) -> Vec<Module> {
        offered(self.hint_rows(), can_install())
    }

    /// The rows hints draw on: only the last check, never the kept manifest,
    /// whose parts may need a download the reader can't make.
    pub(super) fn hint_rows(&self) -> Vec<(Module, ModuleState)> {
        Self::checked_modules(&self.lock(), &self.app)
    }

    /// The module `id`, when a hint may offer it ([`Updates::offers`]).
    pub fn offer(&self, id: &str) -> Option<Module> {
        self.offers().into_iter().find(|m| m.id == id)
    }

    /// Changes whenever `status()` would; cheap enough to poll per frame.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    /// Marks a change to what `status()` returns; called with `inner`
    /// still locked, after the change, so a new revision finds it.
    pub(super) fn bump(&self) {
        self.revision.fetch_add(1, Ordering::Release);
    }

    /// A check is running (scripted screenshots wait for it).
    pub fn checking(&self) -> bool {
        let inner = self.inner.lock_unpoisoned();
        inner.running && !inner.downloading
    }

    /// "Later" on the sheet offering `version`: hides every notice of that
    /// version or older, so the other source can't show it again. An online
    /// offer stays hidden until the next successful check; a file, until the
    /// next start or another file.
    pub fn postpone(&self, version: &Version) {
        let now = (self.device.clock)();
        let mut inner = self.lock();
        let installed = inner.installed.as_ref().and_then(Option::as_ref);
        let current = installed.map_or_else(|| self.app.clone(), |i| i.version.clone());
        if let Some(file) = inner.file.as_ref().filter(|f| f.offer().is_some_and(|o| o.version <= *version)) {
            inner.file_later = file.stamp();
        }
        let online = inner.state.update(&current).is_some_and(|o| o.version <= *version);
        if online {
            inner.state.postpone(now);
        }
        self.bump();
        if online {
            self.save_later(inner);
        }
    }

    /// "Skip this version": hides Home's notice until a newer version.
    pub fn skip(&self, version: &Version) {
        let mut inner = self.lock();
        inner.state.skip(version);
        self.bump();
        self.save_later(inner);
    }
}

/// The modules to offer: Install in Downloads (not Installed or "Update
/// Verso first"), and none without a launcher that installs them.
pub(super) fn offered(modules: Vec<(Module, ModuleState)>, launcher: bool) -> Vec<Module> {
    if !launcher {
        return Vec::new();
    }
    modules.into_iter().filter(|(_, s)| *s == ModuleState::Available).map(|(m, _)| m).collect()
}
