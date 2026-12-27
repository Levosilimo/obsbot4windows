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
mod platform {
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
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::net::Shutdown;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, ERROR_IO_PENDING, ERROR_NO_DATA,
        ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE, HANDLE, HLOCAL,
        LocalFree, WAIT_ABANDONED, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED,
        FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
    };
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, NAMED_PIPE_MODE,
        PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
        PIPE_WAIT, PeekNamedPipe, WaitNamedPipeW,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, CreateMutexW, ReleaseMutex, WaitForSingleObject,
    };
    use windows::core::{Error, PCWSTR};

    const PIPE_PREFIX: &str = r"\\.\pipe\";
    static PAIR_COUNTER: AtomicUsize = AtomicUsize::new(1);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn win32_code(error: &Error) -> u32 {
        error.code().0 as u32 & 0xffff
    }

    fn invalid_input(message: &str) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidInput, message)
    }

    fn validate_pipe_path(endpoint: &Path) -> io::Result<String> {
        let Some(text) = endpoint.to_str() else {
            return Err(invalid_input("the named pipe path is not UTF-8"));
        };
        if !text
            .get(..PIPE_PREFIX.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(PIPE_PREFIX))
            || text.len() == PIPE_PREFIX.len()
        {
            return Err(invalid_input(&format!(
                "the named pipe path must start with {PIPE_PREFIX}"
            )));
        }
        Ok(text.to_string())
    }

    fn io_from_code(code: u32, context: &str) -> io::Error {
        let kind = match code {
            2 | 3 => io::ErrorKind::NotFound,
            5 => io::ErrorKind::PermissionDenied,
            231 | 232 => io::ErrorKind::WouldBlock,
            109 | 233 | 995 => io::ErrorKind::BrokenPipe,
            121 => io::ErrorKind::TimedOut,
            87 => io::ErrorKind::InvalidInput,
            _ => io::ErrorKind::Other,
        };
        io::Error::new(kind, format!("{context}: Windows error {code}"))
    }

    fn map_connect_error(error: &Error, endpoint: &Path) -> io::Error {
        let code = win32_code(error);
        io::Error::new(
            io_from_code(code, &format!("cannot connect to {}", endpoint.display())).kind(),
            format!(
                "cannot connect to {}: Windows error {code}",
                endpoint.display()
            ),
        )
    }

    fn lock_name(endpoint: &Path) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in endpoint.to_string_lossy().to_ascii_lowercase().bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!("Local\\obsbot4windows-daemon-{hash:016x}")
    }

    pub struct InstanceLock {
        handle: HANDLE,
    }

    impl InstanceLock {
        pub fn acquire(endpoint: &Path) -> io::Result<InstanceLock> {
            let name = wide(&lock_name(endpoint));
            let handle = unsafe { CreateMutexW(None, false, PCWSTR::from_raw(name.as_ptr())) }
                .map_err(|error| {
                    io::Error::other(format!("cannot create the daemon lock: {error}"))
                })?;
            let wait = unsafe { WaitForSingleObject(handle, 0) };
            if wait == WAIT_OBJECT_0 || wait == WAIT_ABANDONED {
                return Ok(InstanceLock { handle });
            }
            let _ = unsafe { CloseHandle(handle) };
            if wait == WAIT_TIMEOUT {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    format!("another daemon holds {}", endpoint.display()),
                ));
            }
            Err(io::Error::other(format!(
                "waiting for the daemon lock returned {wait:?}"
            )))
        }
    }

    impl Drop for InstanceLock {
        fn drop(&mut self) {
            let _ = unsafe { ReleaseMutex(self.handle) };
            let _ = unsafe { CloseHandle(self.handle) };
        }
    }

    struct Event(HANDLE);

    impl Event {
        fn new() -> io::Result<Event> {
            let handle = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
                .map_err(|error| io::Error::other(format!("{error}")))?;
            Ok(Event(handle))
        }

        fn handle(&self) -> HANDLE {
            self.0
        }
    }

    impl Drop for Event {
        fn drop(&mut self) {
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    fn security_attributes() -> io::Result<(SECURITY_ATTRIBUTES, PSECURITY_DESCRIPTOR)> {
        let sddl = wide("D:P(A;;GA;;;OW)(A;;GA;;;SY)");
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR::from_raw(sddl.as_ptr()),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
        }
        .map_err(|error| {
            io::Error::other(format!(
                "cannot build the pipe security descriptor: {error}"
            ))
        })?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        Ok((attributes, descriptor))
    }

    fn create_pipe(endpoint: &Path, first: bool) -> io::Result<HANDLE> {
        let name = validate_pipe_path(endpoint)?;
        let name = wide(&name);
        let (attributes, descriptor) = security_attributes()?;
        let mut flags = PIPE_ACCESS_DUPLEX.0 | FILE_FLAG_OVERLAPPED.0;
        if first {
            flags |= FILE_FLAG_FIRST_PIPE_INSTANCE.0;
        }
        let pipe_mode = NAMED_PIPE_MODE(
            PIPE_TYPE_BYTE.0 | PIPE_READMODE_BYTE.0 | PIPE_WAIT.0 | PIPE_REJECT_REMOTE_CLIENTS.0,
        );
        let handle = unsafe {
            CreateNamedPipeW(
                PCWSTR::from_raw(name.as_ptr()),
                FILE_FLAGS_AND_ATTRIBUTES(flags),
                pipe_mode,
                PIPE_UNLIMITED_INSTANCES,
                65_536,
                65_536,
                0,
                Some(&attributes),
            )
        };
        let error = if handle.is_invalid() {
            Some(Error::from_thread())
        } else {
            None
        };
        let _ = unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
        match error {
            None => Ok(handle),
            Some(error) => {
                let code = win32_code(&error);
                if code == ERROR_ACCESS_DENIED.0 || code == ERROR_PIPE_BUSY.0 {
                    Err(io::Error::new(
                        io::ErrorKind::AddrInUse,
                        format!("a daemon is already listening on {}", endpoint.display()),
                    ))
                } else if code == ERROR_INVALID_PARAMETER.0 {
                    Err(invalid_input(&format!(
                        "invalid named pipe path {}: Windows error {code}",
                        endpoint.display()
                    )))
                } else {
                    Err(io_from_code(
                        code,
                        &format!("cannot bind {}", endpoint.display()),
                    ))
                }
            }
        }
    }

    fn complete_io(
        handle: HANDLE,
        event: &Event,
        overlapped: &mut OVERLAPPED,
        timeout_ms: u32,
        cancel_kind: io::ErrorKind,
    ) -> io::Result<u32> {
        let wait = unsafe { WaitForSingleObject(event.handle(), timeout_ms) };
        if wait == WAIT_OBJECT_0 {
            let mut transferred = 0u32;
            unsafe { GetOverlappedResult(handle, overlapped, &mut transferred, false) }
                .map_err(|error| io_from_code(win32_code(&error), "overlapped operation"))?;
            return Ok(transferred);
        }
        if wait == WAIT_TIMEOUT {
            let cancelled = unsafe { CancelIoEx(handle, Some(overlapped)) };
            if cancelled.is_err() {
                let mut transferred = 0u32;
                if unsafe { GetOverlappedResult(handle, overlapped, &mut transferred, false) }
                    .is_ok()
                {
                    return Ok(transferred);
                }
            }
            let _ = unsafe { WaitForSingleObject(event.handle(), u32::MAX) };
            let mut transferred = 0u32;
            let _ = unsafe { GetOverlappedResult(handle, overlapped, &mut transferred, false) };
            return Err(io::Error::new(cancel_kind, "the pipe operation timed out"));
        }
        if wait == WAIT_FAILED {
            let error = Error::from_thread();
            let _ = unsafe { CancelIoEx(handle, Some(overlapped)) };
            let _ = unsafe { WaitForSingleObject(event.handle(), u32::MAX) };
            return Err(io::Error::other(format!(
                "waiting for the pipe operation failed: {error}"
            )));
        }
        let _ = unsafe { CancelIoEx(handle, Some(overlapped)) };
        Err(io::Error::other(format!(
            "waiting for the pipe operation returned {wait:?}"
        )))
    }

    pub struct Listener {
        shared: Arc<ListenerShared>,
    }

    struct ListenerShared {
        endpoint: PathBuf,
        pending: Mutex<Option<HANDLE>>,
    }

    unsafe impl Send for ListenerShared {}
    unsafe impl Sync for ListenerShared {}

    impl Drop for ListenerShared {
        fn drop(&mut self) {
            let pending = self
                .pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            if let Some(handle) = pending {
                let _ = unsafe { CloseHandle(handle) };
            }
        }
    }

    impl Listener {
        pub fn bind(endpoint: &Path) -> io::Result<Listener> {
            validate_pipe_path(endpoint)?;
            let pending = create_pipe(endpoint, true)?;
            Ok(Listener {
                shared: Arc::new(ListenerShared {
                    endpoint: endpoint.to_path_buf(),
                    pending: Mutex::new(Some(pending)),
                }),
            })
        }

        fn take_pending(&self) -> io::Result<HANDLE> {
            let mut pending = self
                .shared
                .pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            match pending.take() {
                Some(handle) => Ok(handle),
                None => create_pipe(&self.shared.endpoint, false),
            }
        }

        fn store_pending(&self, handle: HANDLE) {
            let mut pending = self
                .shared
                .pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *pending = Some(handle);
        }

        pub fn accept(&self) -> io::Result<Stream> {
            let handle = self.take_pending()?;
            if let Ok(next) = create_pipe(&self.shared.endpoint, false) {
                self.store_pending(next);
            }
            if let Err(error) = connect_pipe(handle) {
                let _ = unsafe { CloseHandle(handle) };
                return Err(error);
            }
            Ok(Stream::new(handle, Side::Server))
        }

        pub fn try_clone(&self) -> io::Result<Listener> {
            Ok(Listener {
                shared: Arc::clone(&self.shared),
            })
        }
    }

    fn connect_pipe(handle: HANDLE) -> io::Result<()> {
        let event = Event::new()?;
        let mut overlapped = OVERLAPPED {
            hEvent: event.handle(),
            ..Default::default()
        };
        let result = unsafe { ConnectNamedPipe(handle, Some(&mut overlapped)) };
        match result {
            Ok(()) => Ok(()),
            Err(error) => {
                let code = win32_code(&error);
                if code == ERROR_PIPE_CONNECTED.0 || code == ERROR_NO_DATA.0 {
                    return Ok(());
                }
                if code != ERROR_IO_PENDING.0 {
                    return Err(io_from_code(code, "connecting a named pipe"));
                }
                let wait = unsafe { WaitForSingleObject(event.handle(), u32::MAX) };
                if wait != WAIT_OBJECT_0 {
                    let _ = unsafe { CancelIoEx(handle, Some(&overlapped)) };
                    return Err(io::Error::other(format!(
                        "waiting for a pipe client returned {wait:?}"
                    )));
                }
                let mut transferred = 0u32;
                unsafe { GetOverlappedResult(handle, &overlapped, &mut transferred, false) }
                    .map_err(|error| {
                        let code = win32_code(&error);
                        if code == ERROR_PIPE_CONNECTED.0 || code == ERROR_NO_DATA.0 {
                            io::Error::other("")
                        } else {
                            io_from_code(code, "connecting a named pipe")
                        }
                    })
                    .or_else(|error| {
                        if error.kind() == io::ErrorKind::Other && error.to_string().is_empty() {
                            Ok(())
                        } else {
                            Err(error)
                        }
                    })?;
                Ok(())
            }
        }
    }

    fn open_client(endpoint: &Path) -> io::Result<HANDLE> {
        let text = validate_pipe_path(endpoint)?;
        let name = wide(&text);
        let until = std::time::Instant::now() + Duration::from_millis(500);
        loop {
            let result = unsafe {
                CreateFileW(
                    PCWSTR::from_raw(name.as_ptr()),
                    GENERIC_READ.0 | GENERIC_WRITE.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED,
                    None,
                )
            };
            match result {
                Ok(handle) => return Ok(handle),
                Err(error)
                    if win32_code(&error) == ERROR_PIPE_BUSY.0
                        && std::time::Instant::now() < until =>
                {
                    let remaining = until
                        .saturating_duration_since(std::time::Instant::now())
                        .as_millis()
                        .min(50) as u32;
                    let _ = unsafe {
                        WaitNamedPipeW(PCWSTR::from_raw(name.as_ptr()), remaining.max(1))
                    };
                }
                Err(error) => return Err(map_connect_error(&error, endpoint)),
            }
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Side {
        Server,
        Client,
    }

    struct WinInner {
        handle: Mutex<Option<HANDLE>>,
        side: Side,
        read_timeout_ms: AtomicU64,
        write_timeout_ms: AtomicU64,
        nonblocking: AtomicBool,
        shut: AtomicBool,
    }

    unsafe impl Send for WinInner {}
    unsafe impl Sync for WinInner {}

    impl Drop for WinInner {
        fn drop(&mut self) {
            let handle = self
                .handle
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            if let Some(handle) = handle {
                let _ = unsafe { CloseHandle(handle) };
            }
        }
    }

    pub struct Stream {
        inner: Arc<WinInner>,
    }

    impl Clone for Stream {
        fn clone(&self) -> Stream {
            Stream {
                inner: Arc::clone(&self.inner),
            }
        }
    }

    impl Stream {
        fn new(handle: HANDLE, side: Side) -> Stream {
            Stream {
                inner: Arc::new(WinInner {
                    handle: Mutex::new(Some(handle)),
                    side,
                    read_timeout_ms: AtomicU64::new(u64::MAX),
                    write_timeout_ms: AtomicU64::new(u64::MAX),
                    nonblocking: AtomicBool::new(false),
                    shut: AtomicBool::new(false),
                }),
            }
        }

        pub fn connect(endpoint: &Path) -> io::Result<Stream> {
            let handle = open_client(endpoint)?;
            Ok(Stream::new(handle, Side::Client))
        }

        pub fn pair() -> io::Result<(Stream, Stream)> {
            let id = PAIR_COUNTER.fetch_add(1, Ordering::SeqCst);
            let endpoint = PathBuf::from(format!(
                r"\\.\pipe\obsbot4windows-pair-{}-{id}",
                std::process::id()
            ));
            let server = create_pipe(&endpoint, true)?;
            let raw = server.0 as usize;
            let server_thread = std::thread::spawn(move || {
                let handle = HANDLE(raw as *mut std::ffi::c_void);
                (connect_pipe(handle), raw)
            });
            let until = std::time::Instant::now() + Duration::from_secs(2);
            let client = loop {
                match open_client(&endpoint) {
                    Ok(handle) => break Some(handle),
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::NotFound
                        ) && std::time::Instant::now() < until =>
                    {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break None,
                }
            };
            let server_result = server_thread.join().expect("the pipe pair thread");
            if let Err(error) = server_result.0 {
                if let Some(handle) = client {
                    let _ = unsafe { CloseHandle(handle) };
                }
                return Err(error);
            }
            let server = HANDLE(server_result.1 as *mut std::ffi::c_void);
            let client =
                client.ok_or_else(|| io::Error::other("cannot open the pipe pair client"))?;
            Ok((
                Stream::new(client, Side::Client),
                Stream::new(server, Side::Server),
            ))
        }

        pub fn shutdown(&self, how: Shutdown) -> io::Result<()> {
            let _ = how;
            self.inner.shut.store(true, Ordering::SeqCst);
            let handle = self
                .inner
                .handle
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            if let Some(handle) = handle {
                if self.inner.side == Side::Server {
                    let _ = unsafe { DisconnectNamedPipe(handle) };
                }
                let _ = unsafe { CancelIoEx(handle, None) };
                let _ = unsafe { CloseHandle(handle) };
            }
            Ok(())
        }

        pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
            let millis = timeout.map_or(u64::MAX, |duration| {
                duration.as_millis().min(u128::from(u64::MAX - 1)) as u64
            });
            self.inner.read_timeout_ms.store(millis, Ordering::SeqCst);
            Ok(())
        }

        pub fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
            let millis = timeout.map_or(u64::MAX, |duration| {
                duration.as_millis().min(u128::from(u64::MAX - 1)) as u64
            });
            self.inner.write_timeout_ms.store(millis, Ordering::SeqCst);
            Ok(())
        }

        pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
            self.inner.nonblocking.store(nonblocking, Ordering::SeqCst);
            Ok(())
        }

        pub fn peer_closed(&self) -> bool {
            if self.inner.shut.load(Ordering::SeqCst) {
                return true;
            }
            if self.inner.side == Side::Client {
                return false;
            }
            let handle = self
                .inner
                .handle
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let Some(handle) = *handle else {
                return true;
            };
            match unsafe { PeekNamedPipe(handle, None, 0, None, None, None) } {
                Ok(()) => false,
                Err(error) => matches!(win32_code(&error), 109 | 232 | 233 | 995),
            }
        }

        pub fn read(&self, buf: &mut [u8]) -> io::Result<usize> {
            if self.inner.shut.load(Ordering::SeqCst) {
                return Ok(0);
            }
            if buf.is_empty() {
                return Ok(0);
            }
            let handle = {
                let guard = self
                    .inner
                    .handle
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                match *guard {
                    Some(handle) => handle,
                    None => return Ok(0),
                }
            };
            let event = Event::new()?;
            let mut overlapped = OVERLAPPED {
                hEvent: event.handle(),
                ..Default::default()
            };
            let result = unsafe { ReadFile(handle, Some(buf), None, Some(&mut overlapped)) };
            match result {
                Ok(()) => {
                    let mut transferred = 0u32;
                    let completed = unsafe {
                        GetOverlappedResult(handle, &overlapped, &mut transferred, false)
                    };
                    match completed {
                        Ok(()) => Ok(transferred as usize),
                        Err(error) => match_read_failure(error),
                    }
                }
                Err(error) if win32_code(&error) == ERROR_IO_PENDING.0 => {
                    let nonblocking = self.inner.nonblocking.load(Ordering::SeqCst);
                    let timeout = if nonblocking {
                        0
                    } else {
                        let millis = self.inner.read_timeout_ms.load(Ordering::SeqCst);
                        if millis == u64::MAX {
                            u32::MAX
                        } else {
                            millis.min(u64::from(u32::MAX - 1)) as u32
                        }
                    };
                    let kind = if nonblocking {
                        io::ErrorKind::WouldBlock
                    } else {
                        io::ErrorKind::TimedOut
                    };
                    match complete_io(handle, &event, &mut overlapped, timeout, kind) {
                        Ok(count) => Ok(count as usize),
                        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(0),
                        Err(error) => Err(error),
                    }
                }
                Err(error) => match_read_failure(error),
            }
        }

        pub fn write(&self, buf: &[u8]) -> io::Result<usize> {
            if self.inner.shut.load(Ordering::SeqCst) {
                return Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "the named pipe is shut down",
                ));
            }
            if buf.is_empty() {
                return Ok(0);
            }
            let handle = {
                let guard = self
                    .inner
                    .handle
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                match *guard {
                    Some(handle) => handle,
                    None => {
                        return Err(io::Error::new(
                            io::ErrorKind::BrokenPipe,
                            "the named pipe is shut down",
                        ));
                    }
                }
            };
            let event = Event::new()?;
            let mut overlapped = OVERLAPPED {
                hEvent: event.handle(),
                ..Default::default()
            };
            let result = unsafe { WriteFile(handle, Some(buf), None, Some(&mut overlapped)) };
            match result {
                Ok(()) => {
                    let mut transferred = 0u32;
                    unsafe { GetOverlappedResult(handle, &overlapped, &mut transferred, false) }
                        .map_err(map_write_error)?;
                    Ok(transferred as usize)
                }
                Err(error) if win32_code(&error) == ERROR_IO_PENDING.0 => {
                    let millis = self.inner.write_timeout_ms.load(Ordering::SeqCst);
                    let timeout = if millis == u64::MAX {
                        u32::MAX
                    } else {
                        millis.min(u64::from(u32::MAX - 1)) as u32
                    };
                    complete_io(
                        handle,
                        &event,
                        &mut overlapped,
                        timeout,
                        io::ErrorKind::TimedOut,
                    )
                    .map(|count| count as usize)
                }
                Err(error) => Err(map_write_error(error)),
            }
        }

        pub fn flush(&self) -> io::Result<()> {
            Ok(())
        }
    }

    fn match_read_failure(error: Error) -> io::Result<usize> {
        let code = win32_code(&error);
        match code {
            109 | 232 | 233 => Ok(0),
            995 => Err(io::Error::new(
                io::ErrorKind::ConnectionAborted,
                "the pipe read was aborted",
            )),
            _ => Err(io_from_code(code, "reading a named pipe")),
        }
    }

    fn map_write_error(error: Error) -> io::Error {
        let code = win32_code(&error);
        if matches!(code, 109 | 232 | 233) {
            io::Error::new(io::ErrorKind::BrokenPipe, format!("Windows error {code}"))
        } else if code == 995 {
            io::Error::new(io::ErrorKind::BrokenPipe, "the pipe write was aborted")
        } else {
            io_from_code(code, "writing a named pipe")
        }
    }
}
