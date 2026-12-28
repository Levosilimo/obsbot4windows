use obsbot_device::models::fake::{FakeBus, KNOWN, is_known};
use obsbot_proto::client::{Client, ClientError, Incoming};
use obsbot_proto::ipc::Stream;
use obsbot_proto::{Device, Event, Hello, HelloOk, Patch, State};
use obsbot4linuxd::Config;
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const CLIENT_NAME: &str = concat!("obsbot4windows-gui ", env!("CARGO_PKG_VERSION"));
const DEFAULT_FAKE: &str = "fake-a,fake-b,unknown";
const START_TIMEOUT: Duration = Duration::from_secs(5);
const RETRY_DELAY: Duration = Duration::from_millis(250);
const LIVE_TOPICS: [&str; 3] = ["pose", "target", "auto"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BridgeError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rev: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applied: Option<Box<Vec<String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<Box<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supported: Option<Box<Vec<u32>>>,
}

impl BridgeError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        BridgeError {
            code: code.to_string(),
            message: message.into(),
            rev: None,
            applied: None,
            failed: None,
            supported: None,
        }
    }
}

impl From<ClientError> for BridgeError {
    fn from(error: ClientError) -> Self {
        match error {
            ClientError::Refused(body) => BridgeError {
                code: body.code.as_str().to_string(),
                message: body.message,
                rev: body.rev,
                applied: body.applied.map(Box::new),
                failed: body.failed.map(Into::into),
                supported: body.supported.map(Box::new),
            },
            ClientError::NoSocketPath => {
                BridgeError::new("daemon", "no obsbot4windows endpoint is configured")
            }
            ClientError::Connect { path, source } => BridgeError::new(
                "daemon",
                format!(
                    "cannot connect to the daemon at {}: {source}",
                    path.display()
                ),
            ),
            ClientError::Disconnected(Some(source)) => {
                BridgeError::new("daemon", format!("the daemon connection failed: {source}"))
            }
            ClientError::Disconnected(None) => {
                BridgeError::new("daemon", "the daemon closed the connection")
            }
            ClientError::Timeout => BridgeError::new("daemon", "the daemon did not reply in time"),
            ClientError::OldDaemon => {
                BridgeError::new("protocol", "the daemon is older than protocol 2")
            }
            ClientError::Protocol { supported, .. } => BridgeError {
                code: "protocol".into(),
                message: format!("the daemon speaks protocol {supported:?}, not 2"),
                rev: None,
                applied: None,
                failed: None,
                supported: Some(Box::new(supported)),
            },
            ClientError::Malformed(message) => BridgeError::new(
                "internal",
                format!("the daemon sent an unreadable message: {message}"),
            ),
            ClientError::NotAnObject => {
                BridgeError::new("invalid", "action parameters must be a JSON object")
            }
            other => BridgeError::new("internal", other.to_string()),
        }
    }
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for BridgeError {}

#[derive(Debug, Serialize)]
pub struct StateReply {
    pub rev: u64,
    pub state: State,
}

#[derive(Debug, Serialize)]
pub struct CommandReply {
    pub rev: u64,
    pub result: Option<Value>,
    pub state: Option<State>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BridgeEvent {
    Connected {
        hello: HelloOk,
    },
    State {
        device: String,
        rev: u64,
        state: State,
    },
    Devices {
        devices: Vec<Device>,
    },
    Disconnected {
        message: String,
    },
}

pub struct EmbeddedDaemon {
    stop: Arc<AtomicBool>,
    handle: Mutex<Option<JoinHandle<std::io::Result<()>>>>,
}

impl EmbeddedDaemon {
    fn start(endpoint: &Path, fake: Option<Vec<String>>) -> Result<Self, BridgeError> {
        let mut config = Config::new(endpoint.to_path_buf());
        if let Some(models) = fake {
            let keys: Vec<&str> = models.iter().map(String::as_str).collect();
            let bus = FakeBus::new(&keys)
                .map_err(|error| BridgeError::new("invalid", error.to_string()))?;
            config.fake = Some(Arc::new(bus));
        }
        let stop = config.stop.clone();
        let mut handle = Some(
            thread::Builder::new()
                .name("obsbot-embedded-daemon".into())
                .spawn(move || obsbot4linuxd::run(config))
                .map_err(|error| {
                    BridgeError::new("daemon", format!("cannot start the daemon thread: {error}"))
                })?,
        );
        let until = Instant::now() + START_TIMEOUT;
        while Instant::now() < until {
            if handle.as_ref().is_some_and(JoinHandle::is_finished) {
                let result = handle.take().map(JoinHandle::join);
                return Err(match result {
                    Some(Ok(Ok(()))) => {
                        BridgeError::new("daemon", "the embedded daemon stopped before listening")
                    }
                    Some(Ok(Err(error))) => BridgeError::new("daemon", error.to_string()),
                    _ => BridgeError::new("daemon", "the embedded daemon panicked"),
                });
            }
            if Stream::connect(endpoint).is_ok() {
                return Ok(EmbeddedDaemon {
                    stop,
                    handle: Mutex::new(handle),
                });
            }
            thread::sleep(Duration::from_millis(25));
        }
        stop.store(true, Ordering::SeqCst);
        if let Some(handle) = handle.take() {
            let _ = handle.join();
        }
        Err(BridgeError::new(
            "daemon",
            format!(
                "the embedded daemon did not listen on {}",
                endpoint.display()
            ),
        ))
    }
}

impl EmbeddedDaemon {
    fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        let handle = match self.handle.lock() {
            Ok(mut guard) => guard.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        };
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }
}

impl Drop for EmbeddedDaemon {
    fn drop(&mut self) {
        self.stop();
    }
}

pub struct DesktopBridge {
    endpoint: PathBuf,
    embedded: Option<EmbeddedDaemon>,
}

impl DesktopBridge {
    pub fn new(endpoint: PathBuf, fake: Option<Vec<String>>) -> Result<Self, BridgeError> {
        let embedded = if Stream::connect(&endpoint).is_ok() {
            None
        } else {
            Some(EmbeddedDaemon::start(&endpoint, fake)?)
        };
        Ok(DesktopBridge { endpoint, embedded })
    }

    pub fn endpoint(&self) -> &Path {
        &self.endpoint
    }

    pub fn owns_daemon(&self) -> bool {
        self.embedded.is_some()
    }

    pub fn stop_embedded(&self) {
        if let Some(embedded) = &self.embedded {
            embedded.stop();
        }
    }

    fn client(&self) -> Result<Client, BridgeError> {
        Client::connect_to(&self.endpoint, Hello::new(CLIENT_NAME)).map_err(BridgeError::from)
    }

    pub fn hello(&self) -> Result<HelloOk, BridgeError> {
        Ok(self.client()?.hello().clone())
    }

    pub fn get(&self, device: &str, paths: Option<Vec<String>>) -> Result<StateReply, BridgeError> {
        let mut client = self.client()?;
        let borrowed: Option<Vec<&str>> = paths
            .as_ref()
            .map(|items| items.iter().map(String::as_str).collect());
        let (rev, state) = client
            .get(device, borrowed.as_deref())
            .map_err(BridgeError::from)?;
        Ok(StateReply { rev, state })
    }

    pub fn set(&self, device: &str, path: &str, value: Value) -> Result<CommandReply, BridgeError> {
        let mut client = self.client()?;
        let patch = Patch::new().leaf(path, value);
        let rev = client.set(device, patch).map_err(BridgeError::from)?;
        let state = client.get(device, None).ok().map(|(_, state)| state);
        Ok(CommandReply {
            rev,
            result: None,
            state,
        })
    }

    pub fn act(
        &self,
        device: &str,
        action: &str,
        params: Value,
    ) -> Result<CommandReply, BridgeError> {
        let mut client = self.client()?;
        let (rev, result) = client
            .act(device, action, params)
            .map_err(BridgeError::from)?;
        let state = client.get(device, None).ok().map(|(_, state)| state);
        Ok(CommandReply {
            rev,
            result: result.map(Value::Object),
            state,
        })
    }
}

pub fn watch_hello() -> Hello {
    Hello::new(CLIENT_NAME).subscribe(true).live(&LIVE_TOPICS)
}

pub fn watch_endpoint(endpoint: PathBuf, stop: Arc<AtomicBool>, mut emit: impl FnMut(BridgeEvent)) {
    let mut reported_down = false;
    while !stop.load(Ordering::SeqCst) {
        match Client::subscribe_to(&endpoint, watch_hello()) {
            Ok((hello, _sender, mut receiver)) => {
                reported_down = false;
                emit(BridgeEvent::Connected { hello });
                loop {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Some(item) = receiver.recv_timeout(Duration::from_millis(100)) else {
                        continue;
                    };
                    match item {
                        Ok(Incoming::Event(Event::State { device, rev, state })) => {
                            emit(BridgeEvent::State { device, rev, state });
                        }
                        Ok(Incoming::Event(Event::Devices { devices })) => {
                            emit(BridgeEvent::Devices { devices });
                        }
                        Ok(Incoming::Event(_)) => {}
                        Ok(Incoming::Reply { .. }) => {}
                        Ok(_) => {}
                        Err(error) => {
                            emit(BridgeEvent::Disconnected {
                                message: error.to_string(),
                            });
                            reported_down = true;
                            break;
                        }
                    }
                }
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                if !reported_down {
                    emit(BridgeEvent::Disconnected {
                        message: "the daemon closed the connection".into(),
                    });
                }
            }
            Err(error) => {
                if !reported_down {
                    emit(BridgeEvent::Disconnected {
                        message: error.to_string(),
                    });
                    reported_down = true;
                }
            }
        }
        if !stop.load(Ordering::SeqCst) {
            thread::sleep(RETRY_DELAY);
        }
    }
}

pub fn parse_fake_args(args: &[String]) -> Result<Option<Vec<String>>, String> {
    let mut fake = None;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--fake" {
            if fake.is_some() {
                return Err("--fake was given twice".into());
            }
            let value = match args.get(index + 1) {
                Some(next) if !next.starts_with('-') => {
                    index += 1;
                    next.clone()
                }
                _ => DEFAULT_FAKE.to_string(),
            };
            fake = Some(parse_fake_models(&value)?);
        } else if let Some(value) = arg.strip_prefix("--fake=") {
            if fake.is_some() {
                return Err("--fake was given twice".into());
            }
            fake = Some(parse_fake_models(value)?);
        }
        index += 1;
    }
    Ok(fake)
}

fn parse_fake_models(value: &str) -> Result<Vec<String>, String> {
    let models: Vec<String> = value
        .split(',')
        .map(|part| part.trim().to_string())
        .collect();
    if let Some(bad) = models.iter().find(|model| !is_known(model)) {
        return Err(format!(
            "unknown fake model {bad:?}; known models: {}",
            KNOWN.join(", ")
        ));
    }
    Ok(models)
}

#[cfg(test)]
mod tests {
    use super::*;
    use obsbot_proto::client::Client;
    use obsbot_proto::{Hello, Patch};
    use serde_json::json;
    use std::sync::mpsc;

    fn test_endpoint(name: &str) -> PathBuf {
        #[cfg(unix)]
        {
            let dir = std::env::temp_dir().join(format!("o4w-gui-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("create test directory");
            dir.join("obsbot4windows.sock")
        }
        #[cfg(windows)]
        {
            PathBuf::from(format!(
                r"\\.\pipe\obsbot4windows-gui-{name}-{}",
                std::process::id()
            ))
        }
    }

    fn cleanup_endpoint(endpoint: &Path) {
        #[cfg(unix)]
        {
            if let Some(dir) = endpoint.parent() {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
        #[cfg(windows)]
        {
            let _ = endpoint;
        }
    }

    fn spawn_daemon(
        endpoint: &Path,
        models: &[&str],
    ) -> (Arc<AtomicBool>, JoinHandle<std::io::Result<()>>) {
        let mut config = Config::new(endpoint.to_path_buf());
        let bus = FakeBus::new(models).expect("fake bus");
        config.fake = Some(Arc::new(bus));
        let stop = config.stop.clone();
        let handle = thread::spawn(move || obsbot4linuxd::run(config));
        let until = Instant::now() + START_TIMEOUT;
        while Stream::connect(endpoint).is_err() {
            assert!(Instant::now() < until, "the daemon did not start listening");
            thread::sleep(Duration::from_millis(10));
        }
        (stop, handle)
    }

    #[test]
    fn the_watch_hello_subscribes_live_topics() {
        let hello = watch_hello();
        assert!(hello.subscribe);
        assert_eq!(hello.live, vec!["pose", "target", "auto"]);
    }

    #[test]
    fn fake_arguments_are_parsed_for_development() {
        let args = |items: &[&str]| {
            items
                .iter()
                .map(|item| item.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(parse_fake_args(&args(&[])), Ok(None));
        assert_eq!(
            parse_fake_args(&args(&["--fake"])),
            Ok(Some(vec![
                "fake-a".into(),
                "fake-b".into(),
                "unknown".into()
            ]))
        );
        assert_eq!(
            parse_fake_args(&args(&["--fake", "fake-a,fake-b"])),
            Ok(Some(vec!["fake-a".into(), "fake-b".into()]))
        );
        assert_eq!(
            parse_fake_args(&args(&["--fake=fake-b"])),
            Ok(Some(vec!["fake-b".into()]))
        );
        assert_eq!(
            parse_fake_args(&args(&["--fake", "tiny2lite"])),
            Ok(Some(vec!["tiny2lite".into()]))
        );
        assert!(parse_fake_args(&args(&["--fake", "not-a-model"])).is_err());
        assert!(parse_fake_args(&args(&["--fake", "fake-a", "--fake", "fake-b"])).is_err());
    }

    #[test]
    fn the_bridge_starts_a_fake_daemon_and_reads_state() {
        let endpoint = test_endpoint("embedded");
        let bridge = DesktopBridge::new(
            endpoint.clone(),
            Some(vec!["fake-a".into(), "fake-b".into()]),
        )
        .expect("bridge starts");
        assert!(bridge.owns_daemon());
        let hello = bridge.hello().expect("hello reply");
        assert_eq!(hello.protocol, 2);
        assert_eq!(hello.devices.len(), 2);
        let device = hello
            .devices
            .iter()
            .find(|device| device.model == "fake-a")
            .expect("fake-a device");
        assert!(device.description.settings.contains_key("image.brightness"));
        let reply = bridge.get(&device.id, None).expect("state reply");
        assert!(reply.state.available);
        assert!(reply.state.at("image.brightness").is_some());
        bridge.stop_embedded();
        assert!(
            Stream::connect(&endpoint).is_err(),
            "the owned daemon stops when the app shuts down for an update"
        );
        drop(bridge);
        cleanup_endpoint(&endpoint);
    }

    #[test]
    fn the_bridge_attaches_to_an_existing_daemon_and_leaves_it_running() {
        let endpoint = test_endpoint("external");
        let (stop, handle) = spawn_daemon(&endpoint, &["fake-a"]);
        let bridge = DesktopBridge::new(endpoint.clone(), None).expect("bridge attaches");
        assert!(!bridge.owns_daemon());
        let hello = bridge.hello().expect("hello reply");
        assert_eq!(hello.devices.len(), 1);
        assert_eq!(hello.devices[0].model, "fake-a");
        drop(bridge);
        assert!(!handle.is_finished(), "the external daemon must still run");
        stop.store(true, Ordering::SeqCst);
        handle
            .join()
            .expect("daemon thread")
            .expect("clean daemon stop");
        cleanup_endpoint(&endpoint);
    }

    #[test]
    fn the_watch_stream_reports_connected_state_and_disconnect() {
        let endpoint = test_endpoint("watch");
        let bridge = DesktopBridge::new(endpoint.clone(), Some(vec!["fake-a".into()]))
            .expect("bridge starts");
        let hello = bridge.hello().expect("hello reply");
        let device = hello.devices[0].id.clone();
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let watch_endpoint_path = bridge.endpoint().to_path_buf();
        let watch_stop = stop.clone();
        let watch = thread::spawn(move || {
            watch_endpoint(watch_endpoint_path, watch_stop, move |event| {
                let _ = tx.send(event);
            });
        });
        let first = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("connected event");
        assert!(matches!(first, BridgeEvent::Connected { .. }));
        let mut client = Client::connect_to(&endpoint, Hello::new("test")).expect("client");
        client
            .set(&device, Patch::new().leaf("image.brightness", 64))
            .expect("set brightness");
        let until = Instant::now() + Duration::from_secs(5);
        let mut observed = false;
        while Instant::now() < until {
            if let Ok(BridgeEvent::State {
                device: changed,
                state,
                ..
            }) = rx.recv_timeout(Duration::from_millis(200))
                && changed == device
                && state.at("image.brightness") == Some(&json!(64))
            {
                observed = true;
                break;
            }
        }
        assert!(observed, "the watch stream reports the changed state");
        stop.store(true, Ordering::SeqCst);
        drop(client);
        drop(bridge);
        let until = Instant::now() + Duration::from_secs(5);
        while !watch.is_finished() && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(watch.is_finished(), "the watch thread stops after shutdown");
        watch.join().expect("watch thread");
        cleanup_endpoint(&endpoint);
    }

    #[test]
    fn bridge_set_and_action_round_trip_against_the_fake_daemon() {
        let endpoint = test_endpoint("commands");
        let bridge = DesktopBridge::new(endpoint.clone(), Some(vec!["fake-a".into()]))
            .expect("bridge starts");
        let hello = bridge.hello().expect("hello reply");
        let device = hello.devices[0].id.clone();
        let before = bridge.get(&device, None).expect("initial state").rev;
        let changed = bridge
            .set(&device, "image.brightness", json!(64))
            .expect("set brightness");
        assert!(changed.rev > before);
        let state = changed.state.expect("state after set");
        assert_eq!(state.at("image.brightness"), Some(&json!(64)));
        let moved = bridge
            .act(&device, "gimbal.move", json!({"pan": 10, "tilt": -5}))
            .expect("gimbal move");
        assert!(moved.rev >= changed.rev);
        assert!(moved.state.is_some());
        let pose = json!({"pan": 10, "tilt": -5, "zoom": 2});
        let initial_pose = bridge
            .act(&device, "power_on.set_pose", json!({"pose": pose}))
            .expect("set initial pose");
        let state = initial_pose.state.expect("state after pose action");
        assert_eq!(state.at("power_on.start.pose"), Some(&pose));
        assert_eq!(state.at("power_on.start.source"), Some(&json!("own")));
        let saved = bridge
            .act(&device, "view.save", json!({"name": "Desk"}))
            .expect("save view");
        assert_eq!(saved.result, Some(json!({"id": 0})));
        let state = saved.state.expect("state after save");
        assert_eq!(
            state
                .at("views")
                .and_then(|views| views.as_array())
                .map(Vec::len),
            Some(1)
        );
        let range = bridge
            .set(&device, "image.brightness", json!(101))
            .expect_err("brightness above range is refused");
        assert_eq!(range.code, "out_of_range");
        assert!(!range.message.is_empty());
        let unknown = bridge
            .act(&device, "does.not.exist", json!({}))
            .expect_err("unknown action is refused");
        assert_eq!(unknown.code, "unsupported");
        let confirm = bridge
            .act(&device, "factory_reset", json!({}))
            .expect_err("factory reset needs confirm");
        assert_eq!(confirm.code, "invalid");
        drop(bridge);
        cleanup_endpoint(&endpoint);
    }

    #[test]
    fn the_watch_stream_recovers_after_the_daemon_restarts() {
        let endpoint = test_endpoint("reconnect");
        let (stop, handle) = spawn_daemon(&endpoint, &["fake-a"]);
        let (tx, rx) = mpsc::channel();
        let watch_stop = Arc::new(AtomicBool::new(false));
        let watch_path = endpoint.clone();
        let watch_flag = watch_stop.clone();
        let watch = thread::spawn(move || {
            watch_endpoint(watch_path, watch_flag, move |event| {
                let _ = tx.send(event);
            });
        });
        let connected = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("first connect");
        assert!(matches!(connected, BridgeEvent::Connected { .. }));
        stop.store(true, Ordering::SeqCst);
        handle.join().expect("daemon thread").expect("daemon stop");
        let until = Instant::now() + Duration::from_secs(5);
        let mut saw_drop = false;
        while Instant::now() < until && !saw_drop {
            if let Ok(BridgeEvent::Disconnected { .. }) =
                rx.recv_timeout(Duration::from_millis(200))
            {
                saw_drop = true;
            }
        }
        assert!(saw_drop, "the watch reports the daemon going away");
        let (stop2, handle2) = spawn_daemon(&endpoint, &["fake-a"]);
        let until = Instant::now() + Duration::from_secs(5);
        let mut reconnected = false;
        while Instant::now() < until && !reconnected {
            if let Ok(BridgeEvent::Connected { .. }) = rx.recv_timeout(Duration::from_millis(200)) {
                reconnected = true;
            }
        }
        assert!(reconnected, "the watch reconnects after the daemon returns");
        watch_stop.store(true, Ordering::SeqCst);
        stop2.store(true, Ordering::SeqCst);
        handle2.join().expect("daemon thread").expect("daemon stop");
        let until = Instant::now() + Duration::from_secs(5);
        while !watch.is_finished() && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
        watch.join().expect("watch thread");
        cleanup_endpoint(&endpoint);
    }
}
