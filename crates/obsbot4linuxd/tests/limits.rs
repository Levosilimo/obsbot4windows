// SPDX-License-Identifier: GPL-3.0-or-later
//! The daemon's limits (spec 4.1, 5.1, 10.3 B): the 64 KiB request line, 64 connections, and
//! a subscriber that does not read.

mod common;

use common::*;
use serde_json::json;
use std::time::Duration;

const T: Duration = Duration::from_secs(5);

#[test]
fn a_request_line_of_64_kib_is_read_and_one_byte_more_closes_the_connection() {
    let d = Daemon::start();
    let (mut c, _) = d.hello(false, &[]);
    let mut line = br#"{"id":1,"live":[]}"#.to_vec();
    line.resize(obsbot_proto::MAX_REQUEST_LINE, b' ');
    line.push(b'\n');
    c.send_raw(&line);
    assert_eq!(c.reply(1), json!({"id": 1, "ok": {}}));
    let mut long = vec![b' '; obsbot_proto::MAX_REQUEST_LINE + 1];
    long.push(b'\n');
    c.send_raw(&long);
    assert!(c.closed_within(T));
}

#[test]
fn the_65th_connection_is_closed_at_once() {
    let d = Daemon::start();
    let mut open: Vec<Client> = Vec::new();
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while open.len() < obsbot4linuxd::MAX_CONNECTIONS {
        assert!(
            std::time::Instant::now() < until,
            "only {} connections admitted",
            open.len()
        );
        let mut c = d.connect();
        let id = c.id();
        let hello = json!({"id": id, "hello": {"protocol": 2, "client": "test 1.0",
            "subscribe": false, "live": []}});
        if !c.try_send(&hello) {
            continue;
        }
        let mut reply = None;
        let reply_until = std::time::Instant::now() + Duration::from_millis(500);
        while std::time::Instant::now() < reply_until {
            if let Some(line) = c.line(Duration::from_millis(50))
                && line["id"] == json!(id)
            {
                reply = Some(line);
                break;
            }
        }
        let Some(line) = reply else {
            continue;
        };
        assert!(line["ok"]["devices"].is_array());
        open.push(c);
    }
    let mut extra = d.connect();
    assert!(extra.closed_within(T), "the 65th");
    let first = open.remove(0);
    first.close();
    assert!(eventually(T, || {
        // While the daemon still refuses the slot, a connect, a write or a read may fail:
        // that is "not yet", not a test failure.
        let Some(mut c) = d.try_connect() else {
            return false;
        };
        c.try_send(&json!({"id": 1, "hello": {"protocol": 2, "client": "late"}}))
            && c.line(Duration::from_millis(500))
                .is_some_and(|r| r["ok"].is_object())
    }));
    drop(open);
}

/// 5.1: when a connection's 64-line outbound queue is full, the connection is closed; the
/// daemon and the other connections go on.
#[test]
fn a_subscriber_that_does_not_read_is_disconnected() {
    let d = Daemon::start();
    let (mut slow, _) = d.hello(true, &[]);
    let (mut c, _) = d.hello(false, &[]);
    for i in 0..600 {
        let r = c.set(A, json!({"led.brightness": i % 4}));
        assert!(r["ok"].is_object());
    }
    assert!(
        slow.closed_within(Duration::from_secs(10)),
        "closed for its full queue"
    );
    assert!(c.get(A, None)["ok"].is_object(), "the rest goes on");
}
