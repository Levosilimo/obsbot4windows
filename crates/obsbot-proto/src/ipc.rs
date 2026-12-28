use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const PIPE_ENV: &str = "OBSBOT4WINDOWS_PIPE";
pub const PIPE_NAME: &str = r"\\.\pipe\obsbot4windows";

pub fn endpoint_path() -> Option<PathBuf> {
    #[cfg(unix)]
    {
        crate::socket_path()
    }
    #[cfg(windows)]
    {
        if let Some(path) = std::env::var_os(PIPE_ENV).filter(|path| !path.is_empty()) {
            return Some(PathBuf::from(path));
        }
        Some(PathBuf::from(PIPE_NAME))
    }
}

pub fn lock_path(endpoint: &Path) -> PathBuf {
    let mut path = endpoint.as_os_str().to_owned();
    path.push(".lock");
    PathBuf::from(path)
}

pub struct InstanceLock {
    _inner: platform::InstanceLock,
}

impl InstanceLock {
    pub fn acquire(endpoint: &Path) -> io::Result<InstanceLock> {
        Ok(InstanceLock {
            _inner: platform::InstanceLock::acquire(endpoint)?,
        })
    }
}

pub struct Listener {
    inner: platform::Listener,
}

impl Listener {
    pub fn bind(endpoint: &Path) -> io::Result<Listener> {
        Ok(Listener {
            inner: platform::Listener::bind(endpoint)?,
        })
    }

    pub fn accept(&self) -> io::Result<Stream> {
        Ok(Stream {
            inner: self.inner.accept()?,
        })
    }

    pub fn try_clone(&self) -> io::Result<Listener> {
        Ok(Listener {
            inner: self.inner.try_clone()?,
        })
    }

    #[cfg(unix)]
    pub fn from_unix_listener(listener: std::os::unix::net::UnixListener) -> Listener {
        Listener {
            inner: platform::Listener::from_unix_listener(listener),
        }
    }
}

pub struct Stream {
    inner: platform::Stream,
}

impl Stream {
    pub fn connect(endpoint: &Path) -> io::Result<Stream> {
        Ok(Stream {
            inner: platform::Stream::connect(endpoint)?,
        })
    }

    pub fn pair() -> io::Result<(Stream, Stream)> {
        let (a, b) = platform::Stream::pair()?;
        Ok((Stream { inner: a }, Stream { inner: b }))
    }

    pub fn try_clone(&self) -> io::Result<Stream> {
        Ok(Stream {
            inner: self.inner.clone(),
        })
    }

    pub fn shutdown(&self, how: std::net::Shutdown) -> io::Result<()> {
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
        self.inner.peer_closed()
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(unix)]
#[path = "ipc/platform_unix.rs"]
mod platform;

#[cfg(windows)]
#[path = "ipc/platform_windows.rs"]
mod platform;
