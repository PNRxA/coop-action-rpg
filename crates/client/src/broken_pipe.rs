//! Writing to a connection the other side has closed must be an error, not the end of the game.
//!
//! On Linux and macOS the system answers such a write with SIGPIPE, and whoever has not said otherwise
//! is ended by it: no message, no save. Rust programs say so before `main`; a library that Godot loads
//! has no such beginning, so the host of a world died now and then when the online server went away
//! (smoke stage `lily-away`).

/// Lets a write to a closed connection fail like any other. Leaves a choice of somebody else's alone.
#[cfg(unix)]
#[allow(unsafe_code)]
pub fn survive() {
    // SAFETY: `signal` with one of the two fixed dispositions; no handler of ours ever runs.
    unsafe {
        let before = libc::signal(libc::SIGPIPE, libc::SIG_IGN);
        if before != libc::SIG_DFL && before != libc::SIG_ERR {
            libc::signal(libc::SIGPIPE, before);
        }
    }
}

/// Windows has no such signal.
#[cfg(not(unix))]
pub fn survive() {}

#[cfg(all(test, unix))]
mod tests {
    use std::{
        io::{ErrorKind, IoSlice, Write},
        os::unix::net::UnixStream,
    };

    /// Without `survive` this ends the test program itself.
    #[test]
    #[allow(unsafe_code)]
    fn a_closed_connection_is_an_error() {
        // As in Godot: the test program's own start has chosen "ignore".
        // SAFETY: as above.
        unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
        super::survive();
        let (mut here, there) = UnixStream::pair().unwrap();
        drop(there);
        let e = here
            .write_vectored(&[IoSlice::new(b"a"), IoSlice::new(b"b")])
            .unwrap_err();
        assert_eq!(e.kind(), ErrorKind::BrokenPipe);
    }
}
