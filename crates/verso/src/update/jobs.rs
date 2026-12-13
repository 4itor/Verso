//! The download worker: updates, module installs and removals, from the
//! battery check to the staged plan.

use super::*;

impl Updates {
    /// "Update", or Install or Remove in Settings → Updates & downloads →
    /// Downloads: runs `job` on the download worker in the background. `battery` is the
    /// platform's reading (None: unknown, allowed). False when a check or
    /// download is already running, or the update files are being settled.
    pub fn start(self: &Arc<Self>, job: Job, battery: Option<Battery>, waker: &Waker) -> bool {
        {
            let mut inner = self.lock();
            if inner.running || inner.settling {
                return false;
            }
            (inner.running, inner.downloading) = (true, true);
            inner.problem = None;
            inner.download = Some(DownloadState::Working(Step::Preparing));
            self.bump();
        }
        self.cancel.store(false, Ordering::Relaxed);
        let (this, waker) = (self.clone(), waker.clone());
        let spawned = std::thread::Builder::new().name("update-download".into()).spawn(move || {
            this.run_download(&job, battery, &waker);
            // A file job fails when its files changed, went or are damaged:
            // scan again, so Home and Settings stop offering what failed.
            let from_files = matches!(job, Job::UpdateFromFiles(_) | Job::InstallModuleFromFile(_));
            if from_files && matches!(this.inner.lock_unpoisoned().download, Some(DownloadState::Failed(_))) {
                this.scan_files(&waker);
            }
            waker.wake();
        });
        if let Err(e) = spawned {
            log::error!("starting the update download: {e}");
            let mut inner = self.inner.lock_unpoisoned();
            (inner.running, inner.downloading) = (false, false);
            inner.download = Some(DownloadState::Failed(DownloadError::Storage(e.to_string())));
            self.bump();
        }
        true
    }

    /// Cancel on the progress screen. The download stops at its next step,
    /// at most [`IDLE_TIMEOUT`] later while waiting on the network.
    pub fn cancel_download(&self) {
        let inner = self.inner.lock_unpoisoned();
        if inner.downloading {
            self.cancel.store(true, Ordering::Relaxed);
            self.bump();
        }
    }

    /// The download worker's job.
    pub(super) fn run_download(&self, job: &Job, battery: Option<Battery>, waker: &Waker) {
        let started = Instant::now();
        let mut pacer = Pacer::default();
        let mut report = |step: Step| {
            if self.cancel.load(Ordering::Relaxed) {
                return false;
            }
            let progress = match step {
                Step::Downloading { done, total } => Some((done, total)),
                _ => None,
            };
            if !pacer.due(progress, Instant::now()) {
                return true;
            }
            let mut inner = self.inner.lock_unpoisoned();
            if inner.download.as_ref() != Some(&DownloadState::Working(step.clone())) {
                inner.download = Some(DownloadState::Working(step));
                self.bump();
                drop(inner);
                waker.wake();
            }
            true
        };
        let result = match job {
            Job::Update(version) => self.download_release(version, battery, &mut report),
            Job::UpdateFromFiles(offer) => self.install_from_files(offer, battery, &mut report),
            Job::InstallModule(id) => self.download_module(id, battery, &mut report),
            Job::InstallModuleFromFile(file) => self.install_module_from_file(file, battery, &mut report),
            Job::RemoveModule(id) => self.stage_removal(id, &mut report),
        };
        match &result {
            Ok(staged) => log::info!("{job:?}: staged {} in {:?}", staged.version, started.elapsed()),
            Err(e) => log::warn!("{job:?}: stopped after {:?}: {e:?}", started.elapsed()),
        }
        let mut inner = self.inner.lock_unpoisoned();
        inner.download = Some(match result {
            Ok(staged) => DownloadState::Ready(staged.version),
            Err(e) => DownloadState::Failed(e),
        });
        (inner.running, inner.downloading) = (false, false);
        self.cancel.store(false, Ordering::Relaxed);
        self.bump();
    }

    fn download_release(
        &self,
        version: &Version,
        battery: Option<Battery>,
        report: &mut dyn FnMut(Step) -> bool,
    ) -> Result<Staged, DownloadError> {
        self.ensure_read()?;
        let _awake = self.prepare(battery, true, report)?;
        // The release again: the person agreed to `version`, and the
        // download needs the archives' hashes from a verified manifest.
        let (manifest, bytes, signature) = self.fetch_for_download()?;
        let (outcome, installed) = self.record_release(&manifest);
        let record = match outcome.map_err(|r| DownloadError::Check(CheckError::Refused(r)))? {
            Outcome::UpToDate => return Err(DownloadError::UpToDate),
            Outcome::Available(offer) if offer.version != *version => {
                return Err(DownloadError::ReleaseChanged(offer.version));
            }
            Outcome::Available(offer) => Staged::plan(&manifest, &offer.components, installed.as_ref()),
        };
        self.stage_download(&manifest, &record, report)?;
        self.keep_release(&manifest.version, &bytes, &signature);
        Ok(record)
    }

    /// Stages the update found in files, as `offer` was when it started:
    /// never goes online, and records nothing in `state.json` (no check ran)
    /// beyond what settling the earlier update's record does.
    /// Parts ride along: the part files present for components that changed
    /// or aren't installed. Blocked offers, and files that changed or went
    /// since the scan, fail before the staged update is touched.
    fn install_from_files(
        &self,
        offer: &FileOffer,
        battery: Option<Battery>,
        report: &mut dyn FnMut(Step) -> bool,
    ) -> Result<Staged, DownloadError> {
        let found = &offer.found;
        if !found.missing.is_empty() {
            return Err(DownloadError::Blocked(found.missing.iter().map(|m| m.name.clone()).collect()));
        }
        let candidate = found.update.as_ref().ok_or(DownloadError::FilesChanged)?;
        self.ensure_read()?;
        let _awake = self.prepare(battery, false, report)?;
        let installed = self.lock().installed.clone().flatten();
        // The update this one replaces may have left its record: its files
        // go now, if installed, before the new record overwrites it. Not
        // while an update is staged or on trial: its files are still needed,
        // and the record is overwritten on success.
        if !self.staged_or_on_trial() {
            self.settle_record(installed.as_ref());
        }
        let mut ids = candidate.offer.components.clone();
        // As online: a part needing a newer app than the update leaves is left out.
        let app_after = if ids.iter().any(|id| id == "app") { &candidate.manifest.version } else { &self.app };
        for part in &found.parts {
            let needs = candidate.manifest.component(&part.id).and_then(|c| c.min_app.as_ref());
            if !ids.contains(&part.id) && needs.is_none_or(|min| min <= app_after) {
                ids.push(part.id.clone());
            }
        }
        let record = Staged::plan(&candidate.manifest, &ids, installed.as_ref());
        let prefix = verso_update::files::prefix(self.paths.platform);
        let job = download::Job {
            root: &self.paths.root,
            manifest: &candidate.manifest,
            record: &record,
            free_space: &*self.device.free_space,
            source: download::Source::Files(download::Files {
                zip: Some(&candidate.file),
                prefix,
                parts: &found.parts,
            }),
        };
        download::run(&job, report)?;
        self.keep_release(&candidate.manifest.version, &candidate.manifest_bytes, &candidate.signature);
        Ok(record)
    }

    /// Keeps the verified manifest and its signature beside the staged
    /// update, where `verso/update/release/<version>/` holds a release's.
    /// The update is staged already, so a failure is only logged.
    fn keep_release(&self, version: &Version, manifest: &[u8], signature: &str) {
        let dir = self.paths.root.join(verso_update::files::RELEASE_DIR).join(version.to_string());
        for (name, bytes) in [("latest.json", manifest), ("latest.json.minisig", signature.as_bytes())] {
            if let Err(e) = crate::store::atomic_bytes(&dir.join(name), bytes) {
                log::warn!("keeping {}: {e:#}", dir.join(name).display());
            }
        }
    }

    /// Downloads and stages module `id` from a freshly verified manifest,
    /// if it can still be installed from it (`check::installable_module`).
    fn download_module(
        &self,
        id: &str,
        battery: Option<Battery>,
        report: &mut dyn FnMut(Step) -> bool,
    ) -> Result<Staged, DownloadError> {
        self.ensure_read()?;
        let _awake = self.prepare(battery, true, report)?;
        let (manifest, ..) = self.fetch_for_download()?;
        let (outcome, installed) = self.record_release(&manifest);
        if let Err(stale @ Refusal::Stale { .. }) = outcome {
            return Err(DownloadError::Check(CheckError::Refused(stale)));
        }
        let module =
            check::installable_module(&manifest, installed.as_ref(), &self.app, id).map_err(DownloadError::Module)?;
        // installable_module refuses a device without installed.json.
        let installed = installed.ok_or(DownloadError::Module(ModuleRefusal::UpdateFirst))?;
        let record = Staged::install_module(&manifest, module, &installed);
        self.stage_download(&manifest, &record, report)?;
        Ok(record)
    }

    /// Stages the module whose part file `file` is, as it was when it
    /// started: never goes online, and records nothing in `state.json` beyond
    /// what settling the earlier update's record does. It
    /// must still be installable from the kept release
    /// (`check::installable_module`); a file that changed, went or is damaged
    /// fails before the staged update is touched.
    fn install_module_from_file(
        &self,
        file: &ModuleFile,
        battery: Option<Battery>,
        report: &mut dyn FnMut(Step) -> bool,
    ) -> Result<Staged, DownloadError> {
        self.ensure_read()?;
        let installed = self.lock().installed.clone().flatten();
        let module = check::installable_module(&file.manifest, installed.as_ref(), &self.app, &file.part.id)
            .map_err(DownloadError::Module)?;
        // installable_module refuses a device without installed.json.
        let installed = installed.ok_or(DownloadError::Module(ModuleRefusal::UpdateFirst))?;
        let _awake = self.prepare(battery, false, report)?;
        // As for an update from files: an earlier record's files go first,
        // unless that update is staged or on trial.
        if !self.staged_or_on_trial() {
            self.settle_record(Some(&installed));
        }
        let record = Staged::install_module(&file.manifest, module, &installed);
        let job = download::Job {
            root: &self.paths.root,
            manifest: &file.manifest,
            record: &record,
            free_space: &*self.device.free_space,
            source: download::Source::Files(download::Files {
                zip: None,
                prefix: verso_update::files::prefix(self.paths.platform),
                parts: std::slice::from_ref(&file.part),
            }),
        };
        download::run(&job, report)?;
        Ok(record)
    }

    /// Stages module `id`'s removal: no network, only a plan. The module
    /// must be an optional one the last verified manifest or the kept
    /// release offers, so a required component is never removed.
    fn stage_removal(&self, id: &str, report: &mut dyn FnMut(Step) -> bool) -> Result<Staged, DownloadError> {
        self.ensure_read()?;
        let (installed, offered) = {
            let inner = self.lock();
            let kept = inner.kept.as_ref().is_some_and(|m| m.component(id).is_some_and(|c| !c.required));
            (inner.installed.clone().flatten(), kept || inner.state.modules.iter().any(|m| m.id == id))
        };
        if !offered {
            return Err(DownloadError::Module(ModuleRefusal::Unknown));
        }
        let record = installed.and_then(|i| Staged::remove_module(&i, id)).ok_or(DownloadError::NotInstalled)?;
        if !report(Step::Finishing) {
            return Err(DownloadError::Cancelled);
        }
        download::stage_plan(&self.paths.root, &record)?;
        Ok(record)
    }

    /// Refuses to stage while `installed.json` or `state.json` can't be
    /// read: a plan from "nothing installed" would drop the modules' records.
    fn ensure_read(&self) -> Result<(), DownloadError> {
        if self.lock_read().unread() { Err(DownloadError::Check(CheckError::Unread)) } else { Ok(()) }
    }

    /// The battery and Wi-Fi checks before a download; keeps the device
    /// awake, and Wi-Fi on (`online`), until the guards are dropped.
    fn prepare(
        &self,
        battery: Option<Battery>,
        online: bool,
        report: &mut dyn FnMut(Step) -> bool,
    ) -> Result<(KeepAwake<'_>, Option<Hold>), DownloadError> {
        if let Some(b) = battery
            && !b.charging
            && b.percent < download::MIN_BATTERY
        {
            return Err(DownloadError::LowBattery(b.percent));
        }
        let cancelled = || self.cancel.load(Ordering::Relaxed);
        let hold = if online {
            let hold = self.reach(Reach::TurnOn, "an update download", &cancelled);
            if cancelled() {
                return Err(DownloadError::Cancelled);
            }
            hold.map_err(DownloadError::Check)?
        } else {
            None
        };
        if !report(Step::Preparing) {
            return Err(DownloadError::Cancelled);
        }
        Ok((self.keep_awake(), hold))
    }

    /// The release, fetched again for a download; Cancel is noticed between
    /// its two files and after them.
    fn fetch_for_download(&self) -> Result<(Manifest, Vec<u8>, String), DownloadError> {
        let cancelled = || self.cancel.load(Ordering::Relaxed);
        let manifest = fetch_release(&self.source, self.timeouts, &cancelled);
        if cancelled() {
            return Err(DownloadError::Cancelled);
        }
        manifest.map_err(DownloadError::Check)
    }

    /// What a manifest fetched for a download offers, saved like any
    /// check's result (a refusal saves nothing), and `installed.json`.
    fn record_release(&self, manifest: &Manifest) -> (Result<Outcome, Refusal>, Option<Installed>) {
        let mut inner = self.lock();
        let installed = inner.installed.clone().flatten();
        let outcome = check::evaluate(manifest, installed.as_ref(), &self.app, inner.state.newest_seen.as_ref());
        if let Ok(outcome) = &outcome {
            let current = installed.as_ref().map_or(&self.app, |i| &i.version).clone();
            inner.state.record_success(manifest, outcome.clone(), &current, (self.device.clock)());
            self.bump();
            self.save(inner);
        }
        (outcome, installed)
    }

    /// Downloads, verifies and stages `record`'s components.
    fn stage_download(
        &self,
        manifest: &Manifest,
        record: &Staged,
        report: &mut dyn FnMut(Step) -> bool,
    ) -> Result<(), DownloadError> {
        let client = Client::for_downloads(self.timeouts.connect, self.timeouts.idle, self.source.https_only());
        let job = download::Job {
            root: &self.paths.root,
            manifest,
            record,
            free_space: &*self.device.free_space,
            source: download::Source::Network { manifest_url: &self.source.url, client: &client },
        };
        download::run(&job, report)
    }
}
