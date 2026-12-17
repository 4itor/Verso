//! Readest signing in and out on `verso-sync`: the jobs, the polling
//! deadline in the wait loop, the Wi-Fi hold, the settings hook and the step
//! `Shared` keeps for the Server page.
//!
//! - `Job::SignIn`, `Job::CancelSignIn` and `Job::SignOut` run before the
//!   Off, login and state gates. A second sign-in replaces the first. The
//!   device code is a secret kept in `ActiveSignIn` only, in memory, and
//!   dropped when the attempt ends.
//! - Signing in holds Wi-Fi as *Sync now* does and polls on a deadline in
//!   the between-jobs wait loop, like the back-off timer, so other jobs run
//!   between polls. `authorization_pending`, network errors and 5xx keep
//!   polling; `expired_token`, malformed answers, the deadline, Cancel and
//!   sleep end it and release the hold. Approving saves the account through
//!   `Hooks::save_readest`, which holds no sync lock across the settings
//!   write, and leaves a racing Cancel signed in.
//! - Signing out holds Wi-Fi and sends `DELETE /keys/:id`; success (or an
//!   already revoked 404) clears the login only after the answer. Failure
//!   leaves it and says so in the step.
//! - Neither job reaches `outcome()`: their failures change no back-off,
//!   `Status.last` or 401 stop. A successful sign-in saves the login and
//!   scopes the state to it as any login change would, lifting the old
//!   login's stop and letting a due or pending sync go on. Nothing here logs
//!   a code, key, key id, username or device code.
use super::{Offline, Worker, lock};
use crate::platform::wifi::Hold;
use crate::sync::ReadestLogin;
use crate::sync::readest::{self, Poll, Readest};
use std::time::{Duration, Instant};

/// The Readest account and session saved by signing in.
pub use crate::sync::readest::Error as SignInError;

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
    /// Keeps Wi-Fi on until the attempt ends.
    pub(super) _hold: Option<Hold>,
}

impl Worker {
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

    /// Starts a device sign-in: a second one replaces the first, releasing
    /// its hold. Holds Wi-Fi as *Sync now* does and shows `Waiting`, then
    /// `Code` once the answer is checked.
    pub(super) fn sign_in_job(&mut self) {
        self.sign_in = None;
        self.publish_sign_in(SignInStep::Waiting);
        let sleeps = lock(&self.shared).sleeps;
        let config = (self.hooks.config)();
        let hold = match (self.hooks.reach)(super::Trigger::SyncNow, None, config.wifi) {
            Ok(hold) => hold,
            Err(Offline) => {
                let e = readest::Error::Network("no Wi-Fi connection".into());
                log::info!("sync: Readest sign-in: {e}");
                self.publish_sign_in(SignInStep::Failed(e));
                return;
            }
        };
        if lock(&self.shared).sleeps != sleeps {
            drop(hold);
            self.publish_sign_in(self.step_for_login());
            return;
        }
        let started = self.readest().start();
        if lock(&self.shared).sleeps != sleeps {
            drop(hold);
            self.publish_sign_in(self.step_for_login());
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
                    _hold: hold,
                });
                self.publish_sign_in(SignInStep::Code { code: start.user_code, link: start.link, expires });
            }
            Err(e) => {
                drop(hold);
                log::info!("sync: Readest sign-in: {e}");
                self.publish_sign_in(SignInStep::Failed(e));
            }
        }
    }

    /// Cancels a sign-in under way. An approval that already saved its login
    /// leaves it signed in; otherwise the step goes to `SignedIn`/`Idle`
    /// from the saved login.
    pub(super) fn cancel_sign_in_job(&mut self) {
        self.sign_in = None;
        let step = self.step_for_login();
        self.publish_sign_in(step);
    }

    /// Cancels an active sign-in because the device slept, releasing its
    /// Wi-Fi hold; true when one was active.
    pub(super) fn cancel_sign_in_if_slept(&mut self) -> bool {
        let Some(active) = &self.sign_in else { return false };
        if lock(&self.shared).sleeps == active.sleeps {
            return false;
        }
        self.sign_in = None;
        let step = self.step_for_login();
        self.publish_sign_in(step);
        true
    }

    /// A sleep message cancels any active sign-in. Even one whose start
    /// captured the sleep count after it was bumped but before the message
    /// was read.
    pub(super) fn sign_in_sleep(&mut self) {
        if self.sign_in.take().is_some() {
            let step = self.step_for_login();
            self.publish_sign_in(step);
        }
    }

    /// The sign-in's next poll or expiry deadline, when one runs.
    pub(super) fn sign_in_deadline(&self) -> Option<Instant> {
        self.sign_in.as_ref().map(|active| active.next_poll.min(active.expires))
    }

    /// Acts on the sign-in deadline now: expires, polls, or waits.
    pub(super) fn sign_in_due(&mut self) {
        if self.cancel_sign_in_if_slept() {
            return;
        }
        let Some(active) = &self.sign_in else { return };
        let (expires, next_poll) = (active.expires, active.next_poll);
        let now = self.now();
        if now >= expires {
            self.sign_in = None;
            log::info!("sync: Readest sign-in: {}", readest::Error::Expired);
            self.publish_sign_in(SignInStep::Failed(readest::Error::Expired));
            return;
        }
        if now < next_poll {
            return;
        }
        self.poll_sign_in();
    }

    fn poll_sign_in(&mut self) {
        let Some(active) = &self.sign_in else { return };
        let device_code = active.device_code.clone();
        let (interval, expires, sleeps) = (active.interval, active.expires, active.sleeps);
        // Readest gives the key only once: keep it even when the device
        // slept or the code ran out meanwhile, or nobody could revoke it.
        let error = match self.readest().poll(&device_code) {
            Ok(Poll::Approved(login)) => return self.approved(login),
            Ok(Poll::Pending) => None,
            Err(e) => Some(e),
        };
        if lock(&self.shared).sleeps != sleeps {
            self.cancel_sign_in_if_slept();
            return;
        }
        let now = self.now();
        if now >= expires {
            self.sign_in = None;
            log::info!("sync: Readest sign-in: {}", readest::Error::Expired);
            self.publish_sign_in(SignInStep::Failed(readest::Error::Expired));
            return;
        }
        match error {
            None | Some(readest::Error::Network(_) | readest::Error::Status(500..=599)) => {
                if let Some(active) = &mut self.sign_in {
                    active.next_poll = now + interval;
                }
            }
            Some(e) => {
                self.sign_in = None;
                log::info!("sync: Readest sign-in: {e}");
                self.publish_sign_in(SignInStep::Failed(e));
            }
        }
    }

    /// Saves the approved login and ends the sign-in.
    fn approved(&mut self, login: ReadestLogin) {
        // Release Wi-Fi before writing settings.
        self.sign_in = None;
        if (self.hooks.save_readest)(login) {
            log::info!("sync: Readest sign-in succeeded");
            self.publish_sign_in(SignInStep::SignedIn);
            self.after_readest_login();
        } else {
            log::error!("saving the Readest login failed");
            self.publish_sign_in(SignInStep::Failed(readest::Error::Storage));
        }
    }

    /// A login was just saved: scope the state to it as the next job would,
    /// so a due check or pending work isn't held by the old login.
    fn after_readest_login(&mut self) {
        let config = (self.hooks.config)();
        self.rest.take_if(|rest| !rest.allowed(&config));
        if !config.on || !config.has_login() || !self.loaded() {
            return;
        }
        let login = config.login();
        let fingerprint = login.fingerprint();
        if self.state.login != fingerprint || self.last_login.as_ref().is_some_and(|old| *old != login) {
            self.backoff.succeed();
        }
        self.last_login = Some(login.clone());
        if self.state.for_login(&fingerprint) {
            self.save();
        }
        self.highlights_login(&login.account());
        self.drop_untaken(&config);
    }

    /// Signs out of Readest: holds Wi-Fi, revokes `key_id`, and only after
    /// Readest accepts (or says it's already gone, 404) clears the login.
    /// Failures keep the login and put why in the step.
    pub(super) fn sign_out_job(&mut self, key_id: String) {
        self.sign_in = None;
        self.publish_sign_in(SignInStep::SigningOut);
        let config = (self.hooks.config)();
        let hold = match (self.hooks.reach)(super::Trigger::SyncNow, None, config.wifi) {
            Ok(hold) => hold,
            Err(Offline) => {
                let e = readest::Error::Network("no Wi-Fi connection".into());
                log::info!("sync: Readest sign-out: {e}");
                self.publish_sign_in(SignInStep::SignOutFailed(e));
                return;
            }
        };
        let result = self.readest().revoke(&key_id);
        drop(hold);
        match result {
            Ok(()) => {
                let cleared = (self.hooks.save_readest)(ReadestLogin::default());
                if cleared {
                    log::info!("sync: Readest sign-out succeeded");
                    self.rest = None;
                    self.publish_sign_in(SignInStep::Idle);
                } else {
                    log::error!("saving the Readest sign-out failed");
                    self.publish_sign_in(SignInStep::SignOutFailed(readest::Error::Storage));
                }
            }
            Err(e) => {
                log::info!("sync: Readest sign-out: {e}");
                self.publish_sign_in(SignInStep::SignOutFailed(e));
            }
        }
    }
}
