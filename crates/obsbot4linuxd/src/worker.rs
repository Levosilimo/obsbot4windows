// SPDX-License-Identifier: GPL-3.0-or-later

//! The worker of one supported device (5.1, 5.2, 5.5 to 5.7): the only code that touches the
//! device. Written in task b-07-worker.

use crate::Timing;
use crate::daemon::Fatal;
use crate::identity::{PortReason, Series};
use crate::names;
use crate::outbound::ok_line;
use crate::pending::Pending;
use crate::queue::{self, DeviceQueue, Job, Work};
use crate::schedule::Schedule;
use crate::table::{Cause, PlugId, Table};
use obsbot_device::contract::{
    Bus, Camera, CameraError, Ctx, Found, Group, ModelEntry, Motion, Need, Tier,
};
use obsbot_proto::validate::{Fit, check_value, leaves, validate_get};
use obsbot_proto::values::is_raw;
use obsbot_proto::{Description, OkBody, Params, Patch, RevState, State, Warning, port_id};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Everything a worker gets from the registry thread when its device is plugged in.
pub struct Plugged {
    pub plug: PlugId,
    pub found: Found,
    pub model: &'static ModelEntry,
    pub bus: Arc<dyn Bus>,
    pub table: Arc<Table>,
    pub queue: Arc<DeviceQueue>,
    pub timing: Timing,
}

/// Starts the worker thread `worker <usb path>`; a panic in it is fatal (5.9).
pub fn spawn(p: Plugged, fatal: Arc<Fatal>) -> io::Result<JoinHandle<()>> {
    let name = format!("worker {}", p.found.usb.path);
    crate::daemon::critical(name, fatal, move || run(p))
}

/// One worker's view of its device. `state` holds the values and `unread`; `pending` is kept
/// in `pending` and copied into the published state by `published`.
pub(crate) struct Worker {
    pub plug: PlugId,
    /// The USB path of the enumeration: names the device in logs until it is listed.
    pub usb_path: String,
    pub cam: Box<dyn Camera>,
    pub desc: Description,
    pub plan: Vec<Group>,
    /// `Camera::motion` of every action of the description, asked once at open.
    pub motion: BTreeMap<String, Motion>,
    pub model: &'static ModelEntry,
    pub table: Arc<Table>,
    pub queue: Arc<DeviceQueue>,
    pub timing: Timing,
    pub state: State,
    pub pending: Pending,
    pub schedule: Schedule,
    pub series: Series,
    /// After a frame with a `restart` warning: nothing is sent until then (5.6).
    pub quiet_until: Option<Instant>,
    /// `(leaf, raw value)` pairs already logged (4.2).
    pub raw_logged: BTreeSet<(String, String)>,
}

/// The worker's whole life: open, first identity attempt and first read, announce, then the
/// loop of batches and ticks until the device becomes unavailable or the daemon stops.
pub fn run(p: Plugged) {
    let cam = match p.bus.open(&p.found) {
        Ok(cam) => cam,
        Err(e) => return open_failed(&p, &e),
    };
    let mut w = Worker::new(&p, cam);
    w.queue.set_stops(
        w.motion
            .iter()
            .filter(|(_, m)| **m == Motion::Stop)
            .map(|(name, _)| name.clone())
            .collect(),
    );
    w.table.describe(w.plug, w.desc.clone());
    if let Some(need) = w.series.at_plug_in() {
        w.attempt(need);
    }
    let retry = w.first_read();
    w.schedule = Schedule::new(Instant::now(), &w.timing);
    for name in retry {
        w.schedule.touched_read(&name, false);
    }
    w.table.announce(
        w.plug,
        w.series.serial.as_deref(),
        w.series.reason(),
        w.series.firmware.as_deref(),
        w.published(),
    );
    loop {
        if w.queue.is_ended() {
            w.end();
            return;
        }
        if w.queue.is_shutdown() {
            w.own_stops(w.queue.take_all());
            w.queue.close();
            return;
        }
        if let Some(until) = w.quiet_until {
            if until > Instant::now() {
                w.queue.wait_quiet(until);
                continue;
            }
            w.quiet_until = None;
        }
        if w.queue.len() > 0 {
            let jobs = w.queue.take_all();
            w.serve(jobs);
            continue;
        }
        if w.pending
            .next_settle()
            .is_some_and(|at| at <= Instant::now())
        {
            w.settle();
            continue;
        }
        if let Some(tier) = w.schedule.due(Instant::now()) {
            w.tick(tier);
            continue;
        }
        let next = w.schedule.next_due();
        w.queue
            .wait(w.pending.next_settle().map_or(next, |at| at.min(next)));
    }
}

/// The camera could not be opened (decision 17): the device is listed with every leaf unread,
/// `get` is answered from that state, `set` and `do` with `camera`; nothing is sent.
fn open_failed(p: &Plugged, e: &CameraError) {
    let id = port_id(&p.found.usb.path);
    eprintln!("{}", names::log_open_failed(&id, &e.to_string()));
    p.table
        .announce(p.plug, None, PortReason::NoSerial, None, State::new(true));
    let empty = Description::default();
    loop {
        if p.queue.is_ended() {
            answer_ended(&p.queue, &p.table);
            return;
        }
        if p.queue.is_shutdown() {
            p.queue.close();
            return;
        }
        let jobs = p.queue.take_all();
        if jobs.is_empty() {
            p.queue.wait(Instant::now() + Duration::from_secs(1));
            continue;
        }
        for job in jobs {
            match &job.work {
                Work::Get(paths) => {
                    if let Some(paths) = paths
                        && let Err(r) = validate_get(&empty, paths)
                    {
                        job.fail(r.code, &r.message);
                        continue;
                    }
                    match p.table.current(p.plug) {
                        Some((rev, state)) => {
                            let state = match paths {
                                Some(paths) => state.select(paths),
                                None => state,
                            };
                            job.answer(ok_line(&job.id, OkBody::State(RevState { rev, state })));
                        }
                        None => p.table.route(&job.device).answer(&job),
                    }
                }
                Work::Set(_) | Work::Do { .. } => job.fail(
                    obsbot_proto::ErrorCode::Camera,
                    &format!("the camera could not be opened: {e}"),
                ),
            }
        }
    }
}

/// 5.6 "Unavailable": the device went; every queued request is answered as for an unavailable
/// device. Publishes nothing.
fn answer_ended(queue: &DeviceQueue, table: &Table) {
    for job in queue.close() {
        if job.out.is_some() {
            table.route(&job.device).answer(&job);
        }
    }
}

impl Worker {
    fn new(p: &Plugged, cam: Box<dyn Camera>) -> Worker {
        let desc = cam.description().clone();
        let motion = desc
            .actions
            .keys()
            .map(|name| (name.clone(), cam.motion(name)))
            .collect();
        Worker {
            plug: p.plug,
            usb_path: p.found.usb.path.clone(),
            plan: cam.poll_plan().to_vec(),
            motion,
            model: p.model,
            table: p.table.clone(),
            queue: p.queue.clone(),
            timing: p.timing,
            state: names::initial_state(&desc),
            pending: Pending::new(),
            schedule: Schedule::new(Instant::now(), &p.timing),
            series: Series::new(p.model.identity, p.model.firmware_query),
            quiet_until: None,
            raw_logged: BTreeSet::new(),
            desc,
            cam,
        }
    }

    /// The state requests are validated against: the camera's values with every `pending`
    /// value laid over its leaf, so that a value written but not yet shown counts as current
    /// for `requires` and for the asleep check (4.1 rule 5, decision of 2026-11-13).
    pub(crate) fn view(&self) -> State {
        let mut state = self.published();
        for (leaf, value) in &state.pending.clone() {
            state.set(leaf, value.clone());
        }
        state
    }

    /// The state the table publishes: what the camera showed, with `pending` and `unread`
    /// beside it (4.1 rules 3 and 4: until a read shows the write, the camera's value stands).
    pub(crate) fn published(&self) -> State {
        State {
            available: true,
            pending: self.pending.map(),
            unread: self.state.unread.clone(),
            values: self.state.values.clone(),
        }
    }

    pub(crate) fn publish(&mut self, cause: Cause) -> u64 {
        self.table.publish(self.plug, &self.published(), cause)
    }

    /// The id the device is logged under: its listed id, else its port id.
    fn log_id(&self) -> String {
        self.table
            .id_of(self.plug)
            .unwrap_or_else(|| port_id(&self.usb_path))
    }

    /// Every error of a camera operation passes here first (decision 22, 8.3): a frame the
    /// model's send table refused is logged; every other error is not logged here.
    pub(crate) fn failed(&self, error: &CameraError) {
        if let CameraError::NotInSendTable(message) = error {
            eprintln!("{}", names::log_refused_frame(&self.log_id(), message));
        }
    }

    /// The daemon's own stops at shutdown (5.9): the stop of a continuing action whose connection
    /// closed is sent, not dropped; every other queued job is dropped unsent. Nothing is sent
    /// during the quiet time after a `restart` write (5.6). The stop runs without a cut flag, so
    /// the shutdown does not cancel it; its deadline is the request deadline.
    fn own_stops(&mut self, jobs: Vec<Job>) {
        if self.quiet_until.is_some_and(|until| until > Instant::now()) {
            return;
        }
        for job in jobs {
            let Work::Do { action, .. } = &job.work else {
                continue;
            };
            if job.out.is_some() || !job.stop {
                continue;
            }
            let ctx = Ctx::new(Some(job.arrived + self.timing.request_deadline), None);
            if let Err(err) = self.cam.act(action, &Params::new(), &self.state, &ctx) {
                self.failed(&err);
            }
        }
    }

    /// The context of a poll, the first read and a touched re-read without a deadline: a stop
    /// cuts it at its next frame boundary.
    pub(crate) fn poll_ctx(&self) -> Ctx {
        Ctx::new(None, Some(self.queue.cut.clone()))
    }

    fn group(&self, name: &str) -> Option<Group> {
        self.plan.iter().find(|g| g.name == name).cloned()
    }

    /// Reads one group (5.7); `true` when the camera answered.
    pub(crate) fn read_group(&mut self, name: &str, ctx: &Ctx) -> bool {
        let Some(group) = self.group(name) else {
            return false;
        };
        if self.state.asleep() && !group.asleep {
            if group.tier == Tier::Touched {
                for leaf in &group.leaves {
                    if !self.state.unread.contains(leaf) {
                        self.state.unread.push(leaf.clone());
                    }
                }
                self.schedule.touched_read(name, false);
            }
            return false;
        }
        let was_asleep = self.state.asleep();
        match self.cam.read(name, ctx) {
            Ok(values) => {
                for leaf in &group.leaves {
                    let v = values.get(leaf).cloned().unwrap_or(Value::Null);
                    if let Value::String(text) = &v
                        && is_raw(text)
                        && self.raw_logged.insert((leaf.clone(), text.clone()))
                    {
                        eprintln!("{}", names::log_raw(&self.log_id(), leaf, text));
                    }
                    self.state.set(leaf, v);
                    self.state.unread.retain(|u| u != leaf);
                }
                if !was_asleep && self.state.asleep() {
                    self.unread_not_kept();
                }
                self.pending
                    .group_read(&self.desc.settings, &values, Instant::now());
                true
            }
            Err(e) => {
                self.failed(&e);
                for leaf in &group.leaves {
                    if !self.state.unread.contains(leaf) {
                        self.state.unread.push(leaf.clone());
                    }
                }
                false
            }
        }
    }

    /// 4.2, 5.7: the read that shows the camera asleep. The groups that are neither read
    /// asleep nor kept by the camera while asleep keep their last values, but those no longer
    /// say where the camera is: their leaves are `unread` until the first read after the wake.
    fn unread_not_kept(&mut self) {
        for group in self.plan.iter().filter(|g| !g.asleep && !g.kept_asleep) {
            for leaf in &group.leaves {
                if !self.state.unread.contains(leaf) {
                    self.state.unread.push(leaf.clone());
                }
            }
        }
    }

    /// 5.2 steps 3 and 4: the group holding `asleep` first, then every other group in plan
    /// order. Returns the `touched` groups whose read did not happen or failed.
    fn first_read(&mut self) -> Vec<String> {
        let mut retry = Vec::new();
        let status = self
            .plan
            .iter()
            .find(|g| g.leaves.iter().any(|l| l == "asleep"))
            .map(|g| g.name.clone());
        let mut asleep = false;
        if let Some(name) = &status {
            self.read_group(name, &self.poll_ctx());
            asleep = self.state.asleep();
        }
        self.series.after_first_status(asleep);
        for group in self.plan.clone() {
            if Some(&group.name) == status.as_ref() {
                continue;
            }
            if self.queue.halt.load(Ordering::SeqCst) {
                break;
            }
            if asleep && !group.asleep {
                continue;
            }
            let ok = self.read_group(&group.name, &self.poll_ctx());
            if group.tier == Tier::Touched && !ok {
                retry.push(group.name.clone());
            }
        }
        retry
    }

    /// One tick of a periodic tier (5.7).
    fn tick(&mut self, tier: Tier) {
        let was_asleep = self.state.asleep();
        let topics = self.table.topics();
        if tier == self.model.identity_tier
            && let Some(need) = self.series.at_tick(!was_asleep)
        {
            self.attempt(need);
        }
        for name in self.schedule.groups(&self.plan, tier, &topics, was_asleep) {
            // A device that went or a daemon that stops serves nothing more: the loop of `run`
            // answers the queue (5.6 "Unavailable").
            if self.queue.halt.load(Ordering::SeqCst) {
                break;
            }
            if self.queue.len() > 0 {
                let jobs = self.queue.take_all();
                self.serve(jobs);
            }
            // A `restart` write in that batch: nothing more is sent until the quiet time ends
            // (5.6 "Restart").
            if self.queue.halt.load(Ordering::SeqCst) || self.quiet_until.is_some() {
                break;
            }
            let ok = self.read_group(&name, &self.poll_ctx());
            if self.group(&name).is_some_and(|g| g.tier == Tier::Touched) {
                self.schedule.touched_read(&name, ok);
            }
        }
        self.schedule.ticked(tier, Instant::now(), &self.timing);
        self.publish(Cause::Poll);
        if was_asleep && !self.state.asleep() && self.quiet_until.is_none() {
            self.wake();
        }
    }

    /// The settle read (5.6, #335): a pending leaf whose bound has passed gets one read of its
    /// group, so that `pending` ends within `settle_ms` and the camera's value stands, also
    /// when the camera kept another value than the one written. A group whose tier is not
    /// slower than the leaf's `settle_ms` is not read here: its own tier ends `pending` in time.
    fn settle(&mut self) {
        let leaves = self.pending.settle_due(Instant::now());
        let topics = self.table.topics();
        let slower = |g: &Group, leaf: &str| {
            let settle = self.desc.settings.get(leaf).and_then(|s| s.settle_ms);
            let settle = Duration::from_millis(u64::from(settle.unwrap_or(0)));
            self.timing
                .period(crate::schedule::effective(g, &topics))
                .is_none_or(|period| period > settle)
        };
        let groups: Vec<String> = self
            .plan
            .iter()
            .filter(|g| leaves.iter().any(|l| g.leaves.contains(l) && slower(g, l)))
            .map(|g| g.name.clone())
            .collect();
        if groups.is_empty() {
            return;
        }
        for name in groups {
            if self.queue.halt.load(Ordering::SeqCst) {
                break;
            }
            if self.queue.len() > 0 {
                let jobs = self.queue.take_all();
                self.serve(jobs);
            }
            // A `restart` write in that batch: nothing more is sent until the quiet time ends
            // (5.6 "Restart").
            if self.queue.halt.load(Ordering::SeqCst) || self.quiet_until.is_some() {
                break;
            }
            self.read_group(&name, &self.poll_ctx());
        }
        self.publish(Cause::Poll);
    }

    /// The camera woke (5.7 "Wake and retries"): every group with a leaf in `unread` or
    /// `pending` is read now, the `touched` ones included, and the next tick of each tier read
    /// counts from here.
    pub(crate) fn wake(&mut self) {
        if let Some(need) = self.series.at_wake() {
            self.attempt(need);
        }
        // A pending leaf's group is read as well: this read ends `pending` or starts its bound
        // (5.6, 5.7), where a settle read while asleep could not.
        let mut leaves = self.state.unread.clone();
        leaves.extend(self.pending.map().into_keys());
        let groups = Schedule::wake_groups(&self.plan, &leaves);
        for name in &groups {
            if self.queue.halt.load(Ordering::SeqCst) {
                break;
            }
            let ok = self.read_group(name, &self.poll_ctx());
            if self.group(name).is_some_and(|g| g.tier == Tier::Touched) {
                self.schedule.touched_read(name, ok);
            }
        }
        let topics = self.table.topics();
        self.schedule
            .woke(&self.plan, &groups, &topics, Instant::now(), &self.timing);
        self.publish(Cause::Poll);
    }

    /// One identity attempt (5.5).
    fn attempt(&mut self, need: Need) {
        let ctx = Ctx::new(None, Some(self.queue.halt.clone()));
        let got = self.cam.identity(need, &ctx);
        if let Err(e) = &got {
            self.failed(e);
        }
        self.series.answered(got.ok().as_ref());
        self.table.identity(
            self.plug,
            self.series.serial.as_deref(),
            self.series.firmware.as_deref(),
        );
    }

    /// The device went (5.6 "Unavailable").
    fn end(&mut self) {
        answer_ended(&self.queue, &self.table);
    }

    /// Plans one batch of the queued requests and runs it; the requests the plan does not take
    /// go back to the front of the queue.
    fn serve(&mut self, mut jobs: Vec<Job>) {
        let desc = &self.desc;
        // 4.1 rule 9: the one leaf of a `set` whose value the setting can take.
        let single_leaf = |patch: &Patch| {
            let mut found = leaves(desc, patch).ok()?;
            let (leaf, value) = found.pop().filter(|_| found.is_empty())?;
            let setting = desc.settings.get(&leaf)?;
            // a read-only leaf takes only `null`, and only where `writable_null`
            ((!setting.readonly || value.is_null())
                && check_value(setting, &value, Fit::Write).is_ok())
            .then_some(leaf)
        };
        // 5.6 "Restart": a `set` with a leaf whose setting warns `restart`, or a `do` whose
        // action does.
        let restarts = |job: &Job| match &job.work {
            Work::Set(patch) => leaves(desc, patch).is_ok_and(|found| {
                found.iter().any(|(leaf, _)| {
                    desc.settings
                        .get(leaf)
                        .is_some_and(|s| s.warning.contains(&Warning::Restart))
                })
            }),
            Work::Do { action, .. } => desc
                .actions
                .get(action)
                .is_some_and(|a| a.warning.contains(&Warning::Restart)),
            Work::Get(_) => false,
        };
        let plan = queue::plan(&jobs, restarts, single_leaf);
        if plan.take == 0 {
            return;
        }
        let rest = jobs.split_off(plan.take);
        // 4.1 rule 2: the sweeper must not answer a queued request before this batch.
        self.queue.start(&jobs, rest);
        self.batch(jobs, plan.coalesced);
        self.queue.served();
    }
}

#[cfg(test)]
mod tests;
