use super::*;

#[test]
fn without_device_it_is_a_usage_error() {
    let out = Command::new("bash")
        .arg(script())
        .env("OBSBOT4LINUX", env!("CARGO_BIN_EXE_obsbot4linux"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("usage: check-model.sh --device"));
}

/// `--observe state`: starting the script is the go for every action and asleep row, so no
/// row is declined although every answer is no. A row whose effect the state shows (a preset
/// saved: the list changed) passes with the measurement in its result. A move is never passed
/// on the state alone (the pose leaves are the daemon's own report, the picture is the
/// evidence): with no picture it is asked, and the answer no fails it. Nothing fails without
/// a person's answer: every failed row is one the person declined to confirm.
#[test]
fn observe_answers_from_the_state_and_asks_the_rest() {
    let d = Daemon::start("obs");
    let results = results_file("obs");
    let out = d
        .command(
            &results,
            Path::new(env!("CARGO_BIN_EXE_obsbot4linux")),
            &["--device", "fake-a", "--asleep", "--observe", "state"],
        )
        .env("CHECK_MODEL_TTY", answers("obs", &"n\n".repeat(400)))
        .env("CHECK_MODEL_SETTLE", "3")
        .env("CHECK_MODEL_QUIET", "1")
        .env("CHECK_MODEL_BASELINE", "0.1")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", report(&out));
    let rows = rows(&results);
    let declined: Vec<&Row> = rows
        .iter()
        .filter(|r| r.result.contains("declined"))
        .collect();
    assert!(declined.is_empty(), "{declined:#?}");
    let save = rows
        .iter()
        .find(|r| r.kind == "action" && r.path == "preset.save")
        .unwrap();
    assert!(
        save.result.starts_with("pass (observed: state: presets"),
        "{save:#?}"
    );
    let moved = rows
        .iter()
        .find(|r| r.kind == "action" && r.path == "gimbal.move")
        .unwrap();
    assert_eq!(moved.result, "fail (not confirmed)", "{}", report(&out));
    assert!(String::from_utf8_lossy(&out.stdout).contains("observed: pose "));
    // a preset's mode is write-only (#105): its row recalls the script's own preset and reads
    // the tracking mode (fake-a keeps no mode per preset, so the row is asked)
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("observed: recalled slot "),
        "{}",
        report(&out)
    );
    let unconfirmed_fail = rows
        .iter()
        .filter(|r| r.result.starts_with("fail") && r.result != "fail (not confirmed)")
        .collect::<Vec<_>>();
    assert!(unconfirmed_fail.is_empty(), "{unconfirmed_fail:#?}");
    // sleep and wake are seen in the state
    for action in ["sleep", "wake"] {
        let r = rows
            .iter()
            .find(|r| r.kind == "action" && r.path == action)
            .unwrap();
        assert!(
            r.result.starts_with("pass (observed: state: asleep"),
            "{r:#?}"
        );
    }
}

/// A video node that is not one stops the run before it touches the camera (exit 2), rather
/// than running without the picture it was asked to use.
#[test]
fn observe_with_a_missing_video_node_is_a_usage_error() {
    let d = Daemon::start("obs-bad");
    let (out, rows) = d.check(
        "obs-bad",
        &["--device", "fake-a", "--observe", "/nonexistent/video9"],
    );
    assert_eq!(out.status.code(), Some(2), "{}", report(&out));
    assert!(String::from_utf8_lossy(&out.stderr).contains("is not a video device"));
    assert!(rows.is_empty(), "{rows:#?}");
    assert!(acts(&d, 0).is_empty());
}

/// A character device that is not the device's own video node (another camera, here
/// `/dev/null`) is refused before any row: its picture would show nothing of this camera's
/// moves, and a person moving in it would read as a move.
#[test]
fn observe_with_another_devices_node_is_a_usage_error() {
    let d = Daemon::start("obs-other");
    let (out, rows) = d.check(
        "obs-other",
        &[
            "--device",
            "fake-a",
            "--assume-pass",
            "--observe",
            "/dev/null",
        ],
    );
    assert_eq!(out.status.code(), Some(2), "{}", report(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("is not the video node of"),
        "{}",
        report(&out)
    );
    assert!(rows.is_empty(), "{rows:#?}");
    assert!(acts(&d, 0).is_empty());
}

/// A smooth random texture (value noise on a 6 px lattice), sampled anywhere, so that a
/// shifted or magnified copy is the same scene seen after a move or a zoom.
fn texture(x: f64, y: f64) -> f64 {
    fn lattice(i: i64, j: i64) -> f64 {
        let mut h = (i.wrapping_mul(73_856_093) ^ j.wrapping_mul(19_349_663)) as u64;
        h ^= h >> 13;
        h = h.wrapping_mul(0x5bd1_e995);
        h ^= h >> 15;
        (h % 1000) as f64 / 1000.0
    }
    let (gx, gy) = (x / 6.0, y / 6.0);
    let (i, j) = (gx.floor(), gy.floor());
    let (fx, fy) = (gx - i, gy - j);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (i as i64, j as i64);
    let top = lattice(i, j) * (1.0 - sx) + lattice(i + 1, j) * sx;
    let bottom = lattice(i, j + 1) * (1.0 - sx) + lattice(i + 1, j + 1) * sx;
    40.0 + 160.0 * (top * (1.0 - sy) + bottom * sy)
}

/// A 320x180 binary PGM, as ffmpeg writes the frames of `--observe`.
fn pgm(dir: &Path, name: &str, pixel: impl Fn(f64, f64) -> f64) -> PathBuf {
    let (w, h) = (320, 180);
    let mut data = format!("P5\n{w} {h}\n255\n").into_bytes();
    for y in 0..h {
        for x in 0..w {
            data.push(pixel(f64::from(x), f64::from(y)).round().clamp(0.0, 255.0) as u8);
        }
    }
    let path = dir.join(name);
    std::fs::write(&path, data).unwrap();
    path
}

/// The comparison `--observe` passes a move on. A move must show as a shift or a scale, and
/// sensor noise on an unchanged view must not (a still picture is what a stop passes on and
/// what keeps a noisy scene from passing a move); a black frame, as a sleeping camera's or a
/// dark room's, is never compared at all.
#[test]
fn the_frame_comparison_tells_a_move_from_noise_and_darkness() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("observe-frames");
    std::fs::create_dir_all(&dir).unwrap();
    let helper =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/check-model-observe.py");
    let compare = |a: &Path, b: &Path| {
        let out = Command::new("python3")
            .arg("-I")
            .arg(&helper)
            .args([a, b])
            .output()
            .expect("python3 runs (with numpy)");
        assert_eq!(out.status.code(), Some(0), "{}", report(&out));
        String::from_utf8(out.stdout).unwrap()
    };
    let before = pgm(&dir, "before.pgm", texture);
    // the same view with sensor noise (a fixed pseudo-random +-3)
    let noisy = pgm(&dir, "noisy.pgm", |x, y| {
        texture(x, y) + ((x * 12.9898 + y * 78.233).sin() * 43_758.545).fract() * 6.0 - 3.0
    });
    let panned = pgm(&dir, "panned.pgm", |x, y| texture(x + 12.0, y));
    let zoomed = pgm(&dir, "zoomed.pgm", |x, y| {
        texture(159.5 + (x - 159.5) / 1.25, 89.5 + (y - 89.5) / 1.25)
    });
    let black = pgm(&dir, "black.pgm", |_, _| 1.0);

    let still = compare(&before, &noisy);
    assert!(still.starts_with("still "), "{still}");
    let pan = compare(&before, &panned);
    assert!(pan.starts_with("moved "), "{pan}");
    assert!(pan.contains("shift=-12,+0"), "{pan}");
    let zoom = compare(&before, &zoomed);
    assert!(zoom.starts_with("moved "), "{zoom}");
    let scale: f64 = zoom
        .split_whitespace()
        .find_map(|f| f.strip_prefix("scale="))
        .unwrap()
        .parse()
        .unwrap();
    assert!((scale - 1.25).abs() < 0.03, "{zoom}");
    for pair in [(&before, &black), (&black, &before)] {
        let dark = compare(pair.0, pair.1);
        assert!(dark.starts_with("dark "), "{dark}");
    }
}

/// A restart row passes only once the device went away and came back: the camera answers a
/// `restart` write or action before it restarts (measured 2026-11-26: the Tiny 2 Lite went
/// away 2.9 s after the reply to `factory_reset`). A row that took the device that was still
/// listed for the returned one let the next restart row and the final restore reach a camera
/// that was about to go away, and the restore was refused (`unavailable`), exit 1. Here the
/// command line delays every restart write and action by 3 s after its reply; no other write
/// or action may be sent between a reply and the moment its command reached the fake (the
/// order the command line logs, not a timing), and the run must still exit 0 with every
/// restart row `returned` and every leaf it wrote put back.
#[test]
fn a_restart_row_waits_for_the_device_to_go_away_and_return() {
    let d = Daemon::start("late");
    // a value the factory reset changes, so that a reset that lands after the restore shows
    let (code, _, err) = common::cli(
        Some(&d.socket),
        &["set", "audio.volume=37", "--device", "fake-a"],
    );
    assert_eq!(code, 0, "{err}");
    let until = Instant::now() + Duration::from_secs(10);
    while d.state(A)["audio"]["volume"].as_f64() != Some(37.0) {
        assert!(
            Instant::now() < until,
            "the fake does not show audio.volume=37"
        );
        thread::sleep(Duration::from_millis(50));
    }
    let before = writable_values(&d.state(A), "fake-a");
    let wrapper = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/late-restart-cli.sh");
    let results = results_file("late");
    let log = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("check-model-late.log");
    let _ = std::fs::remove_file(&log);
    let out = d
        .command(
            &results,
            &wrapper,
            &["--device", "fake-a", "--assume-pass", "--destructive"],
        )
        .env("LATE_RESTART_REAL_CLI", env!("CARGO_BIN_EXE_obsbot4linux"))
        .env("LATE_RESTART_LOG", &log)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", report(&out));
    // the order the command line saw: after the reply to a restart command, nothing writes to
    // the camera until that command reached it (the next row and the restore come later)
    let log = std::fs::read_to_string(&log).unwrap_or_default();
    let mut pending: Option<&str> = None;
    let mut landed = 0;
    for line in log.lines() {
        if let Some(cmd) = line.strip_prefix("reply ") {
            assert!(
                pending.is_none(),
                "{cmd} sent before {pending:?} landed:\n{log}"
            );
            pending = Some(cmd);
        } else if let Some(cmd) = line.strip_prefix("landed ") {
            assert_eq!(pending, Some(cmd), "{log}");
            pending = None;
            landed += 1;
        } else if let Some(cmd) = line.strip_prefix("write ") {
            assert!(
                pending.is_none(),
                "{cmd} sent before {pending:?} landed:\n{log}"
            );
        }
    }
    assert_eq!((pending, landed), (None, 3), "{log}");
    assert!(
        !String::from_utf8_lossy(&out.stdout).contains("restore refused"),
        "{}",
        report(&out)
    );
    let rows = rows(&results);
    for (path, value) in [
        ("audio.enabled", "false"),
        ("audio.enabled", "true"),
        ("factory_reset", "confirm=true"),
    ] {
        let kind = if path == "factory_reset" {
            "action"
        } else {
            "setting"
        };
        let r = row(&rows, kind, path, value);
        assert_eq!(
            (r.result.as_str(), r.seen.as_str()),
            ("pass", "returned"),
            "{r:#?}"
        );
    }
    // the delayed commands reached the fake: a row cannot have passed before its restart
    let restarts = d
        .bus
        .ops(A)
        .iter()
        .filter(|op| {
            matches!(op, Op::Apply(p, _) if p == "audio.enabled")
                || matches!(op, Op::Act(a, _) if a == "factory_reset")
        })
        .count();
    assert_eq!(restarts, 3);
    let after = writable_values(&d.state(A), "fake-a");
    let changed: Vec<_> = before
        .iter()
        .zip(&after)
        .filter(|(b, a)| !same_json(&b.1, &a.1))
        .collect();
    assert!(changed.is_empty(), "not restored: {changed:#?}");
}

/// The script with `--observe <node>` against a stand-in stream: the command line names
/// `/dev/null` as the fake's video node, and `ffmpeg` and `v4l2-ctl` on PATH are the
/// fixtures in `tests/fixtures/observe-bin` (an ffmpeg that, as measured on the camera, gets
/// no frame when it opens while the camera is asleep and does not end on SIGTERM then).
fn observe_command(d: &Daemon, name: &str, pidfile: &Path) -> (Command, PathBuf) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let results = results_file(name);
    let _ = std::fs::remove_file(pidfile);
    let mut c = d.command(
        &results,
        &fixtures.join("node-cli.sh"),
        &[
            "--device",
            "fake-a",
            "--assume-pass",
            "--observe",
            "/dev/null",
        ],
    );
    let path = std::env::var("PATH").unwrap_or_default();
    c.env(
        "PATH",
        format!("{}:{path}", fixtures.join("observe-bin").display()),
    )
    .env("NODE_CLI_REAL_CLI", env!("CARGO_BIN_EXE_obsbot4linux"))
    .env("NODE_CLI_VIDEO", "/dev/null")
    .env("FAKE_FFMPEG_CLI", env!("CARGO_BIN_EXE_obsbot4linux"))
    .env("FAKE_FFMPEG_PIDFILE", pidfile)
    .env("CHECK_MODEL_SETTLE", "3")
    .env("CHECK_MODEL_QUIET", "1")
    .env("CHECK_MODEL_BASELINE", "0.1");
    (c, results)
}

/// Whether the process in `pidfile` is still running (it may need a moment to end).
fn still_running(pidfile: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(pidfile) else {
        return false;
    };
    let pid = nix::unistd::Pid::from_raw(text.trim().parse().unwrap());
    let until = Instant::now() + Duration::from_secs(2);
    while nix::sys::signal::kill(pid, None).is_ok() {
        if Instant::now() > until {
            nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL).ok();
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    false
}

/// `--observe <node>` with a sleeping camera wakes it before the stream opens: opened while
/// the camera slept, the stream got no frame within 15 s and the run ended with exit 2
/// (measured 2026-11-26). A run ended by SIGTERM leaves no ffmpeg behind, although this one
/// ignores SIGTERM as the measured one did.
#[test]
fn observe_wakes_a_sleeping_camera_before_the_stream_and_ends_it() {
    let d = Daemon::start("obs-asleep");
    let (code, _, err) = common::cli(Some(&d.socket), &["do", "sleep", "--device", "fake-a"]);
    assert_eq!(code, 0, "{err}");
    let until = Instant::now() + Duration::from_secs(10);
    while d.state(A)["asleep"] != Value::Bool(true) {
        assert!(Instant::now() < until, "the fake does not fall asleep");
        thread::sleep(Duration::from_millis(50));
    }
    let pidfile = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("obs-asleep.ffmpeg.pid");
    let (mut c, results) = observe_command(&d, "obs-asleep", &pidfile);
    // stderr to a file, not a pipe: a stream left running would hold a pipe open
    let errfile = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("obs-asleep.stderr");
    let mut child = c
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&errfile).unwrap())
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(60);
    while rows(&results).len() < 3 {
        if let Some(status) = child.try_wait().unwrap() {
            let running = still_running(&pidfile);
            panic!(
                "the script ended early ({status}; ffmpeg left running: {running}): {}",
                std::fs::read_to_string(&errfile).unwrap_or_default()
            );
        }
        assert!(Instant::now() < until, "the script wrote no rows");
        thread::sleep(Duration::from_millis(20));
    }
    nix::sys::signal::kill(
        nix::unistd::Pid::from_raw(child.id() as i32),
        nix::sys::signal::Signal::SIGTERM,
    )
    .unwrap();
    let until = Instant::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < until, "the script does not end on SIGTERM");
        thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(status.code(), Some(143));
    assert!(!still_running(&pidfile), "ffmpeg left running");
}

/// A stream that never delivers a frame ends the run with exit 2 and is stopped (SIGINT,
/// bounded): the SIGTERM the script sent before left the measured ffmpeg running.
#[test]
fn observe_without_a_frame_exits_2_and_leaves_no_stream() {
    let d = Daemon::start("obs-noframe");
    let pidfile = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("obs-noframe.ffmpeg.pid");
    let (mut c, results) = observe_command(&d, "obs-noframe", &pidfile);
    // stderr to a file, not a pipe: a stream left running would hold a pipe open
    let errfile = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("obs-noframe.stderr");
    let mut child = c
        .env("FAKE_FFMPEG_NO_FRAMES", "1")
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&errfile).unwrap())
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < until, "the script does not end");
        thread::sleep(Duration::from_millis(50));
    };
    let err = std::fs::read_to_string(&errfile).unwrap();
    assert_eq!(status.code(), Some(2), "{err}");
    assert!(err.contains("no frame from /dev/null within 15 s"), "{err}");
    assert!(rows(&results).is_empty());
    assert!(!still_running(&pidfile), "ffmpeg left running");
}

/// `--observe`: a pose change in the row of an action that does not move the camera is not
/// its effect. Measured 2026-11-26: in the `preset.save` row `zoom.factor` read 1.47 -> 1
/// while the picture stayed still, so the row was asked instead of passed on its preset
/// list. Here the fake's zoom changes the moment `preset.save` reaches it; the row passes on
/// the list and names the pose change.
#[test]
fn observe_does_not_take_a_pose_change_for_the_effect_of_a_save() {
    let d = Daemon::start("obs-drift");
    let bus = Arc::clone(&d.bus);
    let from = bus.ops(A).len();
    let done = Arc::new(AtomicBool::new(false));
    let stop = Arc::clone(&done);
    let drift = thread::spawn(move || {
        let mut seen = from;
        while !stop.load(Ordering::SeqCst) {
            let ops = bus.ops(A);
            if ops[seen..]
                .iter()
                .any(|op| matches!(op, Op::Act(a, _) if a == "preset.save"))
            {
                bus.store(A, "zoom.factor", serde_json::json!(1.5)).unwrap();
                return true;
            }
            seen = ops.len();
            thread::sleep(Duration::from_millis(5));
        }
        false
    });
    let results = results_file("obs-drift");
    let out = d
        .command(
            &results,
            Path::new(env!("CARGO_BIN_EXE_obsbot4linux")),
            &["--device", "fake-a", "--observe", "state"],
        )
        .env("CHECK_MODEL_TTY", answers("obs-drift", &"n\n".repeat(400)))
        // quiet for 2 s: the zoom the fake changes shows at the next 0.2 s read, also on a
        // loaded machine
        .env("CHECK_MODEL_SETTLE", "4")
        .env("CHECK_MODEL_QUIET", "2")
        .env("CHECK_MODEL_BASELINE", "0.1")
        .output()
        .unwrap();
    done.store(true, Ordering::SeqCst);
    assert!(drift.join().unwrap(), "preset.save did not run");
    let rows = rows(&results);
    let save = row(&rows, "action", "preset.save", "slot=0");
    assert!(
        save.result.starts_with("pass (observed: state: presets")
            && save.result.contains("not a move"),
        "{save:#?}\n{}",
        report(&out)
    );
}

/// One `do` of a run, as `fixtures/do-log-cli.sh` logged it: the action, its `name=value`
/// parameters and the state the camera showed just before it.
struct DoCall {
    action: String,
    params: std::collections::BTreeMap<String, String>,
    state: Value,
}

fn do_calls(log: &Path) -> Vec<DoCall> {
    std::fs::read_to_string(log)
        .expect("the do log")
        .lines()
        .map(|line| {
            let v: Value = serde_json::from_str(line).unwrap();
            let args: Vec<&str> = v["args"].as_str().unwrap().split(' ').collect();
            // `do --json --device fake-a <action> <name=value>...`
            let mut rest = args[1..].iter().filter(|a| **a != "--json");
            assert_eq!(rest.next(), Some(&"--device"));
            rest.next();
            let action = rest.next().unwrap().to_string();
            let params = rest
                .filter_map(|a| a.split_once('='))
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            DoCall {
                action,
                params,
                state: v["state"].clone(),
            }
        })
        .collect()
}

/// #373: a row whose action would find nothing to change on a camera at rest (a stop with
/// nothing moving, a move to the pose the camera is at, a clear of what is not set, a reset
/// of what is already the default, a rename to the name the item has) cannot show an effect,
/// so neither `--observe` nor a person can answer it: it stayed "not run" in the release's
/// tracking table. Each such row gets a set-up of its own first. Checked at the moment of each
/// `do`, awake and asleep, on the state the camera showed then (fake-a starts at rest, every
/// stored pose equal to the live pose).
#[test]
fn rows_that_cannot_show_an_effect_on_a_camera_at_rest_get_a_set_up() {
    let d = Daemon::start("setup373");
    let log = results_file("setup373-log");
    let results = results_file("setup373");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let out = d
        .command(
            &results,
            &fixtures.join("do-log-cli.sh"),
            &["--device", "fake-a", "--assume-pass", "--asleep"],
        )
        .env("DO_LOG_REAL_CLI", env!("CARGO_BIN_EXE_obsbot4linux"))
        .env("DO_LOG_DEVICE", "fake-a")
        .env("DO_LOG_FILE", &log)
        .output()
        .expect("bash runs");
    assert_eq!(out.status.code(), Some(0), "{}", report(&out));
    let calls = do_calls(&log);
    let pan = |p: &Value| p["pan"].as_f64().expect("a pose with pan");

    // a move goes to a pose the camera is not at (the stored pose is a pose of the camera at
    // the time of the save, so on a camera at rest it equals the live one)
    for (action, target, rows) in [
        ("view.go", "views", 2),
        ("preset.recall", "presets", 2),
        // refused asleep (`ignored`): its awake row only
        ("power_on.go", "power_on", 1),
        ("zone.go_return", "zone", 2),
    ] {
        let mut checked = 0;
        for c in calls.iter().filter(|c| c.action == action) {
            let st = &c.state;
            let to = match target {
                "views" => st["views"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|i| {
                        i["id"].as_u64().map(|n| n.to_string()).as_ref() == c.params.get("id")
                    })
                    .map(|i| i["pose"].clone()),
                "presets" => st["presets"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|i| {
                        i["slot"].as_u64().map(|n| n.to_string()).as_ref() == c.params.get("slot")
                    })
                    .map(|i| i["pose"].clone()),
                "power_on" => Some(st["power_on"]["start"]["pose"].clone()),
                _ => Some(st["zone"]["return"].clone()),
            };
            let to = to.unwrap_or_else(|| panic!("{action}: no pose to go to in {st}"));
            assert!(
                (pan(&to) - st["gimbal"]["pan"].as_f64().unwrap()).abs() >= 1.0,
                "{action} goes to {to} from the pose it has ({})",
                st["gimbal"]
            );
            checked += 1;
        }
        assert!(checked >= rows, "{action}: {checked} rows, {rows} expected");
    }

    // a clear has a pose to clear; a reset has an area to reset
    let clears: Vec<_> = calls
        .iter()
        .filter(|c| c.action == "hand.return_clear")
        .collect();
    assert!(clears.len() >= 2, "awake and asleep: {}", clears.len());
    for c in clears {
        assert!(!c.state["hand"]["return"].is_null(), "nothing to clear");
    }
    let resets: Vec<_> = calls
        .iter()
        .filter(|c| c.action == "hand.area_reset")
        .collect();
    assert!(resets.len() >= 2, "awake and asleep: {}", resets.len());
    for c in resets {
        assert_ne!(
            c.state["hand"]["area"]["pan"],
            json!({"min": -45, "max": 45}),
            "the area is the default already"
        );
    }

    // a preset's mode (#105, write-only) is set on the script's own preset while the camera
    // shows another mode, so the recall that shows it has something to change, awake and
    // asleep
    let modes: Vec<_> = calls
        .iter()
        .filter(|c| c.action == "preset.set_mode")
        .collect();
    assert!(modes.len() >= 2, "awake and asleep: {}", modes.len());
    for c in modes {
        let slot = c.params["slot"].as_str();
        assert!(
            c.state["presets"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["slot"].as_u64().map(|n| n.to_string()).as_deref() == Some(slot)),
            "slot {slot} holds no preset: {}",
            c.state["presets"]
        );
        assert_ne!(
            c.state["tracking"]["mode"].as_str(),
            Some(c.params["mode"].as_str()),
            "the camera shows the row's mode already"
        );
    }

    // a rename changes the name, the second one (asleep) too
    let renames: Vec<_> = calls.iter().filter(|c| c.action == "view.rename").collect();
    assert!(renames.len() >= 2, "awake and asleep: {}", renames.len());
    for c in renames {
        let now = c.state["views"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["id"].as_u64().map(|n| n.to_string()).as_ref() == c.params.get("id"))
            .map(|i| i["name"].as_str().unwrap().to_string());
        assert_ne!(now.as_deref(), Some(c.params["name"].as_str()), "same name");
    }

    // a stop has something to stop: its move was started after the last wake (a sleep in
    // between is the asleep row's own), not left over from the row before it
    for (stop, start, least) in [
        ("gimbal.stop", "gimbal.turn", 3),
        ("zoom.stop", "zoom.move", 2),
    ] {
        let started = (0..calls.len())
            .filter(|&i| calls[i].action == stop)
            .filter(|&i| {
                calls[..i]
                    .iter()
                    .rev()
                    .map(|c| c.action.as_str())
                    .find(|a| [start, stop, "wake"].contains(a))
                    == Some(start)
            })
            .count();
        assert!(
            started >= least,
            "{stop}: {started} stops after a start of their own, {least} rows"
        );
    }
}
