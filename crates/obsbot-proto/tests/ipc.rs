use obsbot_proto::ipc::{InstanceLock, Listener, Stream};
use std::io::{Read, Write};
use std::net::Shutdown;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn endpoint(name: &str) -> PathBuf {
    #[cfg(unix)]
    {
        let path = std::env::temp_dir().join(format!("o4p-ipc-{}-{name}.sock", std::process::id()));
        if path.as_os_str().len() > 100 {
            return PathBuf::from(format!("/tmp/o4p-ipc-{}-{name}.sock", std::process::id()));
        }
        path
    }
    #[cfg(windows)]
    {
        PathBuf::from(format!(
            r"\\.\pipe\obsbot4windows-ipc-test-{name}-{}",
            std::process::id()
        ))
    }
}

fn cleanup(path: &Path) {
    #[cfg(unix)]
    let _ = std::fs::remove_file(path);
    #[cfg(windows)]
    let _ = path;
}

fn eventually(mut check: impl FnMut() -> bool) {
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while !check() {
        assert!(std::time::Instant::now() < until, "timed out");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn byte_framing_crosses_reads_and_writes() {
    let path = endpoint("framing");
    cleanup(&path);
    let listener = Listener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let mut stream = listener.accept().unwrap();
        let mut buf = [0u8; 4];
        stream.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"ping");
        stream.write_all(b"po").unwrap();
        stream.flush().unwrap();
        std::thread::sleep(Duration::from_millis(20));
        stream.write_all(b"ng\n").unwrap();
    });
    let mut client = Stream::connect(&path).unwrap();
    client.write_all(b"pi").unwrap();
    client.write_all(b"ng").unwrap();
    client.flush().unwrap();
    let mut reply = [0u8; 5];
    client.read_exact(&mut reply).unwrap();
    assert_eq!(&reply, b"pong\n");
    server.join().unwrap();
    cleanup(&path);
}

#[test]
fn closed_peer_is_read_as_end_of_stream() {
    let path = endpoint("eof");
    cleanup(&path);
    let listener = Listener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let stream = listener.accept().unwrap();
        let mut buf = [0u8; 1];
        let mut stream = stream;
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream.read(&mut buf).unwrap()
    });
    let client = Stream::connect(&path).unwrap();
    eventually(|| path.exists() || cfg!(windows));
    client.shutdown(Shutdown::Both).unwrap();
    assert_eq!(server.join().unwrap(), 0);
    cleanup(&path);
}

#[test]
fn write_shutdown_is_seen_as_eof_by_peer() {
    let path = endpoint("write-eof");
    cleanup(&path);
    let listener = Listener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let mut stream = listener.accept().unwrap();
        let mut buf = Vec::new();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream.read_to_end(&mut buf).unwrap();
        buf
    });
    let mut client = Stream::connect(&path).unwrap();
    client.write_all(b"last\n").unwrap();
    client.flush().unwrap();
    client.shutdown(Shutdown::Write).unwrap();
    assert_eq!(server.join().unwrap(), b"last\n");
    cleanup(&path);
}

#[test]
fn a_second_instance_lock_is_refused_until_the_first_is_dropped() {
    let path = endpoint("lock");
    cleanup(&path);
    let first = InstanceLock::acquire(&path).unwrap();
    let second_path = path.clone();
    let result = std::thread::spawn(move || match InstanceLock::acquire(&second_path) {
        Ok(lock) => {
            drop(lock);
            Ok(())
        }
        Err(error) => Err(error),
    })
    .join()
    .unwrap();
    let error = result.expect_err("the second lock must be refused");
    assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse);
    drop(first);
    let second = InstanceLock::acquire(&path).unwrap();
    drop(second);
    cleanup(&path);
}

#[test]
fn a_dropped_listener_can_be_rebound_and_a_live_one_cannot() {
    let path = endpoint("stale");
    cleanup(&path);
    let first = Listener::bind(&path).unwrap();
    let error = match Listener::bind(&path) {
        Ok(_) => panic!("a live pipe must not be taken over"),
        Err(error) => error,
    };
    assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse);
    drop(first);
    let second = Listener::bind(&path).unwrap();
    let client = std::thread::spawn({
        let path = path.clone();
        move || Stream::connect(&path).unwrap()
    });
    let accepted = second.accept().unwrap();
    let connected = client.join().unwrap();
    assert!(accepted.try_clone().is_ok());
    drop(connected);
    cleanup(&path);
}

#[test]
fn a_non_pipe_windows_path_is_refused() {
    #[cfg(windows)]
    {
        let error = Listener::bind(Path::new(r"C:\not-a-pipe")).err().unwrap();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    }
    #[cfg(unix)]
    let _ = Path::new("/tmp/not-a-pipe");
}

#[cfg(windows)]
#[test]
fn default_and_env_pipe_paths_match_the_contract() {
    unsafe { std::env::remove_var(obsbot_proto::ipc::PIPE_ENV) };
    let default = PathBuf::from(obsbot_proto::ipc::PIPE_NAME);
    assert_eq!(obsbot_proto::ipc::endpoint_path(), Some(default.clone()));
    assert_eq!(obsbot_proto::socket_path(), Some(default));
    unsafe {
        std::env::set_var(
            obsbot_proto::ipc::PIPE_ENV,
            r"\\.\pipe\obsbot4windows-custom",
        )
    };
    assert_eq!(
        obsbot_proto::ipc::endpoint_path(),
        Some(PathBuf::from(r"\\.\pipe\obsbot4windows-custom"))
    );
    assert_eq!(
        obsbot_proto::socket_path(),
        Some(PathBuf::from(r"\\.\pipe\obsbot4windows-custom"))
    );
    unsafe { std::env::remove_var(obsbot_proto::ipc::PIPE_ENV) };
}

#[cfg(unix)]
#[test]
fn socket_path_resolves_the_env_override_then_xdg_runtime_dir() {
    let old_socket = std::env::var_os(obsbot_proto::SOCKET_ENV);
    let old_runtime = std::env::var_os("XDG_RUNTIME_DIR");
    unsafe {
        std::env::remove_var(obsbot_proto::SOCKET_ENV);
        std::env::set_var("XDG_RUNTIME_DIR", "/tmp/run-user");
    }
    assert_eq!(
        obsbot_proto::socket_path(),
        Some(PathBuf::from("/tmp/run-user/obsbot4linux.sock"))
    );
    unsafe { std::env::set_var(obsbot_proto::SOCKET_ENV, "/tmp/custom.sock") };
    assert_eq!(
        obsbot_proto::socket_path(),
        Some(PathBuf::from("/tmp/custom.sock"))
    );
    unsafe { std::env::set_var(obsbot_proto::SOCKET_ENV, "") };
    assert_eq!(
        obsbot_proto::socket_path(),
        Some(PathBuf::from("/tmp/run-user/obsbot4linux.sock"))
    );
    unsafe { std::env::remove_var("XDG_RUNTIME_DIR") };
    unsafe {
        std::env::remove_var(obsbot_proto::SOCKET_ENV);
        if let Some(value) = old_socket {
            std::env::set_var(obsbot_proto::SOCKET_ENV, value);
        }
        if let Some(value) = old_runtime {
            std::env::set_var("XDG_RUNTIME_DIR", value);
        }
    }
}
