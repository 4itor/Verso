//! What an e-ink backend's event loop stands on: the quit flag the signal
//! handler sets, the wake `eventfd` that background threads and the handler
//! write to (`Waker`), and the `poll(2)` helpers. The backend owns the rest
//! of its loop (which fds, which queues); this is the shared part.

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::Instant;

use super::super::Waker;

/// Set by SIGINT/SIGTERM/SIGHUP, so we can shut down cleanly.
static QUIT: AtomicBool = AtomicBool::new(false);

/// A copy of the wake eventfd that the signal handler writes to, so a signal
/// landing between the `QUIT` check and `poll` still ends the wait. -1 until
/// the eventfd exists; the copy is never closed, so a late signal can't write
/// into a reused descriptor.
static SIGNAL_WAKE_FD: AtomicI32 = AtomicI32::new(-1);

extern "C" fn on_signal(_: libc::c_int) {
    QUIT.store(true, Ordering::Relaxed);
    let fd = SIGNAL_WAKE_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        // SAFETY: write(2) is async-signal-safe; errno is put back for the
        // interrupted code.
        unsafe {
            let errno = libc::__errno_location();
            let saved = *errno;
            let one = 1u64;
            libc::write(fd, (&one as *const u64).cast(), 8);
            *errno = saved;
        }
    }
}

pub fn install_signal_handlers() {
    // SAFETY: the handler only stores to an atomic and writes the wake eventfd,
    // both async-signal-safe. No SA_RESTART, so a blocking poll() returns EINTR
    // and we notice the flag; the eventfd covers a signal just before poll.
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = on_signal as *const () as usize;
        libc::sigemptyset(&mut sa.sa_mask);
        for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
    }
}

/// True once if a quit signal arrived. A failed persistence barrier can refuse
/// the exit; consuming the request once keeps input usable so the user can retry.
pub fn take_quit() -> bool {
    QUIT.swap(false, Ordering::Relaxed)
}

/// The wake eventfd, with the signal handler's copy of it registered.
pub fn new_wake_fd() -> io::Result<Arc<OwnedFd>> {
    // SAFETY: a fresh eventfd, owned from here on.
    let fd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fd` is valid and owned by nobody else.
    let owned = Arc::new(unsafe { OwnedFd::from_raw_fd(fd) });
    // SAFETY: duplicates a live descriptor; the copy is kept on purpose (see `SIGNAL_WAKE_FD`).
    let signal_fd = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 0) };
    if signal_fd >= 0 {
        SIGNAL_WAKE_FD.store(signal_fd, Ordering::Relaxed);
    }
    Ok(owned)
}

pub fn fd_waker(fd: Arc<OwnedFd>) -> Waker {
    Waker::new(move || {
        let one = 1u64;
        // SAFETY: writes 8 bytes from a live local to a live eventfd.
        unsafe {
            libc::write(fd.as_raw_fd(), (&one as *const u64).cast(), 8);
        }
    })
}

/// Reads and clears the eventfd's counter: how many wakes since the last read.
pub fn drain_wake(fd: RawFd) -> u64 {
    let mut value = 0u64;
    // SAFETY: reads 8 bytes into a live local.
    unsafe {
        libc::read(fd, (&mut value as *mut u64).cast(), 8);
    }
    value
}

/// Milliseconds until `deadline` for `poll`: -1 for none, rounded up so we
/// don't spin just short of it.
pub fn wait_ms(deadline: Option<Instant>) -> i32 {
    match deadline {
        None => -1,
        Some(d) => d.saturating_duration_since(Instant::now()).as_micros().div_ceil(1000).min(i32::MAX as u128) as i32,
    }
}

/// The poll flags of a descriptor that failed: it stays ready, so a loop
/// that doesn't drop it spins.
pub const POLL_FAILED: i16 = libc::POLLERR | libc::POLLHUP | libc::POLLNVAL;

/// Polls `fds` for input, filling `pfds` (kept by the caller to reuse its
/// allocation) in the same order. `Ok(None)` means a signal interrupted the
/// wait (the caller checks `take_quit` at the top of its loop); `Ok(Some(n))`
/// is the ready count.
pub fn poll_fds(
    pfds: &mut Vec<libc::pollfd>,
    fds: impl IntoIterator<Item = RawFd>,
    wait_ms: i32,
) -> io::Result<Option<usize>> {
    pfds.clear();
    pfds.extend(fds.into_iter().map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }));
    // SAFETY: initialized pollfds backed by live file descriptors.
    let rc = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, wait_ms) };
    if rc < 0 {
        let err = io::Error::last_os_error();
        return if err.kind() == io::ErrorKind::Interrupted { Ok(None) } else { Err(err) };
    }
    Ok(Some(rc as usize))
}
