// SPDX-License-Identifier: GPL-3.0-or-later

use crate::lines::{Line, read_line};
use crate::socket;
use obsbot_device::models::fake::FakeBus;
use obsbot_proto::MAX_REQUEST_LINE;
use obsbot_proto::ipc::Stream;
use std::io::{self, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

pub fn control_path(socket: &Path) -> PathBuf {
    let mut p = socket.as_os_str().to_owned();
    p.push(".test");
    PathBuf::from(p)
}

pub fn serve(
    socket: &Path,
    bus: Arc<FakeBus>,
    stop: Arc<AtomicBool>,
) -> io::Result<JoinHandle<()>> {
    let path = control_path(socket);
    let listener = socket::bind_at(&path)?;
    std::thread::Builder::new()
        .name("test-control".into())
        .spawn(move || loop {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            match listener.accept() {
                Ok(stream) => {
                    let bus = bus.clone();
                    let _ = std::thread::Builder::new()
                        .name("test-control conn".into())
                        .spawn(move || answer(stream, &bus));
                }
                Err(error) => {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    eprintln!("obsbot4linuxd: test-control accept: {error}");
                    std::thread::sleep(crate::ACCEPT_BACKOFF);
                }
            }
        })
}

fn answer(stream: Stream, bus: &FakeBus) {
    let Ok(mut write_half) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    while let Ok(Line::Text(line)) = read_line(&mut reader, MAX_REQUEST_LINE) {
        let reply = bus.handle_line(&line);
        if writeln!(write_half, "{reply}").is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use obsbot_device::models::fake::KEYS;
    use obsbot_proto::ipc::Stream;
    use std::io::{BufRead, BufReader, Write};
    use std::sync::atomic::Ordering;

    #[test]
    fn control_lines_reach_the_fake_bus() {
        let socket = crate::test_endpoint("ctl");
        let bus = Arc::new(FakeBus::new(&KEYS).unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let h = serve(&socket, bus.clone(), stop.clone()).unwrap();
        let path = control_path(&socket);
        assert!(path.ends_with("obsbot4linux.sock.test") || cfg!(windows));
        let mut s = Stream::connect(&path).unwrap();
        writeln!(s, "{{\"plug\":\"fake-b\"}}").unwrap();
        writeln!(s, "nonsense").unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let mut a = String::new();
        r.read_line(&mut a).unwrap();
        assert_eq!(a.trim_end(), r#"{"ok":"sn:FAKEB0000002"}"#);
        let mut b = String::new();
        r.read_line(&mut b).unwrap();
        assert!(b.starts_with(r#"{"error":"not JSON"#));
        stop.store(true, Ordering::SeqCst);
        let _ = Stream::connect(&path);
        h.join().unwrap();
        crate::cleanup_endpoint(&socket);
    }
}
