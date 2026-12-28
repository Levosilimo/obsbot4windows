use super::*;
use nix::errno::Errno;
use nix::fcntl::{Flock, FlockArg};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::stat::{Mode, umask};
use std::fs::{File, OpenOptions};
use std::net::Shutdown;
use std::os::fd::AsFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener as StdUnixListener, UnixStream};
use std::sync::Arc;

pub struct InstanceLock {
    _lock: Flock<File>,
}

impl InstanceLock {
    pub fn acquire(endpoint: &Path) -> io::Result<InstanceLock> {
        let path = lock_path(endpoint);
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&path)?;
        match Flock::lock(file, FlockArg::LockExclusiveNonblock) {
            Ok(lock) => Ok(InstanceLock { _lock: lock }),
            Err((_, Errno::EWOULDBLOCK)) => Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                format!("another daemon holds {}", path.display()),
            )),
            Err((_, error)) => Err(io::Error::from(error)),
        }
    }
}

pub struct Listener {
    inner: StdUnixListener,
}

impl Listener {
    pub fn bind(endpoint: &Path) -> io::Result<Listener> {
        if UnixStream::connect(endpoint).is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                format!("a daemon is already listening on {}", endpoint.display()),
            ));
        }
        let _ = std::fs::remove_file(endpoint);
        let old = umask(Mode::from_bits_truncate(0o077));
        let listener = StdUnixListener::bind(endpoint);
        umask(old);
        let listener = listener?;
        std::fs::set_permissions(endpoint, std::fs::Permissions::from_mode(0o600))?;
        Ok(Listener { inner: listener })
    }

    pub fn from_unix_listener(listener: StdUnixListener) -> Listener {
        Listener { inner: listener }
    }

    pub fn accept(&self) -> io::Result<Stream> {
        let (stream, _) = self.inner.accept()?;
        Ok(Stream::from_unix(stream))
    }

    pub fn try_clone(&self) -> io::Result<Listener> {
        Ok(Listener {
            inner: self.inner.try_clone()?,
        })
    }
}

#[derive(Clone)]
pub struct Stream {
    inner: Arc<UnixStream>,
}

impl Stream {
    fn from_unix(stream: UnixStream) -> Stream {
        Stream {
            inner: Arc::new(stream),
        }
    }

    pub fn connect(endpoint: &Path) -> io::Result<Stream> {
        Ok(Stream::from_unix(UnixStream::connect(endpoint)?))
    }

    pub fn pair() -> io::Result<(Stream, Stream)> {
        let (a, b) = UnixStream::pair()?;
        Ok((Stream::from_unix(a), Stream::from_unix(b)))
    }

    pub fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        self.inner.shutdown(how)
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.inner.set_read_timeout(timeout)
    }

    pub fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.inner.set_write_timeout(timeout)
    }

    pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
        self.inner.set_nonblocking(nonblocking)
    }

    pub fn peer_closed(&self) -> bool {
        let mut fds = [PollFd::new(self.inner.as_fd(), PollFlags::empty())];
        match poll(&mut fds, PollTimeout::ZERO) {
            Ok(0) => false,
            Ok(_) => fds[0].revents().is_some_and(|flags| {
                flags.intersects(PollFlags::POLLHUP | PollFlags::POLLERR | PollFlags::POLLNVAL)
            }),
            Err(Errno::EINTR) => false,
            Err(_) => true,
        }
    }

    pub fn read(&self, buf: &mut [u8]) -> io::Result<usize> {
        let mut stream = &*self.inner;
        stream.read(buf)
    }

    pub fn write(&self, buf: &[u8]) -> io::Result<usize> {
        let mut stream = &*self.inner;
        stream.write(buf)
    }

    pub fn flush(&self) -> io::Result<()> {
        let mut stream = &*self.inner;
        stream.flush()
    }
}
