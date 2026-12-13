//! Searching the enabled dictionaries for a lookup session and rendering
//! its first match: `Inner::lookup_session` and the helpers it alone drives.

use super::super::{ContextWindow, Hits, Probe, forms, sets::Selection};
#[cfg(test)]
use super::Mailbox;
use super::{
    BaseForms, FailedQuery, Inner, Match, PROGRESS_DELAY, Reply, Request, Session, State, UNREADABLE, publish,
};
use crate::i18n::L10n;
#[cfg(test)]
use crate::platform::Waker;
#[cfg(test)]
use std::sync::{Arc, Condvar, Mutex, atomic::AtomicU64};

impl Inner {
    /// Search every enabled index in set order, keeping only compact index
    /// hits; opening another dictionary later never repeats the search.
    ///
    /// Publish the first usable definition as soon as it is ready, while
    /// counting other dictionaries. Long searches also publish preparation
    /// progress after `PROGRESS_DELAY`; more matches alone wait for the
    /// final count to keep e-ink redraws few.
    ///
    /// With a `context` whose selected unit is the query, each dictionary
    /// first tries the longer spans around it: in an all-Han window its split
    /// word (`ContextWindow::split_span`), then `ContextWindow::spans`,
    /// longest first, both answered from one memo per dictionary; then the
    /// query alone with base forms and parts.
    pub(super) fn lookup_session(
        &mut self,
        request: &Request,
        query: &str,
        book_language: &str,
        context: Option<&ContextWindow>,
        current: &impl Fn() -> bool,
    ) {
        use std::{cell::RefCell, time::Instant};
        let started = Instant::now();
        let languages = self.preferences.set(&self.active_set).form_languages(book_language, query);
        // A context for another word (the query was edited) is ignored.
        let context = context.filter(|c| c.selected() == Some(query));
        // Vietnamese writes a space between syllables, so its words may
        // start before the tapped syllable, like those of unspaced scripts.
        // The book's language counts too: a set may list English first.
        let vietnamese = languages.first().is_some_and(|l| l == "vi")
            || super::super::languages::normalize_language(book_language) == "vi";
        let spans = context.map(|c| c.spans(vietnamese)).unwrap_or_default();
        let selected_unit = context.map(|c| c.anchor..c.anchor + 1);
        // Matches live only in the session; publications copy them.
        *request.mailbox.session.lock().unwrap() = Some(Session {
            active_set: self.active_set.clone(),
            form_languages: languages.clone(),
            matches: Vec::new(),
            revision: request.revision,
        });
        let ids: Vec<_> = self.catalog.dictionaries.iter().filter(|d| !d.disabled).map(|d| d.id.clone()).collect();
        log::debug!("dictionary search started: set {}, {} enabled", self.active_set, ids.len());
        let state = if self.catalog.dictionaries.is_empty() {
            State::Missing
        } else if ids.is_empty() {
            State::Disabled
        } else {
            State::NoResult
        };
        // Built once; the loop updates only the fields a search changes.
        let snapshot = RefCell::new(Reply { complete: false, ..self.reply(request.id, None, Some(state)) });
        let matches =
            || request.mailbox.session.lock().unwrap().as_ref().map(|s| s.matches.clone()).unwrap_or_default();
        // (selected, preparing) as last published.
        let shown = RefCell::new(None);
        let publish_snapshot = |first_definition: bool| {
            let valid = current();
            if valid && (first_definition || started.elapsed() >= PROGRESS_DELAY) {
                let snapshot = snapshot.borrow();
                let key = (snapshot.selected.clone(), snapshot.preparing.clone());
                if shown.borrow().as_ref() != Some(&key) {
                    publish(request, Reply { matches: matches(), ..snapshot.clone() }, current);
                    *shown.borrow_mut() = Some(key);
                }
            }
            valid
        };
        let progress = || publish_snapshot(false);
        // Generated on the first miss, once per query, so a pack opens only
        // when a dictionary lacks the exact word.
        let mut forms: Option<Option<forms::Candidates>> = None;
        // Compound parts run as a second pass, only after every dictionary
        // missed the exact word and its base forms, with each head's base
        // forms generated once per query. Why: parts are a much weaker match
        // than a later dictionary's whole word or base form.
        let compound = forms::compound::language(&languages).map(|l| [l.to_owned()]);
        let mut heads: std::collections::HashMap<String, Option<forms::Candidates>> = Default::default();
        // Readable dictionaries that missed in the first pass.
        let mut missed = Vec::new();
        let any_match = || request.mailbox.session.lock().unwrap().as_ref().is_some_and(|s| !s.matches.is_empty());
        if verso_dict::query_fits(query) {
            for parts in [false, true] {
                let pass = if !parts {
                    ids.clone()
                } else if compound.is_some() && !any_match() {
                    std::mem::take(&mut missed)
                } else {
                    break;
                };
                for id in pass {
                    if !progress() {
                        return;
                    }
                    let preparing = || snapshot.borrow_mut().preparing = Some(id.clone());
                    // Opened once; `probes` is borrowed alone so word forms stay usable.
                    let outcome = self.open_probe(&id, &progress, &preparing).map(|_| ()).and_then(|()| {
                        let probe = self.probes.get_mut(&id).expect("opened above");
                        let none = Hits { records: vec![], forms: None, parts: false };
                        if !probe.displayable() {
                            return Ok((none, None));
                        }
                        if parts {
                            let language = compound.as_ref().expect("parts pass for a compound language");
                            let splitting = Instant::now();
                            let word_forms = &mut self.word_forms;
                            let mut lemmas = |head: &str| {
                                heads
                                    .entry(head.to_owned())
                                    .or_insert_with(|| word_forms.loaded_candidates(language, head))
                                    .clone()
                            };
                            let hits = probe.find_parts(query, &language[0], &mut lemmas, &progress);
                            log::debug!("dictionary compound parts checked: {:?}", splitting.elapsed());
                            return Ok((hits?, None));
                        }
                        let mut memo: std::collections::HashMap<std::ops::Range<usize>, bool> = Default::default();
                        let mut split = (std::time::Duration::ZERO, 0);
                        let span_match = probe.find_span(context, &spans, &mut memo, &progress, &mut split)?;
                        if context.is_some_and(|c| c.han_only()) {
                            log::debug!("dictionary split checked: {:?}, {} probes", split.0, split.1);
                        }
                        if let Some((span, hits)) = span_match {
                            return Ok((hits, Some(span)));
                        }
                        let hits = probe.find(query, &progress)?;
                        if !hits.records.is_empty() {
                            return Ok((hits, None));
                        }
                        let forms = forms.get_or_insert_with(|| {
                            let generating = Instant::now();
                            // After a definition is shown, a later dictionary's
                            // base forms don't wait for a Hunspell dictionary to load.
                            let forms = if snapshot.borrow().selected.is_some() {
                                self.word_forms.loaded_candidates(&languages, query)
                            } else {
                                self.word_forms.candidates(&languages, query)
                            };
                            log::debug!(
                                "dictionary query: languages {languages:?}, {} generated candidates in {:?}",
                                forms.as_ref().map_or(0, forms::Candidates::count),
                                generating.elapsed()
                            );
                            forms
                        });
                        if let Some(forms) = forms {
                            let checking = Instant::now();
                            let hits = probe.find_forms(forms, &progress)?;
                            log::debug!("dictionary base forms checked: {:?}", checking.elapsed());
                            return Ok((hits, None));
                        }
                        Ok((hits, None))
                    });
                    snapshot.borrow_mut().preparing = None;
                    if !current() {
                        return;
                    }
                    let mut first_definition = false;
                    match outcome {
                        Ok((hits, span)) => {
                            // A readable index clears an earlier failure, as before
                            // sessions; an unreadable entry below records it again.
                            self.clear_error(&id);
                            if hits.records.is_empty() {
                                if !parts {
                                    missed.push(id.clone());
                                }
                            } else {
                                let (query, units) = match span {
                                    Some(span) => (
                                        context.and_then(|c| c.text(span.clone())).unwrap_or(query).to_owned(),
                                        Some(span),
                                    ),
                                    None => (query.to_owned(), selected_unit.clone()),
                                };
                                let matched = Match { dictionary: id.clone(), hits, query, units };
                                // Only the first usable definition is rendered during search.
                                if snapshot.borrow().selected.is_none() {
                                    match self.render_match(&matched, current) {
                                        Ok(definition) => {
                                            log::debug!("dictionary first definition: {:?}", started.elapsed());
                                            let mut snapshot = snapshot.borrow_mut();
                                            snapshot.selected = Some(id.clone());
                                            snapshot.state = Some(definition);
                                            first_definition = true;
                                        }
                                        Err(error) if current() => {
                                            self.read_error(&id, &matched.query, &languages, parts, error)
                                        }
                                        Err(_) => return,
                                    }
                                }
                                if let Some(session) = request.mailbox.session.lock().unwrap().as_mut() {
                                    session.matches.push(matched);
                                }
                            }
                        }
                        Err(error) => self.read_error(&id, query, &languages, parts, error),
                    }
                    // Keep the snapshot's errors in step without cloning the catalog.
                    let error = self.catalog.dictionaries.iter().find(|d| d.id == id).and_then(|d| d.error.clone());
                    if let Some(d) = snapshot.borrow_mut().dictionaries.iter_mut().find(|d| d.id == id) {
                        d.error = error;
                    }
                    if first_definition && !publish_snapshot(true) {
                        return;
                    }
                }
            }
        }
        if !current() {
            return;
        }
        let mut reply = snapshot.into_inner();
        reply.complete = true;
        reply.matches = matches();
        // Every match failed to render: show the first one's error page, not
        // a miss next to a nonzero count.
        if reply.selected.is_none()
            && let Some(first) = reply.matches.first()
        {
            reply.selected = Some(first.dictionary.clone());
            reply.state = Some(State::Error(UNREADABLE.into()));
        }
        self.log_lookup(query, &reply, started.elapsed());
        publish(request, reply, current);
    }
    /// Opens (building if needed) the index of every dictionary that some
    /// set searches, the word-form packs, and the Hunspell dictionary the
    /// book's words will use. Failures are left for the next lookup to find
    /// and report.
    pub(super) fn prepare(&mut self, selection: &Selection, current: &impl Fn() -> bool) {
        let started = std::time::Instant::now();
        let searched =
            |id: &str| self.preferences.sets.iter().any(|s| s.dictionaries.iter().any(|p| p.id == id && !p.disabled));
        let ids: Vec<_> = self
            .catalog
            .dictionaries
            .iter()
            .filter(|d| d.error.is_none() && !self.probes.contains_key(&d.id) && searched(&d.id))
            .map(|d| d.id.clone())
            .collect();
        let mut opened = 0;
        for id in ids {
            if !current() {
                return;
            }
            match self.open_probe(&id, current, &|| {}) {
                Ok(_) => opened += 1,
                Err(e) => log::debug!("dictionary prepare: {id}: {e:#}"),
            }
        }
        if !current() {
            return;
        }
        self.word_forms.status();
        // The book's set (its languages replace the book's), else the book
        // language. Hunspell loading can't be cancelled, so check first.
        let set = self.preferences.choose(selection, "");
        let languages = if set.languages.is_empty() {
            vec![super::super::languages::normalize_language(&selection.language)]
        } else {
            set.languages.clone()
        };
        if !current() {
            return;
        }
        self.word_forms.warm(&languages);
        log::info!("dictionary prepare: {opened} indexes opened in {:?}", started.elapsed());
    }
    #[cfg(test)]
    pub(super) fn lookup(&mut self, query: &str, current: &impl Fn() -> bool) -> (Option<String>, State) {
        self.lookup_language(query, "", current)
    }
    #[cfg(test)]
    pub(super) fn lookup_language(
        &mut self,
        query: &str,
        language: &str,
        current: &impl Fn() -> bool,
    ) -> (Option<String>, State) {
        let mailbox = Arc::new(Mailbox {
            result: Mutex::new(None),
            ready: Condvar::new(),
            session: Mutex::new(None),
            latest: AtomicU64::new(0),
            waker: Waker::new(|| {}),
        });
        let request = Request { id: 0, mailbox: mailbox.clone(), revision: 0 };
        self.lookup_session(&request, query, language, None, current);
        let Some(reply) = mailbox.result.lock().unwrap().take() else { return (None, State::NoResult) };
        (reply.selected, reply.state.unwrap())
    }
    fn path(&self, id: &str) -> anyhow::Result<std::path::PathBuf> {
        let dictionary = self.catalog.dictionaries.iter().find(|d| d.id == id);
        Ok(dictionary.ok_or_else(|| anyhow::anyhow!("Dictionary disappeared"))?.path.clone())
    }
    /// The dictionary's open index, opening (and if needed building) it once.
    fn open_probe(
        &mut self,
        id: &str,
        current: &impl Fn() -> bool,
        preparing: &impl Fn(),
    ) -> anyhow::Result<&mut Probe> {
        if !self.probes.contains_key(id) {
            let probe = Probe::open_progress(&self.path(id)?, &self.store.dictionary_cache(), current, preparing)?;
            self.probes.insert(id.into(), probe);
        }
        Ok(self.probes.get_mut(id).unwrap())
    }
    pub(super) fn render_match(&mut self, matched: &Match, current: &impl Fn() -> bool) -> anyhow::Result<State> {
        let id = &matched.dictionary;
        self.open_probe(id, current, &|| {})?;
        if self.definitions.as_ref().is_none_or(|(open, _)| open != id) {
            self.definitions = None;
            self.definitions = Some((id.clone(), super::super::open_definitions(&self.path(id)?)?));
        }
        let definitions = &mut self.definitions.as_mut().unwrap().1;
        let entries = self.probes[id].render(definitions, matched.hits.records.clone())?;
        Ok(State::Definition {
            entries,
            base_forms: matched.hits.forms.map(|count| BaseForms {
                query: matched.query.clone(),
                count,
                parts: matched.hits.parts,
            }),
        })
    }
    pub(super) fn clear_error(&mut self, id: &str) {
        self.failed_queries.remove(id);
        if let Some(d) = self.catalog.dictionaries.iter_mut().find(|d| d.id == id) {
            d.error = None;
        }
    }
    /// Closes the dictionary's files, so its next use reopens and revalidates them.
    pub(super) fn close(&mut self, id: &str) {
        self.probes.remove(id);
        if self.definitions.as_ref().is_some_and(|(open, _)| open == id) {
            self.definitions = None;
        }
    }
    pub(super) fn read_error(
        &mut self,
        id: &str,
        query: &str,
        languages: &[String],
        parts: bool,
        error: anyhow::Error,
    ) {
        log::warn!("dictionary {id}: read failed: {error:#}");
        self.close(id);
        let failed = FailedQuery { query: query.into(), languages: languages.to_vec(), parts };
        self.failed_queries.insert(id.into(), failed);
        if let Some(d) = self.catalog.dictionaries.iter_mut().find(|d| d.id == id) {
            d.error = Some(format!("{error:#}"));
        }
    }
    /// One info line per finished lookup, and the problems that make the
    /// screen say "Search incomplete" (the same list it uses) whenever they
    /// change. The word itself stays out of the log: reports get shared.
    fn log_lookup(&mut self, query: &str, reply: &Reply, elapsed: std::time::Duration) {
        let problems: Vec<String> = reply
            .warnings
            .iter()
            .map(|w| w.text(L10n::english()))
            .chain(
                reply
                    .dictionaries
                    .iter()
                    .filter(|d| !d.disabled)
                    .filter_map(|d| d.error.as_ref().map(|e| format!("dictionary {}: {e}", d.id))),
            )
            .collect();
        let outcome = match &reply.state {
            Some(State::Definition { base_forms: Some(f), .. }) if f.parts => "compound parts",
            Some(State::Definition { base_forms: Some(_), .. }) => "base forms",
            Some(State::Definition { .. }) => "definition",
            Some(State::Missing) => "no dictionaries",
            Some(State::Disabled) => "all dictionaries off",
            Some(State::NoResult) => "no result",
            Some(State::Error(_)) => "unreadable",
            None => "none",
        };
        let searched = reply.dictionaries.iter().filter(|d| !d.disabled).count();
        log::info!(
            "dictionary lookup: {outcome} in {:?}, {} chars, {} matches from {searched} dictionaries, set {}, {} problems",
            elapsed,
            query.chars().count(),
            reply.matches.len(),
            self.active_set,
            problems.len()
        );
        if problems != self.logged_problems {
            for problem in &problems {
                log::warn!("dictionary problem: {problem}");
            }
            if problems.is_empty() {
                log::info!("dictionary problems: none now");
            }
            self.logged_problems = problems;
        }
    }
}
