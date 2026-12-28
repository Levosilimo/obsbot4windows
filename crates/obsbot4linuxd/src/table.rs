// SPDX-License-Identifier: GPL-3.0-or-later

//! The device table (5.1): every entry's id, description, rev and last state, and the
//! connections that receive events, under one lock. Every change of an entry goes through
//! here, so the events of 4.1 leave in one order for every connection, and a `hello` snapshot
//! and the start of its event delivery are atomic (4.1 `hello` timing).
//!
//! An enumeration of a supported device is a plug (`PlugId`); its worker addresses the table
//! by it. A plug's entry stays hidden until the worker announces it after its first read
//! attempt (5.2), or until a `hello` reaches its deadline (4.1).

use crate::identity::{PortReason, choose_id};
use crate::names;
use crate::outbound::{ConnId, Outbound, ok_line};
use crate::outbound::{error, error_line};
use crate::queue::{DeviceQueue, Job, Work};
use obsbot_device::contract::ModelEntry;
use obsbot_proto::ErrorCode;
use obsbot_proto::validate::validate_get;
use obsbot_proto::values::same;
use obsbot_proto::{
    Description, Device, Event, Hello, HelloOk, OkBody, RequestId, RevState, State,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// One enumeration of a device, numbered by the registry from 1.
pub type PlugId = u64;

/// Who changed a state (4.1 rule 8): a request (its batch's re-read), or a periodic read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    Request,
    Poll,
}

/// Where a reader sends a device request (4.1 rule 2).
pub enum Routed {
    /// No listed device has this id.
    Unknown,
    /// An unsupported device: `get` from its fixed state, `set` and `do` refused.
    Unsupported(RevState, Description),
    /// An unplugged `sn:` device: `get` from its published state, `set` and `do` refused.
    Unavailable(RevState, Description),
    /// A leased device (M5 4.3): `get` from its frozen state, `set` and `do` (stops included)
    /// refused `busy`, naming the holder.
    Leased(RevState, Description, String),
    /// A supported, available device: its queue.
    Worker(Arc<DeviceQueue>),
}

impl Routed {
    /// Answers a request the reader (or a worker that ended) answers at once (4.1 rule 2):
    /// `unknown_device`; for an unsupported, unplugged or leased device a `get` from its state
    /// (after `validate_get`), a `set` or `do` with `unsupported_device`, `unavailable` or
    /// `busy`.
    pub fn answer(&self, job: &Job) {
        let id = &job.device;
        let (rs, desc, refusal) = match self {
            Routed::Unknown => {
                return job.fail(ErrorCode::UnknownDevice, &format!("no device {id}"));
            }
            Routed::Worker(_) => {
                return job.fail(ErrorCode::Internal, "a queued request was answered at once");
            }
            Routed::Unsupported(rs, desc) => (
                rs,
                desc,
                (
                    ErrorCode::UnsupportedDevice,
                    format!("{id} is not supported by obsbot4linux"),
                ),
            ),
            Routed::Unavailable(rs, desc) => (
                rs,
                desc,
                (ErrorCode::Unavailable, format!("{id} is unplugged")),
            ),
            Routed::Leased(rs, desc, holder) => (
                rs,
                desc,
                (ErrorCode::Busy, format!("{id} is leased by {holder}")),
            ),
        };
        match &job.work {
            Work::Get(paths) => {
                if let Some(paths) = paths
                    && let Err(r) = validate_get(desc, paths)
                {
                    return job.answer(error_line(Some(&job.id), error(r.code, &r.message)));
                }
                let state = match paths {
                    Some(p) => rs.state.select(p),
                    None => rs.state.clone(),
                };
                job.answer(ok_line(
                    &job.id,
                    OkBody::State(RevState { rev: rs.rev, state }),
                ));
            }
            Work::Set(_) | Work::Do { .. } => job.fail(refusal.0, &refusal.1),
        }
    }
}

enum Route {
    Unsupported,
    Worker(Arc<DeviceQueue>),
    Unplugged,
    /// Its enumeration was released to a lease (M5 5); `device.leased_by` names the holder.
    Leased,
}

struct Entry {
    device: Device,
    rev: u64,
    state: State,
    announced: bool,
    plug: Option<PlugId>,
    model: Option<&'static ModelEntry>,
    route: Route,
}

struct Sub {
    out: Outbound,
    subscribe: bool,
    live: BTreeSet<String>,
}

/// One lease (M5 5): a USB path held by a connection.
struct Lease {
    conn: ConnId,
    holder: String,
    /// Tells this lease from an earlier one of the same path.
    serial: u64,
    /// The registry has ended every worker at the path.
    ready: bool,
}

/// A lease as the registry sees it: the path, the lease's serial, and whether it is ready.
pub type LeaseView = (String, u64, bool);

struct Inner {
    entries: Vec<Entry>,
    subs: BTreeMap<ConnId, Sub>,
    startup: BTreeSet<PlugId>,
    /// USB path → lease.
    leases: BTreeMap<String, Lease>,
    next_lease: u64,
}

pub struct Table {
    inner: Mutex<Inner>,
    startup_done: Condvar,
    /// Wakes a reader that waits for its lease to be ready.
    lease_done: Condvar,
    daemon: String,
}

/// The live topics of a state change that touches only volatile leaves (4.1 rule 8);
/// `None` when it touches anything else (a leaf without a live topic, `available`, `pending`
/// or `unread`).
pub fn volatile_topics(desc: &Description, old: &State, new: &State) -> Option<BTreeSet<String>> {
    if old.available != new.available || old.unread != new.unread {
        return None;
    }
    let pending_same = old.pending.len() == new.pending.len()
        && old
            .pending
            .iter()
            .all(|(k, v)| new.pending.get(k).is_some_and(|w| same(v, w)));
    if !pending_same {
        return None;
    }
    let mut topics = BTreeSet::new();
    for (path, setting) in &desc.settings {
        let a = old.at(path).unwrap_or(&Value::Null);
        let b = new.at(path).unwrap_or(&Value::Null);
        if !same(a, b) {
            topics.insert(setting.live.clone()?);
        }
    }
    Some(topics)
}

fn same_state(a: &State, b: &State) -> bool {
    a.available == b.available
        && a.unread == b.unread
        && same(
            &serde_json::to_value(&a.pending).unwrap_or(Value::Null),
            &serde_json::to_value(&b.pending).unwrap_or(Value::Null),
        )
        && same(
            &Value::Object(a.values.clone()),
            &Value::Object(b.values.clone()),
        )
}

fn line(event: &Event) -> String {
    serde_json::to_string(event).expect("an event always serialises")
}

impl Inner {
    fn listed(&self) -> Vec<Device> {
        self.entries
            .iter()
            .filter(|e| e.announced)
            .map(|e| e.device.clone())
            .collect()
    }

    fn by_plug(&self, plug: PlugId) -> Option<usize> {
        self.entries.iter().position(|e| e.plug == Some(plug))
    }

    fn by_id(&self, id: &str) -> Option<usize> {
        self.entries
            .iter()
            .position(|e| e.announced && e.device.id == id)
    }

    /// Sends one line to the subscribed connections; `only` limits it to connections whose
    /// live list holds one of these topics.
    fn send(&self, text: &str, only: Option<&BTreeSet<String>>) {
        for sub in self.subs.values().filter(|s| s.subscribe) {
            if let Some(topics) = only
                && sub.live.is_disjoint(topics)
            {
                continue;
            }
            sub.out.send(text.to_string());
        }
    }

    fn send_devices(&self) {
        let devices = self.listed();
        self.send(&line(&Event::Devices { devices }), None);
    }

    fn send_state(&self, i: usize, only: Option<&BTreeSet<String>>) {
        let e = &self.entries[i];
        let event = Event::State {
            device: e.device.id.clone(),
            rev: e.rev,
            state: e.state.clone(),
        };
        self.send(&line(&event), only);
    }

    /// Lists a hidden entry: `devices`, then its first `state` (4.1 Events).
    fn list(&mut self, i: usize) {
        self.entries[i].announced = true;
        self.entries[i].rev = 1;
        self.send_devices();
        self.send_state(i, None);
    }

    /// Whether another entry holds `id`: an available one, or a leased one, which is never
    /// taken by a hand-over (M5 5), so a device with its serial at another path gets a
    /// `port:` id.
    fn held(&self, id: &str, except: usize) -> bool {
        self.entries.iter().enumerate().any(|(k, e)| {
            k != except
                && e.announced
                && (e.device.available || e.device.leased_by.is_some())
                && e.device.id == id
        })
    }

    /// The entry no longer has a device behind it (unplug, lease start): available false, no
    /// video node, `pending` emptied, its `readback: false` leaves `null` (4.2).
    fn go_dark(e: &mut Entry) {
        e.plug = None;
        e.device.available = false;
        e.device.video_node = None;
        e.state.available = false;
        e.state.pending.clear();
        let blind: Vec<String> = e
            .device
            .description
            .settings
            .iter()
            .filter(|(_, s)| !s.readback)
            .map(|(p, _)| p.clone())
            .collect();
        for path in blind {
            e.state.set(&path, Value::Null);
        }
    }

    /// The lease of `path` ended (M5 4.4): its `sn:` entries become ordinary unplugged entries,
    /// its `port:` entries are removed, in one `devices` event, then a `state` event with a
    /// new rev for each `sn:` entry.
    fn end_lease(&mut self, path: &str) {
        let covered = |e: &Entry| matches!(e.route, Route::Leased) && e.device.usb.path == path;
        let before = self.entries.len();
        self.entries
            .retain(|e| !covered(e) || e.device.id.starts_with("sn:"));
        let mut kept = Vec::new();
        for (i, e) in self.entries.iter_mut().enumerate() {
            if covered(e) {
                e.route = Route::Unplugged;
                e.device.leased_by = None;
                e.rev += 1;
                kept.push(i);
            }
        }
        if before != self.entries.len() || !kept.is_empty() {
            self.send_devices();
        }
        for i in kept {
            self.send_state(i, None);
        }
    }

    /// The hand-over of 5.5 from the listed `port:` entry `i` to `sn_id`: three events in a
    /// row, the rev above both entries, `pending` and `unread` carried over.
    fn hand_over(&mut self, i: usize, sn_id: &str, serial: &str) {
        let old_id = self.entries[i].device.id.clone();
        let taken = self
            .entries
            .iter()
            .position(|e| e.announced && e.device.id == sn_id);
        let rev = self.entries[i]
            .rev
            .max(taken.map_or(0, |t| self.entries[t].rev))
            + 1;
        let display = self.entries[i].model.map_or("", |m| m.display_name);
        let mut device = self.entries[i].device.clone();
        device.id = sn_id.to_string();
        device.name = names::name_of(display, sn_id, &device.usb.path);
        device.serial = Some(serial.to_string());
        device.available = true;
        device.replaced_by = None;
        let mut ghost = self.entries[i].device.clone();
        ghost.available = false;
        ghost.replaced_by = Some(sn_id.to_string());
        // Event 1: the sn: entry (available) and the old port: entry with replaced_by.
        let mut first: Vec<Device> = Vec::new();
        for (k, e) in self.entries.iter().enumerate().filter(|(_, e)| e.announced) {
            if Some(k) == taken {
                first.push(device.clone());
            } else if k == i {
                if taken.is_none() {
                    first.push(device.clone());
                }
                first.push(ghost.clone());
            } else {
                first.push(e.device.clone());
            }
        }
        self.send(&line(&Event::Devices { devices: first }), None);
        let entry = self.entries.remove(i);
        let target = match taken {
            Some(t) => {
                let t = if t > i { t - 1 } else { t };
                self.entries[t].plug = entry.plug;
                self.entries[t].route = entry.route;
                self.entries[t].model = entry.model;
                t
            }
            None => {
                self.entries.insert(
                    i,
                    Entry {
                        device: device.clone(),
                        rev: 0,
                        state: State::new(true),
                        announced: true,
                        plug: entry.plug,
                        model: entry.model,
                        route: entry.route,
                    },
                );
                i
            }
        };
        let mut state = entry.state;
        state.available = true;
        self.entries[target].device = device;
        self.entries[target].state = state;
        self.entries[target].rev = rev;
        self.send_devices();
        self.send_state(target, None);
        eprintln!("{}", names::log_handover(&old_id, sn_id));
    }
}

impl Table {
    /// An empty table; `daemon` is the version the `hello` reply names.
    pub fn new(daemon: &str) -> Table {
        Table {
            inner: Mutex::new(Inner {
                entries: Vec::new(),
                subs: BTreeMap::new(),
                startup: BTreeSet::new(),
                leases: BTreeMap::new(),
                next_lease: 1,
            }),
            startup_done: Condvar::new(),
            lease_done: Condvar::new(),
            daemon: daemon.to_string(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The plugs of the first enumeration whose first read attempt every `hello` waits for.
    pub fn startup(&self, plugs: &[PlugId]) {
        self.lock().startup.extend(plugs.iter().copied());
    }

    /// Answers a `hello` that arrived at `arrived` (4.1 `hello` timing): waits until the first
    /// read attempt of every device of the first enumeration has ended, at most until
    /// `arrived + deadline`; a device still in its first read is then listed with its leaves
    /// `null` and in `unread`. The reply and the connection's registration for events happen
    /// under one lock. Returns `false` when the reply could not be queued.
    pub fn hello(
        &self,
        out: &Outbound,
        id: &RequestId,
        hello: &Hello,
        arrived: Instant,
        deadline: std::time::Duration,
    ) -> bool {
        let until = arrived + deadline;
        let mut inner = self.lock();
        while !inner.startup.is_empty() {
            let now = Instant::now();
            if now >= until {
                break;
            }
            inner = self
                .startup_done
                .wait_timeout(inner, until - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        let late: Vec<PlugId> = std::mem::take(&mut inner.startup).into_iter().collect();
        for plug in late {
            if let Some(i) = inner.by_plug(plug)
                && !inner.entries[i].announced
            {
                inner.list(i);
                eprintln!(
                    "{}",
                    names::log_appeared(&inner.entries[i].device, Some(PortReason::NoSerial))
                );
            }
        }
        let devices = inner.listed();
        let states = inner
            .entries
            .iter()
            .filter(|e| e.announced)
            .map(|e| {
                (
                    e.device.id.clone(),
                    RevState {
                        rev: e.rev,
                        state: e.state.clone(),
                    },
                )
            })
            .collect();
        let reply = OkBody::Hello(HelloOk {
            protocol: obsbot_proto::PROTOCOL,
            daemon: self.daemon.clone(),
            devices,
            states,
        });
        out.set_client(&hello.client);
        let sent = out.send(ok_line(id, reply));
        inner.subs.insert(
            out.conn(),
            Sub {
                out: out.clone(),
                subscribe: hello.subscribe,
                live: hello.live.iter().cloned().collect(),
            },
        );
        sent
    }

    /// The `live` verb: replaces the connection's live list.
    pub fn set_live(&self, conn: ConnId, topics: &[String]) {
        if let Some(sub) = self.lock().subs.get_mut(&conn) {
            sub.live = topics.iter().cloned().collect();
        }
    }

    /// The connection closed.
    pub fn remove_conn(&self, conn: ConnId) {
        self.lock().subs.remove(&conn);
    }

    /// The live topics at least one subscribed connection holds (5.7 live tiers).
    pub fn topics(&self) -> BTreeSet<String> {
        self.lock()
            .subs
            .values()
            .filter(|s| s.subscribe)
            .flat_map(|s| s.live.iter().cloned())
            .collect()
    }

    /// Where a request for `id` goes (4.1 rule 2).
    pub fn route(&self, id: &str) -> Routed {
        let inner = self.lock();
        let Some(i) = inner.by_id(id) else {
            return Routed::Unknown;
        };
        let e = &inner.entries[i];
        let rs = RevState {
            rev: e.rev,
            state: e.state.clone(),
        };
        match &e.route {
            Route::Unsupported => Routed::Unsupported(rs, e.device.description.clone()),
            Route::Unplugged => Routed::Unavailable(rs, e.device.description.clone()),
            Route::Leased => Routed::Leased(
                rs,
                e.device.description.clone(),
                e.device.leased_by.clone().unwrap_or_default(),
            ),
            Route::Worker(q) => Routed::Worker(q.clone()),
        }
    }

    /// An unsupported device appeared (5.4): listed at once with its fixed state, rev 1.
    pub fn plug_unsupported(&self, plug: PlugId, device: Device) {
        let mut inner = self.lock();
        eprintln!("{}", names::log_appeared(&device, None));
        inner.entries.push(Entry {
            device,
            rev: 1,
            state: State::new(true),
            announced: false,
            plug: Some(plug),
            model: None,
            route: Route::Unsupported,
        });
        let i = inner.entries.len() - 1;
        inner.list(i);
    }

    /// A supported device appeared: a hidden entry under its `port:` id until its worker
    /// announces it.
    pub fn plug_hidden(
        &self,
        plug: PlugId,
        model: &'static ModelEntry,
        device: Device,
        queue: Arc<DeviceQueue>,
    ) {
        let state = names::initial_state(&device.description);
        self.lock().entries.push(Entry {
            device,
            rev: 0,
            state,
            announced: false,
            plug: Some(plug),
            model: Some(model),
            route: Route::Worker(queue),
        });
    }

    /// The worker opened the camera: the hidden entry takes the model's description, and its
    /// state every described leaf, `null` and in `unread` (what a `hello` at its deadline
    /// shows, 4.1).
    pub fn describe(&self, plug: PlugId, description: Description) {
        let mut inner = self.lock();
        if let Some(i) = inner.by_plug(plug) {
            inner.entries[i].state = names::initial_state(&description);
            inner.entries[i].device.description = description;
        }
    }

    /// The worker's first read attempt ended (5.2): the entry is listed under `sn:<serial>`
    /// (taking an unplugged entry with that id, 5.3) or under its `port:` id. An entry a
    /// `hello` already listed at its deadline is handed over instead. Returns the id.
    pub fn announce(
        &self,
        plug: PlugId,
        serial: Option<&str>,
        reason: PortReason,
        firmware: Option<&str>,
        state: State,
    ) -> Option<String> {
        let mut inner = self.lock();
        let i = inner.by_plug(plug)?;
        let path = inner.entries[i].device.usb.path.clone();
        let (id, why) = choose_id(serial, reason, &path, |id| inner.held(id, i));
        let display = inner.entries[i].model.map_or("", |m| m.display_name);
        if inner.entries[i].announced {
            inner.entries[i].state = State {
                available: true,
                ..state
            };
            if firmware.is_some() && inner.entries[i].device.firmware.is_none() {
                inner.entries[i].device.firmware = firmware.map(String::from);
            }
            if id.starts_with("sn:") && inner.entries[i].device.id.starts_with("port:") {
                inner.hand_over(i, &id, serial.unwrap_or_default());
            } else {
                inner.entries[i].rev += 1;
                inner.send_devices();
                inner.send_state(i, None);
            }
        } else {
            {
                let e = &mut inner.entries[i];
                e.device.id = id.clone();
                e.device.name = names::name_of(display, &id, &path);
                e.device.serial = if why.is_none() {
                    serial.map(String::from)
                } else {
                    None
                };
                e.device.firmware = firmware.map(String::from);
                e.state = State {
                    available: true,
                    ..state
                };
            }
            let taken = inner
                .entries
                .iter()
                .position(|e| e.announced && !e.device.available && e.device.id == id);
            eprintln!("{}", names::log_appeared(&inner.entries[i].device, why));
            match taken {
                Some(t) => {
                    let new = inner.entries.remove(i);
                    let t = if t > i { t - 1 } else { t };
                    let e = &mut inner.entries[t];
                    e.rev += 1;
                    e.device = new.device;
                    e.state = new.state;
                    e.plug = new.plug;
                    e.model = new.model;
                    e.route = new.route;
                    inner.send_devices();
                    inner.send_state(t, None);
                }
                None => inner.list(i),
            }
        }
        inner.startup.remove(&plug);
        drop(inner);
        self.startup_done.notify_all();
        Some(id)
    }

    /// A later identity attempt answered (5.5): a valid serial that no available device holds
    /// hands a `port:` entry over to `sn:`; a firmware answered for the first time changes the
    /// entry (a `devices` event). Returns the new id after a hand-over.
    pub fn identity(
        &self,
        plug: PlugId,
        serial: Option<&str>,
        firmware: Option<&str>,
    ) -> Option<String> {
        let mut inner = self.lock();
        let i = inner.by_plug(plug)?;
        if !inner.entries[i].announced {
            return None;
        }
        let mut changed = false;
        if let Some(fw) = firmware
            && inner.entries[i].device.firmware.is_none()
        {
            inner.entries[i].device.firmware = Some(fw.to_string());
            changed = true;
        }
        if let Some(s) = serial
            && inner.entries[i].device.id.starts_with("port:")
        {
            let path = inner.entries[i].device.usb.path.clone();
            let (id, why) = choose_id(Some(s), PortReason::NoSerial, &path, |id| inner.held(id, i));
            if why.is_none() {
                inner.hand_over(i, &id, s);
                return Some(id);
            }
        }
        if changed {
            inner.send_devices();
        }
        None
    }

    /// Publishes a worker's view of its device: values, `pending` and `unread`. A change gets
    /// a new rev and a `state` event; a change caused by no request that touches only volatile
    /// leaves goes only to the connections that subscribe one of their live topics (4.1 rule
    /// 8). An unchanged state keeps its rev and sends nothing. Returns the rev that reflects
    /// the state. A plug that no longer serves its entry (unplugged) changes nothing.
    pub fn publish(&self, plug: PlugId, state: &State, cause: Cause) -> u64 {
        let mut inner = self.lock();
        let Some(i) = inner.by_plug(plug) else {
            return 0;
        };
        let new = State {
            available: inner.entries[i].state.available,
            ..state.clone()
        };
        if !inner.entries[i].announced {
            inner.entries[i].state = new;
            return inner.entries[i].rev;
        }
        if same_state(&inner.entries[i].state, &new) {
            return inner.entries[i].rev;
        }
        let only = match cause {
            Cause::Request => None,
            Cause::Poll => volatile_topics(
                &inner.entries[i].device.description,
                &inner.entries[i].state,
                &new,
            ),
        };
        inner.entries[i].state = new;
        inner.entries[i].rev += 1;
        inner.send_state(i, only.as_ref());
        inner.entries[i].rev
    }

    /// The rev and the published state of a plug's entry.
    pub fn current(&self, plug: PlugId) -> Option<(u64, State)> {
        let inner = self.lock();
        let i = inner.by_plug(plug)?;
        Some((inner.entries[i].rev, inner.entries[i].state.clone()))
    }

    /// The id a plug's entry is listed under now.
    pub fn id_of(&self, plug: PlugId) -> Option<String> {
        let inner = self.lock();
        inner
            .by_plug(plug)
            .map(|i| inner.entries[i].device.id.clone())
    }

    /// The enumeration went away (5.3): an unsupported or `port:` entry is removed (one
    /// `devices` event); an `sn:` entry stays listed with `available: false`, no video node,
    /// `pending` emptied and its `readback: false` leaves `null` (4.2), then one `state`
    /// event. A hidden entry goes without an event.
    pub fn unplug(&self, plug: PlugId) {
        let mut inner = self.lock();
        let Some(i) = inner.by_plug(plug) else {
            return;
        };
        inner.startup.remove(&plug);
        if !inner.entries[i].announced {
            inner.entries.remove(i);
            drop(inner);
            self.startup_done.notify_all();
            return;
        }
        let id = inner.entries[i].device.id.clone();
        eprintln!("{}", names::log_gone(&id));
        if id.starts_with("sn:") {
            let e = &mut inner.entries[i];
            Inner::go_dark(e);
            e.route = Route::Unplugged;
            e.rev += 1;
            inner.send_devices();
            inner.send_state(i, None);
        } else {
            inner.entries.remove(i);
            inner.send_devices();
        }
    }

    /// A connection asks for the lease of `path` (M5 4.1, 5): `invalid` when it holds one
    /// already, `busy` when another connection holds the path. Otherwise the lease is recorded
    /// and the call waits until the registry has ended every worker at the path, at most until
    /// `until`; then `camera`, and no lease is held. `holder` is the `client` of the
    /// connection's `hello`.
    pub fn lease(
        &self,
        conn: ConnId,
        holder: &str,
        path: &str,
        until: Instant,
    ) -> Result<(), (ErrorCode, String)> {
        let mut inner = self.lock();
        if let Some((held, _)) = inner.leases.iter().find(|(_, l)| l.conn == conn) {
            return Err((
                ErrorCode::Invalid,
                format!("lease: this connection already holds the lease of {held}"),
            ));
        }
        if let Some(l) = inner.leases.get(path) {
            return Err((ErrorCode::Busy, format!("{path} is leased by {}", l.holder)));
        }
        let serial = inner.next_lease;
        inner.next_lease += 1;
        inner.leases.insert(
            path.to_string(),
            Lease {
                conn,
                holder: holder.to_string(),
                serial,
                ready: false,
            },
        );
        loop {
            if inner.leases.get(path).is_some_and(|l| l.ready) {
                let ids: Vec<String> = inner
                    .entries
                    .iter()
                    .filter(|e| matches!(e.route, Route::Leased) && e.device.usb.path == path)
                    .map(|e| e.device.id.clone())
                    .collect();
                eprintln!("{}", names::log_leased(path, holder, &ids));
                return Ok(());
            }
            let now = Instant::now();
            if now >= until {
                break;
            }
            inner = self
                .lease_done
                .wait_timeout(inner, until - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        inner.leases.remove(path);
        inner.end_lease(path);
        Err((
            ErrorCode::Camera,
            "the device did not release within 15 s".to_string(),
        ))
    }

    /// The leases, for the registry thread.
    pub fn leases(&self) -> Vec<LeaseView> {
        self.lock()
            .leases
            .iter()
            .map(|(path, l)| (path.clone(), l.serial, l.ready))
            .collect()
    }

    /// The registry ended every worker at `path` for the lease `serial`: its reader replies.
    pub fn lease_ready(&self, path: &str, serial: u64) {
        let mut inner = self.lock();
        if let Some(l) = inner.leases.get_mut(path)
            && l.serial == serial
        {
            l.ready = true;
            drop(inner);
            self.lease_done.notify_all();
        }
    }

    /// The registry releases a plug's enumeration to the lease of its path (M5 5), before it
    /// ends its queue. A listed entry stays listed with `leased_by`, `available: false` and no
    /// video node, `pending` emptied and its `readback: false` leaves `null`; a `port:` entry
    /// is kept. Then a `devices` and a `state` event. Requests for it are answered at once
    /// from then on (`Route::Leased`). A hidden entry goes without an event, as at unplug;
    /// when the lease ended meanwhile, the plug is unplugged.
    pub fn lease_entry(&self, plug: PlugId) {
        let mut inner = self.lock();
        let Some(i) = inner.by_plug(plug) else {
            return;
        };
        let path = inner.entries[i].device.usb.path.clone();
        let Some(holder) = inner.leases.get(&path).map(|l| l.holder.clone()) else {
            drop(inner);
            return self.unplug(plug);
        };
        inner.startup.remove(&plug);
        if !inner.entries[i].announced {
            inner.entries.remove(i);
            drop(inner);
            self.startup_done.notify_all();
            return;
        }
        let e = &mut inner.entries[i];
        Inner::go_dark(e);
        e.route = Route::Leased;
        e.device.leased_by = Some(holder);
        e.rev += 1;
        inner.send_devices();
        inner.send_state(i, None);
        drop(inner);
        self.startup_done.notify_all();
    }

    /// The connection `conn` closed: its lease, if any, ends (M5 4.4).
    pub fn release(&self, conn: ConnId) {
        let mut inner = self.lock();
        let Some(path) = inner
            .leases
            .iter()
            .find(|(_, l)| l.conn == conn)
            .map(|(p, _)| p.clone())
        else {
            return;
        };
        if let Some(l) = inner.leases.remove(&path) {
            inner.end_lease(&path);
            eprintln!("{}", names::log_lease_ended(&path, &l.holder));
        }
    }

    /// The queues of every available supported device: for the deadline sweeper, and for a
    /// closing connection (its queued requests are dropped, 4.1 rule 9; its continuing action
    /// stopped, 5.6).
    pub fn queues(&self) -> Vec<Arc<DeviceQueue>> {
        self.lock()
            .entries
            .iter()
            .filter_map(|e| match &e.route {
                Route::Worker(q) => Some(q.clone()),
                _ => None,
            })
            .collect()
    }

    /// The listed devices, for tests.
    #[cfg(test)]
    pub fn devices(&self) -> Vec<Device> {
        self.lock().listed()
    }
}

#[cfg(test)]
mod tests;
