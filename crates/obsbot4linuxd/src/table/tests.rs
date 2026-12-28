    use super::*;
    use obsbot_device::contract::{Bus, Found};
    use obsbot_device::models::fake::{self, FakeBus, KEYS};
    use obsbot_proto::{Patch, ServerMessage};
    use serde_json::json;
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    fn found() -> Vec<Found> {
        FakeBus::new(&KEYS).unwrap().scan()
    }

    fn conn(n: ConnId) -> (Outbound, Receiver<String>) {
        Outbound::new(n, None, 64)
    }

    fn drain(rx: &Receiver<String>) -> Vec<ServerMessage> {
        rx.try_iter()
            .map(|l| serde_json::from_str(&l).unwrap())
            .collect()
    }

    fn kinds(msgs: &[ServerMessage]) -> Vec<String> {
        msgs.iter()
            .map(|m| match m {
                ServerMessage::Event(Event::Devices { devices }) => format!(
                    "devices[{}]",
                    devices
                        .iter()
                        .map(|d| {
                            let mut s = d.id.clone();
                            if !d.available {
                                s.push('!');
                            }
                            if let Some(r) = &d.replaced_by {
                                s.push_str(&format!(">{r}"));
                            }
                            s
                        })
                        .collect::<Vec<_>>()
                        .join(",")
                ),
                ServerMessage::Event(Event::State { device, rev, state }) => {
                    format!(
                        "state {device} {rev}{}",
                        if state.available { "" } else { " off" }
                    )
                }
                ServerMessage::Reply(_) => "reply".into(),
                _ => "other".into(),
            })
            .collect()
    }

    fn subscribed(t: &Table, n: ConnId, live: &[&str]) -> Receiver<String> {
        let (out, rx) = conn(n);
        assert!(t.hello(
            &out,
            &RequestId::Int(1),
            &Hello::new("test 1.0").subscribe(true).live(live),
            Instant::now(),
            Duration::from_secs(15)
        ));
        drain(&rx);
        std::mem::forget(out);
        rx
    }

    fn supported(t: &Table, plug: PlugId, f: &Found) -> Arc<DeviceQueue> {
        let q = DeviceQueue::new();
        let model = f.model.unwrap();
        let desc = fake::description(model.key).unwrap();
        let device = names::supported_device(
            f,
            model,
            desc,
            &obsbot_proto::port_id(&f.usb.path),
            None,
            None,
        );
        t.plug_hidden(plug, model, device, q.clone());
        q
    }

    fn some_state(v: i64) -> State {
        let mut s = State::new(true);
        s.set("led.brightness", json!(v));
        s
    }

    /// 4.1 Events: an added entry is a `devices` event, then its `state` at rev 1; an
    /// unsupported entry is removed on unplug with one `devices` event and no state.
    #[test]
    fn an_unsupported_device_comes_and_goes() {
        let t = Table::new("1.0.0");
        let rx = subscribed(&t, 1, &[]);
        let f = found();
        t.plug_unsupported(3, names::unsupported_device(&f[2]));
        assert_eq!(
            kinds(&drain(&rx)),
            ["devices[port:9-3]", "state port:9-3 1"]
        );
        assert!(matches!(t.route("port:9-3"), Routed::Unsupported(rs, _) if rs.rev == 1));
        t.unplug(3);
        assert_eq!(kinds(&drain(&rx)), ["devices[]"]);
        assert!(matches!(t.route("port:9-3"), Routed::Unknown));
    }

    /// 5.2: a supported device is listed only after its first read attempt.
    #[test]
    fn a_supported_device_is_listed_when_announced() {
        let t = Table::new("1.0.0");
        let rx = subscribed(&t, 1, &[]);
        let f = found();
        supported(&t, 1, &f[0]);
        assert!(drain(&rx).is_empty(), "hidden until its first read ended");
        assert!(matches!(t.route("port:9-1"), Routed::Unknown));
        let id = t.announce(
            1,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            Some("1.0.0.0"),
            some_state(1),
        );
        assert_eq!(id.as_deref(), Some("sn:FAKEA0000001"));
        assert_eq!(
            kinds(&drain(&rx)),
            ["devices[sn:FAKEA0000001]", "state sn:FAKEA0000001 1"]
        );
        let d = &t.devices()[0];
        assert_eq!(
            (d.name.as_str(), d.firmware.as_deref()),
            ("Fake A 0001", Some("1.0.0.0"))
        );
        assert!(matches!(t.route("sn:FAKEA0000001"), Routed::Worker(_)));
    }

    /// 4.1 Events and 4.2: an unplugged sn: entry stays listed, available false, no video
    /// node, pending emptied, readback:false leaves null; the re-plugged device takes the entry
    /// back once its identity is read: devices, then state, its rev going on.
    #[test]
    fn an_sn_device_is_kept_while_unplugged_and_taken_back_on_replug() {
        let t = Table::new("1.0.0");
        let f = found();
        supported(&t, 1, &f[0]);
        let mut s = some_state(1);
        s.set("led.blink", json!(true));
        s.pending.insert("led.brightness".into(), json!(2));
        t.announce(1, Some("FAKEA0000001"), PortReason::NoSerial, None, s);
        let rx = subscribed(&t, 1, &[]);
        t.unplug(1);
        let msgs = drain(&rx);
        assert_eq!(
            kinds(&msgs),
            ["devices[sn:FAKEA0000001!]", "state sn:FAKEA0000001 2 off"]
        );
        let ServerMessage::Event(Event::State { state, .. }) = &msgs[1] else {
            panic!()
        };
        assert!(state.pending.is_empty());
        assert_eq!(
            state.at("led.blink"),
            Some(&Value::Null),
            "readback:false: null again"
        );
        assert_eq!(
            state.at("led.brightness"),
            Some(&json!(1)),
            "the last known values"
        );
        assert_eq!(t.devices()[0].video_node, None);
        assert!(matches!(t.route("sn:FAKEA0000001"), Routed::Unavailable(rs, _) if rs.rev == 2));
        t.publish(1, &some_state(9), Cause::Poll);
        assert!(
            drain(&rx).is_empty(),
            "the old plug publishes nothing any more"
        );

        supported(&t, 2, &f[0]);
        t.announce(
            2,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            None,
            some_state(1),
        );
        assert_eq!(
            kinds(&drain(&rx)),
            ["devices[sn:FAKEA0000001]", "state sn:FAKEA0000001 3"]
        );
        assert_eq!(t.devices().len(), 1, "one entry");
        assert!(matches!(t.route("sn:FAKEA0000001"), Routed::Worker(_)));
    }

    /// 5.5 and the golden `hotplug.jsonl`: the hand-over is three events in a row; the old
    /// port: entry first shows replaced_by, then is gone; the rev is above both entries'.
    #[test]
    fn the_hand_over_is_three_events_and_takes_the_unplugged_entry() {
        let t = Table::new("1.0.0");
        let f = found();
        supported(&t, 1, &f[0]);
        t.announce(
            1,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            None,
            some_state(1),
        );
        for v in 2..=8 {
            t.publish(1, &some_state(v), Cause::Request);
        }
        t.unplug(1);
        supported(&t, 2, &f[0]);
        let rx = subscribed(&t, 1, &[]);
        t.announce(2, None, PortReason::NoSerial, None, some_state(2));
        assert_eq!(
            kinds(&drain(&rx)),
            ["devices[sn:FAKEA0000001!,port:9-1]", "state port:9-1 1"]
        );
        let mut s = some_state(2);
        s.pending.insert("led.brightness".into(), json!(3));
        t.publish(2, &s, Cause::Request);
        drain(&rx);
        assert_eq!(
            t.identity(2, Some("FAKEA0000001"), Some("1.0.0.0"))
                .as_deref(),
            Some("sn:FAKEA0000001")
        );
        let msgs = drain(&rx);
        assert_eq!(
            kinds(&msgs),
            [
                "devices[sn:FAKEA0000001,port:9-1!>sn:FAKEA0000001]",
                "devices[sn:FAKEA0000001]",
                "state sn:FAKEA0000001 10"
            ],
            "rev = max(port rev 2, sn rev 9) + 1"
        );
        let ServerMessage::Event(Event::State { state, .. }) = &msgs[2] else {
            panic!()
        };
        assert_eq!(
            state.pending.get("led.brightness"),
            Some(&json!(3)),
            "pending carries over"
        );
        assert!(
            matches!(t.route("port:9-1"), Routed::Unknown),
            "the old id is gone"
        );
        assert!(matches!(t.route("sn:FAKEA0000001"), Routed::Worker(_)));
        assert_eq!(t.devices()[0].firmware.as_deref(), Some("1.0.0.0"));
        assert_eq!(
            t.publish(2, &some_state(4), Cause::Request),
            11,
            "the plug serves the sn: entry"
        );
    }

    #[test]
    fn a_hand_over_without_an_old_entry_renames_in_place() {
        let t = Table::new("1.0.0");
        let f = found();
        supported(&t, 1, &f[0]);
        t.announce(1, None, PortReason::NoSerial, None, some_state(1));
        let rx = subscribed(&t, 1, &[]);
        t.identity(1, Some("FAKEA0000001"), None);
        assert_eq!(
            kinds(&drain(&rx)),
            [
                "devices[sn:FAKEA0000001,port:9-1!>sn:FAKEA0000001]",
                "devices[sn:FAKEA0000001]",
                "state sn:FAKEA0000001 2"
            ]
        );
    }

    /// 5.5 duplicates: a serial an available device holds keeps the newcomer on port:.
    #[test]
    fn a_duplicate_serial_stays_on_its_port_id() {
        let t = Table::new("1.0.0");
        let f = found();
        supported(&t, 1, &f[0]);
        t.announce(
            1,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            None,
            some_state(1),
        );
        supported(&t, 2, &f[1]);
        let id = t.announce(
            2,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            None,
            some_state(1),
        );
        assert_eq!(id.as_deref(), Some("port:9-2"));
        assert_eq!(t.devices()[1].serial, None);
        assert_eq!(
            t.identity(2, Some("FAKEA0000001"), None),
            None,
            "still held: no hand-over"
        );
    }

    /// 4.1 rule 2: the reader's answers for unknown, unsupported and unplugged devices.
    #[test]
    fn requests_that_need_no_worker_are_answered_at_once() {
        use crate::queue::{Job, Work};
        let t = Table::new("1.0.0");
        let f = found();
        t.plug_unsupported(3, names::unsupported_device(&f[2]));
        supported(&t, 1, &f[0]);
        t.announce(
            1,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            None,
            some_state(1),
        );
        t.unplug(1);
        let (out, rx) = conn(1);
        let ask = |device: &str, work: Work| {
            let job = Job {
                id: RequestId::Int(5),
                out: Some(out.clone()),
                conn: 1,
                device: device.into(),
                work,
                arrived: Instant::now(),
                stop: false,
            };
            t.route(device).answer(&job);
            let line: Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
            line
        };
        let set = || Work::Set(Patch::new().leaf("led.brightness", 1));
        let code = |v: Value| v["error"]["code"].clone();
        assert_eq!(code(ask("sn:NOPE00000000", set())), json!("unknown_device"));
        assert_eq!(code(ask("port:9-3", set())), json!("unsupported_device"));
        assert_eq!(
            ask("port:9-3", Work::Get(None))["ok"],
            json!({"rev": 1, "state": {"available": true, "pending": {}, "unread": []}})
        );
        assert_eq!(
            code(ask("port:9-3", Work::Get(Some(vec!["led".into()])))),
            json!("unsupported")
        );
        assert_eq!(code(ask("sn:FAKEA0000001", set())), json!("unavailable"));
        let got = ask("sn:FAKEA0000001", Work::Get(Some(vec!["led".into()])));
        assert_eq!(got["ok"]["rev"], 2);
        assert_eq!(got["ok"]["state"]["available"], false);
        assert_eq!(
            got["ok"]["state"]["led"],
            json!({"blink": null, "brightness": 1}),
            "readback:false is null again after unplug"
        );
        assert_eq!(
            code(ask(
                "sn:FAKEA0000001",
                Work::Do {
                    action: "sleep".into(),
                    params: Default::default()
                }
            )),
            json!("unavailable")
        );
    }

    /// A described hidden entry shows every leaf null and unread at a `hello` deadline.
    #[test]
    fn describe_gives_the_hidden_entry_its_leaves() {
        let t = Table::new("1.0.0");
        let f = found();
        let model = f[0].model.unwrap();
        let device =
            names::supported_device(&f[0], model, Description::default(), "port:9-1", None, None);
        t.plug_hidden(1, model, device, DeviceQueue::new());
        t.describe(1, fake::description("fake-a").unwrap());
        t.startup(&[1]);
        let (out, rx) = conn(1);
        t.hello(
            &out,
            &RequestId::Int(1),
            &Hello::new("x 1"),
            Instant::now(),
            Duration::ZERO,
        );
        let msgs = drain(&rx);
        let ServerMessage::Reply(r) = &msgs[0] else {
            panic!()
        };
        let obsbot_proto::ReplyBody::Ok(OkBody::Hello(h)) = &r.body else {
            panic!()
        };
        let s = &h.states["port:9-1"].state;
        assert_eq!(s.at("led.brightness"), Some(&Value::Null));
        assert!(s.unread.contains(&"led.brightness".to_string()));
        assert_eq!(
            h.devices[0].description.settings.len(),
            fake::description("fake-a").unwrap().settings.len()
        );
    }

    /// 4.1 rules 1 and 3: an unchanged state keeps its rev and sends nothing.
    #[test]
    fn only_a_change_gets_a_rev_and_an_event() {
        let t = Table::new("1.0.0");
        let f = found();
        supported(&t, 1, &f[0]);
        t.announce(
            1,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            None,
            some_state(1),
        );
        let rx = subscribed(&t, 1, &[]);
        assert_eq!(t.publish(1, &some_state(1), Cause::Poll), 1);
        let mut float = State::new(true);
        float.set("led.brightness", json!(1.0));
        assert_eq!(
            t.publish(1, &float, Cause::Poll),
            1,
            "1 and 1.0 are the same value"
        );
        assert!(drain(&rx).is_empty());
        assert_eq!(t.publish(1, &some_state(2), Cause::Poll), 2);
        assert_eq!(kinds(&drain(&rx)), ["state sn:FAKEA0000001 2"]);
    }

    /// 4.1 rule 8: a change of volatile leaves only, caused by no request, goes only to the
    /// connections subscribing one of their topics; a request's change goes to everyone.
    #[test]
    fn volatile_changes_reach_only_their_live_subscribers() {
        let t = Table::new("1.0.0");
        let f = found();
        supported(&t, 1, &f[0]);
        let mut s = State::new(true);
        s.set("gimbal.pan", json!(0));
        s.set("led.brightness", json!(1));
        t.announce(
            1,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            None,
            s.clone(),
        );
        let pose = subscribed(&t, 1, &["pose"]);
        let none = subscribed(&t, 2, &[]);
        let (quiet, quiet_rx) = conn(3);
        t.hello(
            &quiet,
            &RequestId::Int(1),
            &Hello::new("cli 1.0"),
            Instant::now(),
            Duration::from_secs(1),
        );
        drain(&quiet_rx);
        assert_eq!(
            t.topics(),
            ["pose".to_string()].into(),
            "subscribe:false connections do not count"
        );
        s.set("gimbal.pan", json!(20));
        t.publish(1, &s, Cause::Poll);
        assert_eq!(kinds(&drain(&pose)), ["state sn:FAKEA0000001 2"]);
        assert!(drain(&none).is_empty());
        s.set("led.brightness", json!(2));
        t.publish(1, &s, Cause::Poll);
        assert_eq!(
            drain(&none).len(),
            1,
            "a non-volatile change reaches everyone, with the new pose"
        );
        s.set("gimbal.pan", json!(30));
        t.publish(1, &s, Cause::Request);
        assert_eq!(drain(&none).len(), 1, "caused by a request: everyone");
        assert!(drain(&quiet_rx).is_empty(), "no events without subscribe");
        t.set_live(2, &["pose".to_string()]);
        s.set("gimbal.pan", json!(40));
        t.publish(1, &s, Cause::Poll);
        assert_eq!(drain(&none).len(), 1, "after live [pose]");
    }

    #[test]
    fn volatile_topics_treat_pending_unread_and_available_as_changes() {
        let desc = fake::description("fake-a").unwrap();
        let a = State::new(true);
        let mut b = a.clone();
        b.set("gimbal.pan", json!(1));
        assert_eq!(
            volatile_topics(&desc, &a, &b),
            Some(["pose".to_string()].into())
        );
        b.unread.push("led.brightness".into());
        assert_eq!(volatile_topics(&desc, &a, &b), None);
        let mut c = a.clone();
        c.pending.insert("led.brightness".into(), json!(1));
        assert_eq!(volatile_topics(&desc, &a, &c), None);
        let _ = Patch::new();
    }

    /// 4.1 `hello` timing: the reply waits for the first read attempts of the first
    /// enumeration, at most until its deadline; a device still reading is then listed with its
    /// leaves null and unread; its first read later publishes a new state.
    #[test]
    fn hello_waits_for_the_first_enumeration_until_its_deadline() {
        let t = Arc::new(Table::new("1.0.0"));
        let f = found();
        supported(&t, 1, &f[0]);
        supported(&t, 2, &f[1]);
        t.startup(&[1, 2]);
        t.announce(
            1,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            None,
            some_state(1),
        );
        let (out, rx) = conn(1);
        let t0 = Instant::now();
        let hello = Hello::new("test 1.0").subscribe(true);
        assert!(t.hello(
            &out,
            &RequestId::Int(1),
            &hello,
            t0,
            Duration::from_millis(200)
        ));
        assert!(t0.elapsed() >= Duration::from_millis(200));
        let msgs = drain(&rx);
        let ServerMessage::Reply(r) = &msgs[0] else {
            panic!()
        };
        let obsbot_proto::ReplyBody::Ok(OkBody::Hello(h)) = &r.body else {
            panic!()
        };
        assert_eq!(
            h.devices.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
            ["sn:FAKEA0000001", "port:9-2"]
        );
        let late = &h.states["port:9-2"];
        assert_eq!(late.rev, 1);
        assert_eq!(late.state.at("led.brightness"), Some(&Value::Null));
        assert!(late.state.unread.contains(&"led.brightness".to_string()));
        t.announce(
            2,
            Some("FAKEB0000001"),
            PortReason::NoSerial,
            None,
            some_state(3),
        );
        assert_eq!(
            kinds(&drain(&rx)),
            [
                "devices[sn:FAKEA0000001,sn:FAKEB0000001,port:9-2!>sn:FAKEB0000001]",
                "devices[sn:FAKEA0000001,sn:FAKEB0000001]",
                "state sn:FAKEB0000001 2"
            ]
        );
        let (out2, rx2) = conn(2);
        let t1 = Instant::now();
        t.hello(
            &out2,
            &RequestId::Int(1),
            &hello,
            t1,
            Duration::from_secs(15),
        );
        assert!(
            t1.elapsed() < Duration::from_millis(100),
            "later hellos do not wait"
        );
        assert_eq!(drain(&rx2).len(), 1);
    }

    #[test]
    fn hello_returns_once_the_first_reads_end() {
        let t = Arc::new(Table::new("1.0.0"));
        let f = found();
        supported(&t, 1, &f[0]);
        t.startup(&[1]);
        let t2 = t.clone();
        let h = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            t2.announce(
                1,
                Some("FAKEA0000001"),
                PortReason::NoSerial,
                None,
                some_state(1),
            );
        });
        let (out, rx) = conn(1);
        let t0 = Instant::now();
        t.hello(
            &out,
            &RequestId::Int(1),
            &Hello::new("x 1"),
            t0,
            Duration::from_secs(15),
        );
        assert!(t0.elapsed() < Duration::from_secs(2));
        h.join().unwrap();
        let msgs = drain(&rx);
        let ServerMessage::Reply(r) = &msgs[0] else {
            panic!()
        };
        let obsbot_proto::ReplyBody::Ok(OkBody::Hello(h)) = &r.body else {
            panic!()
        };
        assert_eq!(
            h.states["sn:FAKEA0000001"].state.at("led.brightness"),
            Some(&json!(1))
        );
        assert_eq!(h.daemon, "1.0.0");
        assert_eq!(h.protocol, 2);
    }

    /// 5.1: a slow subscriber is closed when its queue is full; the others keep receiving.
    #[test]
    fn a_full_subscriber_is_closed_and_the_rest_go_on() {
        let t = Table::new("1.0.0");
        let f = found();
        supported(&t, 1, &f[0]);
        t.announce(
            1,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            None,
            some_state(0),
        );
        let (slow, _slow_rx) = Outbound::new(9, None, 3);
        t.hello(
            &slow,
            &RequestId::Int(1),
            &Hello::new("slow 1").subscribe(true),
            Instant::now(),
            Duration::from_secs(1),
        );
        let fast = subscribed(&t, 2, &[]);
        for v in 1..=10 {
            t.publish(1, &some_state(v), Cause::Request);
        }
        assert!(slow.is_closed());
        assert_eq!(drain(&fast).len(), 10);
    }

    /// Leases `path` for connection `conn` on a thread of its own and plays the registry's
    /// part: the plugs at the path go to the lease, then the lease is ready. Returns the reply.
    fn leased(
        t: &Arc<Table>,
        conn: ConnId,
        path: &str,
        plugs: &[PlugId],
    ) -> Result<(), (ErrorCode, String)> {
        let (t2, p) = (t.clone(), path.to_string());
        let h = std::thread::spawn(move || {
            t2.lease(
                conn,
                "updater 1.0",
                &p,
                Instant::now() + Duration::from_secs(5),
            )
        });
        let serial = loop {
            if let Some((_, serial, _)) = t.leases().into_iter().find(|l| l.0 == path) {
                break serial;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        for &plug in plugs {
            t.lease_entry(plug);
        }
        t.lease_ready(path, serial);
        h.join().unwrap()
    }

    /// M5 4.2, 4.4: a lease start is devices then state with a new rev, the entry leased,
    /// available false, frozen; its end makes the sn: entry an ordinary unplugged entry
    /// (devices, then state with a new rev); a leased port: entry is removed at the end.
    #[test]
    fn a_lease_freezes_the_entry_and_its_end_leaves_it_unplugged() {
        let t = Arc::new(Table::new("1.0.0"));
        let f = found();
        supported(&t, 1, &f[0]);
        let mut s = some_state(1);
        s.pending.insert("led.brightness".into(), json!(2));
        t.announce(1, Some("FAKEA0000001"), PortReason::NoSerial, None, s);
        supported(&t, 2, &f[1]);
        t.announce(2, None, PortReason::NoSerial, None, some_state(1));
        let rx = subscribed(&t, 1, &[]);
        assert_eq!(leased(&t, 7, "9-1", &[1]), Ok(()));
        let msgs = drain(&rx);
        assert_eq!(
            kinds(&msgs),
            [
                "devices[sn:FAKEA0000001!,port:9-2]",
                "state sn:FAKEA0000001 2 off"
            ]
        );
        let ServerMessage::Event(Event::Devices { devices }) = &msgs[0] else {
            panic!()
        };
        assert_eq!(devices[0].leased_by.as_deref(), Some("updater 1.0"));
        assert_eq!(devices[0].video_node, None);
        assert_eq!(devices[1].leased_by, None);
        let Routed::Leased(rs, _, holder) = t.route("sn:FAKEA0000001") else {
            panic!("routed as leased")
        };
        assert_eq!((rs.rev, holder.as_str()), (2, "updater 1.0"));
        assert!(rs.state.pending.is_empty());
        assert_eq!(rs.state.at("led.brightness"), Some(&json!(1)), "frozen");
        assert!(t.queues().len() == 1, "only fake-b's queue is served");
        t.publish(1, &some_state(9), Cause::Poll);
        assert!(drain(&rx).is_empty(), "the old plug publishes nothing");

        t.release(8);
        assert!(
            drain(&rx).is_empty(),
            "another connection's close changes nothing"
        );
        t.release(7);
        assert_eq!(
            kinds(&drain(&rx)),
            [
                "devices[sn:FAKEA0000001!,port:9-2]",
                "state sn:FAKEA0000001 3 off"
            ]
        );
        assert_eq!(t.devices()[0].leased_by, None);
        assert!(matches!(t.route("sn:FAKEA0000001"), Routed::Unavailable(rs, _) if rs.rev == 3));
        assert!(t.leases().is_empty());

        assert_eq!(leased(&t, 9, "9-2", &[2]), Ok(()));
        assert_eq!(
            kinds(&drain(&rx)),
            [
                "devices[sn:FAKEA0000001!,port:9-2!]",
                "state port:9-2 2 off"
            ],
            "a port: entry is kept while leased"
        );
        t.release(9);
        assert_eq!(
            kinds(&drain(&rx)),
            ["devices[sn:FAKEA0000001!]"],
            "and removed at the end"
        );
    }

    /// M5 4.1: a lease the registry does not make ready within the deadline is `camera`, and
    /// no lease is held: the entry it covered meanwhile is unplugged.
    #[test]
    fn a_lease_not_ready_in_time_is_camera_and_not_held() {
        let t = Arc::new(Table::new("1.0.0"));
        let f = found();
        supported(&t, 1, &f[0]);
        t.announce(
            1,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            None,
            some_state(1),
        );
        let t2 = t.clone();
        let h = std::thread::spawn(move || {
            t2.lease(
                7,
                "updater 1.0",
                "9-1",
                Instant::now() + Duration::from_millis(300),
            )
        });
        while t.leases().is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        t.lease_entry(1);
        assert_eq!(
            h.join().unwrap(),
            Err((
                ErrorCode::Camera,
                "the device did not release within 15 s".to_string()
            ))
        );
        assert!(t.leases().is_empty());
        assert!(matches!(
            t.route("sn:FAKEA0000001"),
            Routed::Unavailable(..)
        ));
        assert_eq!(t.devices()[0].leased_by, None);
    }

    /// M5 5, design test 7: a leased entry is never taken by a hand-over. A device with the
    /// leased serial at another path gets a `port:` id, at its first announce and at a later
    /// identity answer.
    #[test]
    fn a_device_with_the_leased_serial_at_another_path_gets_a_port_id() {
        let t = Arc::new(Table::new("1.0.0"));
        let f = found();
        supported(&t, 1, &f[0]);
        t.announce(
            1,
            Some("FAKEA0000001"),
            PortReason::NoSerial,
            None,
            some_state(1),
        );
        assert_eq!(leased(&t, 7, "9-1", &[1]), Ok(()));
        let mut elsewhere = f[0].clone();
        elsewhere.usb.path = "9-5".into();
        supported(&t, 2, &elsewhere);
        assert_eq!(
            t.announce(
                2,
                Some("FAKEA0000001"),
                PortReason::NoSerial,
                None,
                some_state(2)
            )
            .as_deref(),
            Some("port:9-5")
        );
        supported(&t, 3, &{
            let mut g = f[0].clone();
            g.usb.path = "9-6".into();
            g
        });
        t.announce(3, None, PortReason::NoSerial, None, some_state(3));
        assert_eq!(
            t.identity(3, Some("FAKEA0000001"), None),
            None,
            "no hand-over"
        );
        let ids: Vec<String> = t.devices().iter().map(|d| d.id.clone()).collect();
        assert_eq!(ids, ["sn:FAKEA0000001", "port:9-5", "port:9-6"]);
        assert_eq!(
            t.devices()[0].leased_by.as_deref(),
            Some("updater 1.0"),
            "the leased entry is untouched"
        );
    }
