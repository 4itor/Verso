//! Readest signing in and out on `verso-sync`: the jobs, the polling
//! deadline in the wait loop, the Wi-Fi hold, the settings hook and the step
//! `Shared` keeps for the Server page.
//!
//! - `Job::SignIn`, `Job::CancelSignIn`, `Job::SignOut` and
//!   `Job::ForgetReadest` run before the Off, login and state gates. The
//!   page sends them through [`crate::sync::service::Service`]'s methods,
//!   which record the step and a call number before sending, so older queued
//!   jobs don't change the step. A sign-in or sign-out asked before a sleep
//!   doesn't start after it and ends in the step matching the saved login. A
//!   second sign-in replaces the first. The device code is a secret kept in
//!   `ActiveSignIn` only, in memory, and dropped when the attempt ends.
//! - Signing in holds Wi-Fi as *Sync now* does and polls on a deadline in
//!   the between-jobs wait loop, like the back-off timer, so other jobs run
//!   between polls. `authorization_pending`, network errors, 408 and 5xx
//!   keep polling; 429 and `slow_down` also keep polling, 5 s slower each
//!   time (at most 60 s); `expired_token`, malformed answers, the deadline,
//!   Cancel, sleep and quitting end it and release the hold. Approving saves
//!   the account through `Hooks::save_readest`, which holds no sync lock
//!   across the settings write; if it fails, the new key is revoked (best
//!   effort, keeping Wi-Fi held until the revoke returns). A racing Cancel
//!   leaves an approved login signed in.
//! - Signing out holds Wi-Fi and sends `DELETE /keys/:id`; success (or an
//!   already revoked 404) clears the login only after the answer. Failure
//!   leaves it and says so in the step. *Sign out anyway*
//!   (`Job::ForgetReadest`) clears the login locally with no network or
//!   Wi-Fi hold.
//! - None of these jobs reaches `outcome()`: their failures change no
//!   back-off, `Status.last` or 401 stop. A successful sign-in saves the
//!   login and scopes the state to it as any login change would, lifting the
//!   old login's stop and letting a due or pending sync go on. Nothing here
//!   logs a code, key, key id, username or device code.
use super::{Job, Offline, Worker, lock};
use crate::platform::wifi::Hold;
use crate::sync::ReadestLogin;
use crate::sync::readest::{self, Poll, Readest};
use std::time::{Duration, Instant};

/// Why signing in or out failed.
pub use crate::sync::readest::Error as SignInError;

/// How much a 429 or `slow_down` lengthens the poll interval.
const SLOW_DOWN_STEP: Duration = Duration::from_secs(5);
/// The longest poll interval after slowing down.
const MAX_POLL_INTERVAL: Duration = Duration::from_secs(60);

/// What the Server page shows for Readest signing in or out. Kept in the
/// service's shared state, not a reply, so a rebuilt page reads it again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SignInStep {
    /// Signed out.
    #[default]
    Idle,
    /// Asking Readest for a device code.
    Waiting,
    /// A code to scan or type, with its link and expiry, until approved.
    Code { code: String, link: String, expires: Instant },
    /// Signed in with Readest.
    SignedIn,
    /// Sign-in failed with why.
    Failed(SignInError),
    /// Revoking the Readest key.
    SigningOut,
    /// Sign-out failed with why; the login is still saved.
    SignOutFailed(SignInError),
}

/// A device code waiting for approval. The device code stays only here.
pub(super) struct ActiveSignIn {
    pub(super) device_code: String,
    pub(super) interval: Duration,
    pub(super) next_poll: Instant,
    pub(super) expires: Instant,
    /// `Shared::sleeps` when the attempt started.
    pub(super) sleeps: u64,
    /// The sign-in call that started this attempt.
    pub(super) call: u64,
    /// Keeps Wi-Fi on until the attempt ends.
    pub(super) _hold: Option<Hold>,
}

impl Worker {
    /// Runs a sign-in action sent by `Service` with its call number and
    /// the sleep count when it was asked.
    pub(super) fn sign_in_action(&mut self, job: Job, call: u64, sleeps: u64) {
        match job {
            Job::SignIn { .. } => self.sign_in_job(sleeps, call),
            Job::CancelSignIn => self.cancel_sign_in_job(call),
            Job::SignOut { key_id, .. } => self.sign_out_job(&key_id, sleeps, call),
            Job::ForgetReadest => self.forget_readest_job(sleeps, call),
            _ => unreachable!("only sign-in jobs are sent as sign-in actions"),
        }
    }

    /// Sets the step at startup from the saved Readest login.
    pub(super) fn init_sign_in_step(&mut self) {
        let step = self.step_for_login();
        self.publish_sign_in(step);
    }

    /// The step matching the saved login (signed out when there is none).
    fn step_for_login(&self) -> SignInStep {
        if (self.hooks.config)().readest_signed_in() { SignInStep::SignedIn } else { SignInStep::Idle }
    }

    fn readest(&self) -> Readest {
        Readest::at(&(self.hooks.readest_base)())
    }

    fn call_current(&self, call: u64) -> bool {
        lock(&self.shared).sign_in_call == call
    }

    fn publish_sign_in(&mut self, step: SignInStep) {
        let waker = {
            let mut shared = lock(&self.shared);
            if shared.sign_in == step {
                return;
            }
            shared.sign_in = step;
            shared.waker.clone()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Publishes `step` only while `call` is still the newest sign-in action.
    fn publish_sign_in_for(&mut self, call: u64, step: SignInStep) {
        let waker = {
            let mut shared = lock(&self.shared);
            if shared.sign_in_call != call || shared.sign_in == step {
                return;
            }
            shared.sign_in = step;
            shared.waker.clone()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Starts a device sign-in: a second one replaces the first, releasing
    /// its hold. Holds Wi-Fi as *Sync now* does and shows `Waiting`, then
    /// `Code` once the answer is checked. A job queued before a sleep does
    /// not start and ends in the step matching the saved login.
    pub(super) fn sign_in_job(&mut self, sleeps: u64, call: u64) {
        if !self.call_current(call) {
            return;
        }
        self.sign_in = None;
        if lock(&self.shared).sleeps != sleeps {
            let step = self.step_for_login();
            self.publish_sign_in_for(call, step);
            return;
        }
        self.publish_sign_in_for(call, SignInStep::Waiting);
        let config = (self.hooks.config)();
        let hold = match (self.hooks.reach)(super::Trigger::SyncNow, None, config.wifi) {
            Ok(hold) => hold,
            Err(Offline) => {
                if !self.call_current(call) {
                    return;
                }
                if lock(&self.shared).sleeps != sleeps {
                    let step = self.step_for_login();
                    self.publish_sign_in_for(call, step);
                    return;
                }
                let e = readest::Error::Network("no Wi-Fi connection".into());
                log::info!("sync: Readest sign-in: {e}");
                self.publish_sign_in_for(call, SignInStep::Failed(e));
                return;
            }
        };
        if !self.call_current(call) {
            drop(hold);
            return;
        }
        if lock(&self.shared).sleeps != sleeps {
            drop(hold);
            let step = self.step_for_login();
            self.publish_sign_in_for(call, step);
            return;
        }
        let started = self.readest().start();
        if !self.call_current(call) {
            drop(hold);
            return;
        }
        if lock(&self.shared).sleeps != sleeps {
            drop(hold);
            let step = self.step_for_login();
            self.publish_sign_in_for(call, step);
            return;
        }
        match started {
            Ok(start) => {
                let now = self.now();
                let expires = now + start.expires;
                let next_poll = now + start.interval;
                self.sign_in = Some(ActiveSignIn {
                    device_code: start.device_code,
                    interval: start.interval,
                    next_poll,
                    expires,
                    sleeps,
                    call,
                    _hold: hold,
                });
                self.publish_sign_in_for(call, SignInStep::Code { code: start.user_code, link: start.link, expires });
            }
            Err(e) => {
                drop(hold);
                log::info!("sync: Readest sign-in: {e}");
                self.publish_sign_in_for(call, SignInStep::Failed(e));
            }
        }
    }

    /// Cancels a sign-in under way. An approval that already saved its login
    /// leaves it signed in; otherwise the step goes to `SignedIn`/`Idle`
    /// from the saved login.
    pub(super) fn cancel_sign_in_job(&mut self, call: u64) {
        if !self.call_current(call) {
            return;
        }
        self.sign_in = None;
        let step = self.step_for_login();
        self.publish_sign_in_for(call, step);
    }

    /// Cancels an active sign-in because the device slept, releasing its
    /// Wi-Fi hold; true when one was active.
    pub(super) fn cancel_sign_in_if_slept(&mut self) -> bool {
        let (sleeps, call) = match &self.sign_in {
            Some(active) => (active.sleeps, active.call),
            None => return false,
        };
        if lock(&self.shared).sleeps == sleeps {
            return false;
        }
        self.sign_in = None;
        let step = self.step_for_login();
        self.publish_sign_in_for(call, step);
        true
    }

    /// Cancels an active sign-in because Verso is quitting, releasing its
    /// Wi-Fi hold; true when one was active.
    pub(super) fn cancel_sign_in_if_quitting(&mut self) -> bool {
        if !lock(&self.shared).quitting {
            return false;
        }
        let Some(active) = self.sign_in.take() else { return false };
        let step = self.step_for_login();
        self.publish_sign_in_for(active.call, step);
        true
    }

    /// A sleep message cancels any active sign-in. Even one whose start
    /// captured the sleep count after it was bumped but before the message
    /// was read.
    pub(super) fn sign_in_sleep(&mut self) {
        if let Some(active) = self.sign_in.take() {
            let step = self.step_for_login();
            self.publish_sign_in_for(active.call, step);
        }
    }

    /// The sign-in's next poll or expiry deadline, when one runs.
    pub(super) fn sign_in_deadline(&self) -> Option<Instant> {
        self.sign_in.as_ref().map(|active| active.next_poll.min(active.expires))
    }

    /// Acts on the sign-in deadline now: expires, polls, or waits.
    pub(super) fn sign_in_due(&mut self) {
        if self.cancel_sign_in_if_quitting() {
            return;
        }
        if self.cancel_sign_in_if_slept() {
            return;
        }
        let Some(active) = &self.sign_in else { return };
        let (expires, next_poll, call) = (active.expires, active.next_poll, active.call);
        if !self.call_current(call) {
            self.sign_in = None;
            return;
        }
        let now = self.now();
        if now >= expires {
            self.sign_in = None;
            log::info!("sync: Readest sign-in: {}", readest::Error::Expired);
            self.publish_sign_in_for(call, SignInStep::Failed(readest::Error::Expired));
            return;
        }
        if now < next_poll {
            return;
        }
        self.poll_sign_in();
    }

    fn poll_sign_in(&mut self) {
        if self.cancel_sign_in_if_quitting() {
            return;
        }
        let Some(active) = &self.sign_in else { return };
        let device_code = active.device_code.clone();
        let (interval, expires, sleeps, call) = (active.interval, active.expires, active.sleeps, active.call);
        // Readest gives the key only once: keep it even when the device
        // slept or the code ran out meanwhile, or nobody could revoke it.
        let (error, slow_down) = match self.readest().poll(&device_code) {
            Ok(Poll::Approved(login)) => return self.approved(login, call),
            Ok(Poll::Pending) => (None, false),
            Ok(Poll::SlowDown) => (None, true),
            Err(e) => (Some(e), false),
        };
        if lock(&self.shared).sleeps != sleeps {
            self.cancel_sign_in_if_slept();
            return;
        }
        if !self.call_current(call) {
            self.sign_in = None;
            return;
        }
        let now = self.now();
        if now >= expires {
            self.sign_in = None;
            log::info!("sync: Readest sign-in: {}", readest::Error::Expired);
            self.publish_sign_in_for(call, SignInStep::Failed(readest::Error::Expired));
            return;
        }
        match error {
            None | Some(readest::Error::Network(_) | readest::Error::Status(500..=599)) => {
                let interval = if slow_down { (interval + SLOW_DOWN_STEP).min(MAX_POLL_INTERVAL) } else { interval };
                if let Some(active) = &mut self.sign_in {
                    active.interval = interval;
                    active.next_poll = now + interval;
                }
            }
            Some(e) => {
                self.sign_in = None;
                log::info!("sync: Readest sign-in: {e}");
                self.publish_sign_in_for(call, SignInStep::Failed(e));
            }
        }
    }

    /// Saves the approved login and ends the sign-in. A login that can't be
    /// saved revokes its new key (best effort) while Wi-Fi is still held.
    fn approved(&mut self, login: ReadestLogin, call: u64) {
        let active = self.sign_in.take();
        let key_id = login.key_id.clone();
        if (self.hooks.save_readest)(login) {
            drop(active);
            log::info!("sync: Readest sign-in succeeded");
            self.publish_sign_in_for(call, SignInStep::SignedIn);
            self.after_readest_login();
        } else {
            log::error!("saving the Readest login failed");
            if let Err(e) = self.readest().revoke(&key_id) {
                log::info!("sync: Readest sign-in: revoking the unsaved key: {e}");
            }
            drop(active);
            self.publish_sign_in_for(call, SignInStep::Failed(readest::Error::Storage));
        }
    }

    /// A login was just saved: scope the state to it as the next job would,
    /// so a due check or pending work isn't held by the old login.
    fn after_readest_login(&mut self) {
        let config = (self.hooks.config)();
        let _ = self.scope_login(&config);
    }

    /// Signs out of Readest: holds Wi-Fi, revokes `key_id`, and only after
    /// Readest accepts (or says it's already gone, 404) clears the login.
    /// Failures keep the login and put why in the step. A job asked before a
    /// sleep doesn't start and ends in the step matching the saved login.
    pub(super) fn sign_out_job(&mut self, key_id: &str, sleeps: u64, call: u64) {
        if !self.call_current(call) {
            return;
        }
        self.sign_in = None;
        if lock(&self.shared).sleeps != sleeps {
            let step = self.step_for_login();
            self.publish_sign_in_for(call, step);
            return;
        }
        self.publish_sign_in_for(call, SignInStep::SigningOut);
        let config = (self.hooks.config)();
        let hold = match (self.hooks.reach)(super::Trigger::SyncNow, None, config.wifi) {
            Ok(hold) => hold,
            Err(Offline) => {
                if !self.call_current(call) {
                    return;
                }
                if lock(&self.shared).sleeps != sleeps {
                    let step = self.step_for_login();
                    self.publish_sign_in_for(call, step);
                    return;
                }
                let e = readest::Error::Network("no Wi-Fi connection".into());
                log::info!("sync: Readest sign-out: {e}");
                self.publish_sign_in_for(call, SignInStep::SignOutFailed(e));
                return;
            }
        };
        if !self.call_current(call) {
            drop(hold);
            return;
        }
        if lock(&self.shared).sleeps != sleeps {
            drop(hold);
            let step = self.step_for_login();
            self.publish_sign_in_for(call, step);
            return;
        }
        let result = self.readest().revoke(key_id);
        drop(hold);
        if !self.call_current(call) {
            // A newer action owns the step, but a key revoked on Readest
            // mustn't stay saved.
            if result.is_ok() {
                let _ = (self.hooks.save_readest)(ReadestLogin::default());
                self.rest = None;
            }
            return;
        }
        match result {
            Ok(()) => {
                let cleared = (self.hooks.save_readest)(ReadestLogin::default());
                if cleared {
                    log::info!("sync: Readest sign-out succeeded");
                    self.rest = None;
                    self.publish_sign_in_for(call, SignInStep::Idle);
                } else {
                    log::error!("saving the Readest sign-out failed");
                    self.publish_sign_in_for(call, SignInStep::SignOutFailed(readest::Error::Storage));
                }
            }
            Err(e) => {
                log::info!("sync: Readest sign-out: {e}");
                self.publish_sign_in_for(call, SignInStep::SignOutFailed(e));
            }
        }
    }

    /// *Sign out anyway*: clears the saved login locally, with no network
    /// and no Wi-Fi hold. A job asked before a sleep ends in the step
    /// matching the saved login instead.
    pub(super) fn forget_readest_job(&mut self, sleeps: u64, call: u64) {
        if !self.call_current(call) {
            return;
        }
        self.sign_in = None;
        if lock(&self.shared).sleeps != sleeps {
            let step = self.step_for_login();
            self.publish_sign_in_for(call, step);
            return;
        }
        let cleared = (self.hooks.save_readest)(ReadestLogin::default());
        if cleared {
            log::info!("sync: Readest sign-out cleared the login locally");
            self.rest = None;
            self.publish_sign_in_for(call, SignInStep::Idle);
        } else {
            log::error!("saving the Readest sign-out failed");
            self.publish_sign_in_for(call, SignInStep::SignOutFailed(readest::Error::Storage));
        }
    }
}
