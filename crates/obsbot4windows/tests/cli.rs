use obsbot_device::models::fake::FakeBus;
use obsbot_proto::ipc::Stream;
use obsbot4linuxd::Config;
use serde_json::Value;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

fn endpoint(name: &str) -> PathBuf {
    #[cfg(unix)]
    {
        let file = format!("o4w-{}-{name}.sock", std::process::id());
        let path = std::env::temp_dir().join(&file);
        if path.as_os_str().len() <= 100 {
            return path;
        }
        PathBuf::from("/tmp").join(file)
    }
    #[cfg(windows)]
    {
        PathBuf::from(format!(
            r"\\.\pipe\obsbot4windows-cli-test-{name}-{}",
            std::process::id()
        ))
    }
}

fn eventually(mut check: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(20);
    while !check() {
        assert!(Instant::now() < until, "timed out");
        thread::sleep(Duration::from_millis(20));
    }
}

fn start_daemon(
    name: &str,
) -> (
    PathBuf,
    Arc<AtomicBool>,
    thread::JoinHandle<std::io::Result<()>>,
) {
    let socket = endpoint(name);
    #[cfg(unix)]
    let _ = std::fs::remove_file(&socket);
    let mut config = Config::new(socket.clone());
    config.fake = Some(Arc::new(
        FakeBus::new(&["fake-a", "fake-b", "unknown"]).expect("the fakes"),
    ));
    let stop = Arc::clone(&config.stop);
    let handle = thread::spawn(move || obsbot4linuxd::run(config));
    eventually(|| Stream::connect(&socket).is_ok());
    (socket, stop, handle)
}

fn stop_daemon(stop: Arc<AtomicBool>, handle: thread::JoinHandle<std::io::Result<()>>) {
    stop.store(true, Ordering::SeqCst);
    handle.join().unwrap().unwrap();
}

fn cli(socket: Option<&Path>, args: &[&str]) -> (u8, String, String) {
    let args: Vec<OsString> = std::iter::once("obsbot4linux")
        .chain(args.iter().copied())
        .map(OsString::from)
        .collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = obsbot4linux::run(
        &args,
        socket.map(Path::to_path_buf),
        false,
        &mut out,
        &mut err,
    );
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn parse(out: &str) -> Value {
    serde_json::from_str(out.trim_end()).unwrap_or_else(|error| panic!("{error}: {out}"))
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Shared {
    fn text(&self) -> String {
        String::from_utf8(
            self.0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        )
        .unwrap()
    }
}

#[test]
fn cli_speaks_every_protocol_command_over_the_local_endpoint() {
    let (socket, stop, daemon) = start_daemon("commands");
    let (code, out, err) = cli(Some(&socket), &["devices", "--json"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(parse(&out)["devices"].as_array().unwrap().len(), 3);

    let (code, out, _) = cli(Some(&socket), &["status", "--device", "fake-a", "--json"]);
    assert_eq!(code, 0);
    let value = parse(&out);
    assert_eq!(value["device"]["id"], "sn:FAKEA0000001");
    assert_eq!(value["state"]["available"], true);

    let (code, out, _) = cli(
        Some(&socket),
        &["get", "led", "--device", "fake-a", "--json"],
    );
    assert_eq!(code, 0);
    assert!(parse(&out)["state"]["led"].is_object());

    let (code, out, _) = cli(
        Some(&socket),
        &["set", "led.brightness=1", "--device", "fake-a", "--json"],
    );
    assert_eq!(code, 0);
    assert!(parse(&out)["rev"].as_u64().is_some());

    let (code, out, _) = cli(
        Some(&socket),
        &["do", "gimbal.stop", "--device", "fake-a", "--json"],
    );
    assert_eq!(code, 0);
    assert!(parse(&out)["rev"].as_u64().is_some());

    let (code, out, _) = cli(Some(&socket), &["describe", "--device", "fake-a", "--json"]);
    assert_eq!(code, 0);
    assert!(parse(&out)["settings"].as_object().unwrap().len() > 4);

    stop_daemon(stop, daemon);
}

#[test]
fn watch_prints_the_hello_reply_and_state_events() {
    let (socket, stop, daemon) = start_daemon("watch");
    let out = Shared::default();
    let mut writer = out.clone();
    let watch_socket = socket.clone();
    let watch = thread::spawn(move || {
        let args: Vec<OsString> = ["obsbot4linux", "watch", "--live", "pose"]
            .iter()
            .map(OsString::from)
            .collect();
        obsbot4linux::run(
            &args,
            Some(watch_socket),
            false,
            &mut writer,
            &mut std::io::sink(),
        )
    });
    eventually(|| out.text().lines().count() >= 1);
    let first = out.text().lines().next().unwrap().to_string();
    let hello = parse(&first);
    assert_eq!(hello["ok"]["protocol"], 2);
    let (code, _, err) = cli(
        Some(&socket),
        &["set", "beacon.color=blue", "--device", "fake-b", "--json"],
    );
    assert_eq!(code, 0, "{err}");
    eventually(|| {
        out.text().lines().skip(1).any(|line| {
            let value = parse(line);
            value["event"] == "state"
                && value["device"] == "sn:FAKEB0000001"
                && value["state"]["beacon"]["color"] == "blue"
        })
    });
    stop_daemon(stop, daemon);
    assert_eq!(watch.join().unwrap(), 4);
}

#[test]
fn cli_errors_are_json_and_keep_the_exit_codes() {
    let missing = endpoint("missing");
    #[cfg(unix)]
    let _ = std::fs::remove_file(&missing);
    let (code, out, err) = cli(Some(&missing), &["status", "--json"]);
    assert_eq!(code, 4);
    assert_eq!(parse(&out)["error"]["code"], "daemon");
    assert!(err.is_empty(), "{err}");

    let (code, out, err) = cli(None, &["get", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(parse(&out)["error"]["code"], "usage");
    assert!(err.is_empty(), "{err}");
}
