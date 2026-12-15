//! Saving, and applying the service's and the book thread's replies.

use super::*;

impl State {
    pub fn save(&mut self) {
        self.pending = true;
        self.changed = true;
        self.unread_saves += 1;
        self.quiet = false;
        if let Some(w) = &self.service {
            w.send(worker::Command::Save(self.collection.clone()));
        }
    }
    /// A closing reader needn't finish hashing the book; see `Worker::stop_loading`.
    pub fn stop_loading(&self) {
        if let Some(w) = &self.service {
            w.stop_loading();
        }
    }
    pub fn flush(&self) -> anyhow::Result<()> {
        if let Some(w) = &self.service {
            w.flush()?;
        }
        Ok(())
    }
    pub fn drain(&mut self, generation: u64, worker: &Worker, cx: &mut EventCx) -> bool {
        let replies: Vec<_> = self.service.as_ref().map(|w| w.drain().collect()).unwrap_or_default();
        let changed = !replies.is_empty();
        for reply in replies {
            if let Some(message) = self.apply(reply, generation, &mut |c| worker.send(c)) {
                cx.toast(message, None);
            }
        }
        changed
    }
    /// Applies one ordered service reply; returns a message to show briefly.
    /// Each error lives in its own field, so a later successful save (including
    /// a retry completed by a flush) clears only the save error.
    pub(super) fn apply(
        &mut self,
        reply: worker::Reply,
        generation: u64,
        send: &mut dyn FnMut(Command),
    ) -> Option<String> {
        match reply {
            worker::Reply::Loaded(Ok((c, fingerprint))) => {
                if let Some(w) = &mut self.service {
                    w.book.fingerprint = fingerprint;
                }
                self.collection = c;
                self.ready = true;
                self.load_error = None;
                self.resolve_with(generation, send);
                None
            }
            worker::Reply::Loaded(Err(e)) => {
                self.load_error = Some(e.clone());
                Some(self.l10n.fmt("notes-load-error", &[("error", e.as_str().into())]))
            }
            worker::Reply::Saved(result) => {
                self.pending = false;
                self.unread_saves = self.unread_saves.saturating_sub(1);
                let quiet = std::mem::take(&mut self.quiet);
                match result {
                    Ok(()) => {
                        self.saved = true;
                        // The last save holds every edit before it.
                        self.changed = self.unread_saves > 0;
                        let retried = self.save_error.take().is_some();
                        let key = if retried { "notes-saved-after-retry" } else { "notes-saved" };
                        (retried || !quiet).then(|| self.l10n.t(key).into_owned())
                    }
                    Err(e) => {
                        self.save_error = Some(e.clone());
                        Some(self.l10n.fmt("notes-save-error", &[("error", e.as_str().into())]))
                    }
                }
            }
            worker::Reply::Preview(id, result) if id == self.import_id && self.importing => {
                match result {
                    Ok(p) => {
                        let fingerprint = self.fingerprint();
                        send(Command::Resolve {
                            generation,
                            revision: id,
                            records: p.records.clone(),
                            fingerprint,
                            preview: true,
                        });
                        self.preview = Some(p);
                    }
                    Err(e) => {
                        self.importing = false;
                        self.import_error = Some(e);
                    }
                }
                None
            }
            worker::Reply::Preview(..) => None,
            worker::Reply::Koreader(result) => {
                self.koreader = Some(result);
                None
            }
            worker::Reply::Exported(result) => {
                // Shown in the list's status line only: a toast would cover the
                // details buttons, and export takes well under a second.
                self.exporting = false;
                self.export_result = Some(result);
                None
            }
        }
    }
    pub fn receive(&mut self, reply: Reply) -> bool {
        if let Reply::Resolved { revision, entries, openings, preview, painted, .. } = reply {
            if preview {
                if revision == self.import_id && self.importing {
                    // Imported page bookmarks store the opening words at their
                    // position, so later checks work as for Verso's own.
                    if let Some(p) = &mut self.preview {
                        for (i, opening) in openings {
                            if let Some(a) = p.records.get_mut(i).filter(|a| a.kind == Kind::Bookmark) {
                                a.range = opening.range;
                                a.quotation = opening.text;
                            }
                        }
                    }
                    self.preview_resolved = entries;
                    self.importing = false;
                    return true;
                }
            } else if revision == self.revision {
                self.resolved = entries;
                self.painted = painted;
                self.resolving = false;
                self.place_imported(openings);
                return true;
            }
        }
        false
    }
}
