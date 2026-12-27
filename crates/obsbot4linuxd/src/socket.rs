// SPDX-License-Identifier: GPL-3.0-or-later

use obsbot_proto::ipc::{InstanceLock, Listener};
use std::io;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::os::fd::FromRawFd;
#[cfg(unix)]
use std::os::unix::net::UnixListener;

#[cfg(unix)]
const LISTEN_FD: i32 = 3;

pub struct Bound {
    pub listener: Listener,
    pub owned: Option<PathBuf>,
    _lock: InstanceLock,
}

pub fn take_lock(socket: &Path) -> io::Result<InstanceLock> {
    InstanceLock::acquire(socket)
}

#[cfg(unix)]
pub fn activated(listen_pid: Option<&str>, listen_fds: Option<&str>, pid: u32) -> bool {
    let pid_ok = listen_pid.and_then(|p| p.parse::<u32>().ok()) == Some(pid);
    let fds_ok = listen_fds
        .and_then(|n| n.parse::<i32>().ok())
        .is_some_and(|n| n >= 1);
    pid_ok && fds_ok
}

pub fn bind_at(path: &Path) -> io::Result<Listener> {
    Listener::bind(path)
}

pub fn open(socket: &Path) -> io::Result<Bound> {
    let lock = take_lock(socket)?;
    #[cfg(unix)]
    {
        let env = |k: &str| std::env::var(k).ok();
        if activated(
            env("LISTEN_PID").as_deref(),
            env("LISTEN_FDS").as_deref(),
            std::process::id(),
        ) {
            let listener = unsafe { UnixListener::from_raw_fd(LISTEN_FD) };
            return Ok(Bound {
                listener: Listener::from_unix_listener(listener),
                owned: None,
                _lock: lock,
            });
        }
    }
    let listener = Listener::bind(socket)?;
    Ok(Bound {
        listener,
        owned: if cfg!(unix) {
            Some(socket.to_path_buf())
        } else {
            None
        },
        _lock: lock,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use obsbot_proto::ipc::{Listener, Stream};

    fn socket_in(_tag: &str) -> PathBuf {
        crate::test_endpoint(_tag)
    }

    #[test]
    fn a_second_daemon_does_not_take_over_the_socket() {
        let path = socket_in("sock-second");
        let starting = take_lock(&path).unwrap();
        let contender = path.clone();
        let attempt = std::thread::spawn(move || {
            open(&contender).err().map(|error| error.to_string())
        })
        .join()
        .unwrap();
        let err = attempt.expect("the second daemon must be refused");
        assert!(err.contains("another daemon holds"), "{err}");
        #[cfg(unix)]
        assert!(!path.exists(), "the loser creates no socket");
        drop(starting);
        let bound = open(&path).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert_eq!(bound.owned.as_deref(), if cfg!(unix) { Some(path.as_path()) } else { None });
        Stream::connect(&path).unwrap();
        bound.listener.accept().unwrap();
        crate::cleanup_endpoint(&path);
    }

    #[test]
    fn a_stale_socket_is_replaced() {
        let path = socket_in("sock-stale");
        drop(open(&path).unwrap());
        #[cfg(unix)]
        assert!(path.exists(), "the previous socket path remains");
        assert!(Stream::connect(&path).is_err());
        let bound = open(&path).unwrap();
        Stream::connect(&path).unwrap();
        bound.listener.accept().unwrap();
        crate::cleanup_endpoint(&path);
    }

    #[test]
    fn a_listening_socket_is_never_replaced() {
        let path = socket_in("sock-listening");
        let _other = Listener::bind(&path).unwrap();
        let err = open(&path).err().unwrap().to_string();
        assert!(err.contains("already listening"), "{err}");
        crate::cleanup_endpoint(&path);
    }

    #[cfg(unix)]
    #[test]
    fn activation_needs_our_pid_and_at_least_one_fd() {
        assert!(activated(Some("42"), Some("1"), 42));
        assert!(activated(Some("42"), Some("2"), 42));
        assert!(
            !activated(Some("41"), Some("1"), 42),
            "another process's sockets"
        );
        assert!(!activated(Some("42"), Some("0"), 42));
        assert!(!activated(None, Some("1"), 42));
        assert!(!activated(Some("42"), None, 42));
        assert!(!activated(Some("x"), Some("1"), 42));
    }
}
