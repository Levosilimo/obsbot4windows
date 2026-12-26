use obsbot_device::contract::{CameraError, ControlRange, Transport};
use obsbot_windows::controls::{
    BRIGHTNESS, CC_EXPOSURE, CC_FOCUS, CC_ZOOM, CONTRAST, EXPOSURE_COMPENSATION, EXPOSURE_MODE,
    EXPOSURE_TIME, FLAG_AUTO, FLAG_MANUAL, FOCUS_ABSOLUTE, FOCUS_AUTO, GAIN, HUE, POWER_LINE,
    SATURATION, SHARPNESS, StandardControls, VP_BACKLIGHT_COMPENSATION, VP_BRIGHTNESS, VP_CONTRAST,
    VP_GAIN, VP_HUE, VP_POWERLINE_FREQUENCY, VP_SATURATION, VP_SHARPNESS, VP_WHITE_BALANCE,
    WHITE_BALANCE_AUTO, WHITE_BALANCE_TEMPERATURE, ZOOM_ABSOLUTE,
};
use obsbot_windows::error::KsError;
use obsbot_windows::xu::{KsChannel, KsRequest, TINY2LITE_XU_GUID, Xu};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Eq, PartialEq)]
enum Call {
    VpGet(i32),
    VpSet {
        property: i32,
        value: i32,
        flags: i32,
    },
    VpRange(i32),
    CcGet(i32),
    CcSet {
        property: i32,
        value: i32,
        flags: i32,
    },
    CcRange(i32),
}

#[derive(Clone)]
struct Store {
    vp: BTreeMap<i32, (i32, i32)>,
    cc: BTreeMap<i32, (i32, i32)>,
    vp_ranges: BTreeMap<i32, (i32, i32, i32, i32)>,
    cc_ranges: BTreeMap<i32, (i32, i32, i32, i32)>,
    calls: Vec<Call>,
    failure: Option<KsError>,
    range_failure: Option<KsError>,
}

#[derive(Clone)]
struct MockControls {
    store: Arc<Mutex<Store>>,
}

impl MockControls {
    fn new() -> Self {
        let vp = BTreeMap::from([
            (VP_BRIGHTNESS, (50, 2)),
            (VP_CONTRAST, (0, 2)),
            (VP_HUE, (50, 2)),
            (VP_SATURATION, (50, 2)),
            (VP_SHARPNESS, (50, 2)),
            (VP_WHITE_BALANCE, (4100, 1)),
            (VP_BACKLIGHT_COMPENSATION, (9, 2)),
            (VP_GAIN, (64, 2)),
            (VP_POWERLINE_FREQUENCY, (2, 0)),
        ]);
        let cc = BTreeMap::from([
            (CC_ZOOM, (0, 2)),
            (CC_EXPOSURE, (-2, 1)),
            (CC_FOCUS, (7, 1)),
        ]);
        let vp_ranges = BTreeMap::from([
            (VP_BRIGHTNESS, (0, 100, 1, 50)),
            (VP_CONTRAST, (0, 100, 1, 50)),
            (VP_HUE, (0, 100, 1, 50)),
            (VP_SATURATION, (0, 100, 1, 50)),
            (VP_SHARPNESS, (0, 100, 1, 50)),
            (VP_WHITE_BALANCE, (2000, 10000, 100, 5000)),
            (VP_BACKLIGHT_COMPENSATION, (0, 18, 1, 9)),
            (VP_GAIN, (1, 64, 1, 1)),
            (VP_POWERLINE_FREQUENCY, (0, 3, 1, 3)),
        ]);
        let cc_ranges = BTreeMap::from([
            (CC_ZOOM, (0, 100, 1, 0)),
            (CC_EXPOSURE, (-13, -2, 1, -5)),
            (CC_FOCUS, (0, 100, 1, 0)),
        ]);
        Self {
            store: Arc::new(Mutex::new(Store {
                vp,
                cc,
                vp_ranges,
                cc_ranges,
                calls: Vec::new(),
                failure: None,
                range_failure: None,
            })),
        }
    }

    fn calls(&self) -> Vec<Call> {
        self.store.lock().unwrap().calls.clone()
    }

    fn clear_calls(&self) {
        self.store.lock().unwrap().calls.clear();
    }

    fn set_failure(&self, failure: Option<KsError>) {
        self.store.lock().unwrap().failure = failure;
    }

    fn set_range_failure(&self, failure: Option<KsError>) {
        self.store.lock().unwrap().range_failure = failure;
    }
}

impl StandardControls for MockControls {
    fn vp_get(&mut self, property: i32) -> std::result::Result<(i32, i32), KsError> {
        let mut store = self.store.lock().unwrap();
        store.calls.push(Call::VpGet(property));
        if let Some(failure) = store.failure.clone() {
            return Err(failure);
        }
        store
            .vp
            .get(&property)
            .copied()
            .ok_or_else(|| KsError::Rejected(format!("no proc amp property {property}")))
    }

    fn vp_set(
        &mut self,
        property: i32,
        value: i32,
        flags: i32,
    ) -> std::result::Result<(), KsError> {
        let mut store = self.store.lock().unwrap();
        store.calls.push(Call::VpSet {
            property,
            value,
            flags,
        });
        if let Some(failure) = store.failure.clone() {
            return Err(failure);
        }
        if property == VP_WHITE_BALANCE {
            let current = store.vp.get(&property).map(|row| row.0).unwrap_or(5000);
            if flags as u32 & FLAG_AUTO != 0 {
                store.vp.insert(property, (current, 1));
            } else {
                store.vp.insert(property, (value, 2));
            }
            return Ok(());
        }
        if property == VP_POWERLINE_FREQUENCY {
            store.vp.insert(property, (value, 0));
            return Ok(());
        }
        store.vp.insert(property, (value, flags));
        Ok(())
    }

    fn vp_range(&mut self, property: i32) -> std::result::Result<(i32, i32, i32, i32), KsError> {
        let mut store = self.store.lock().unwrap();
        store.calls.push(Call::VpRange(property));
        if let Some(failure) = store.range_failure.clone() {
            return Err(failure);
        }
        store
            .vp_ranges
            .get(&property)
            .copied()
            .ok_or_else(|| KsError::Rejected(format!("no proc amp property {property}")))
    }

    fn cc_get(&mut self, property: i32) -> std::result::Result<(i32, i32), KsError> {
        let mut store = self.store.lock().unwrap();
        store.calls.push(Call::CcGet(property));
        if let Some(failure) = store.failure.clone() {
            return Err(failure);
        }
        store
            .cc
            .get(&property)
            .copied()
            .ok_or_else(|| KsError::Rejected(format!("no camera property {property}")))
    }

    fn cc_set(
        &mut self,
        property: i32,
        value: i32,
        flags: i32,
    ) -> std::result::Result<(), KsError> {
        let mut store = self.store.lock().unwrap();
        store.calls.push(Call::CcSet {
            property,
            value,
            flags,
        });
        if let Some(failure) = store.failure.clone() {
            return Err(failure);
        }
        if property == CC_EXPOSURE {
            let current = store.cc.get(&property).map(|row| row.0).unwrap_or(-2);
            if flags as u32 & FLAG_AUTO != 0 {
                store.cc.insert(property, (current, 1));
            } else {
                store.cc.insert(property, (value.clamp(-13, -2), 2));
            }
            return Ok(());
        }
        if property == CC_FOCUS && flags as u32 & FLAG_AUTO != 0 {
            let current = store.cc.get(&property).map(|row| row.0).unwrap_or(0);
            store.cc.insert(property, (current, 1));
            return Ok(());
        }
        store.cc.insert(property, (value, 2));
        Ok(())
    }

    fn cc_range(&mut self, property: i32) -> std::result::Result<(i32, i32, i32, i32), KsError> {
        let mut store = self.store.lock().unwrap();
        store.calls.push(Call::CcRange(property));
        if let Some(failure) = store.range_failure.clone() {
            return Err(failure);
        }
        store
            .cc_ranges
            .get(&property)
            .copied()
            .ok_or_else(|| KsError::Rejected(format!("no camera property {property}")))
    }
}

struct DummyChannel;

impl KsChannel for DummyChannel {
    fn property(
        &mut self,
        _request: KsRequest,
        _data: &mut [u8],
    ) -> std::result::Result<u32, KsError> {
        Err(KsError::Io(
            "extension unit is unused in the controls tests".into(),
        ))
    }
}

fn transport(mock: &MockControls) -> Xu<DummyChannel> {
    Xu::new(DummyChannel, TINY2LITE_XU_GUID, 2).with_controls(Box::new(mock.clone()))
}

fn range(min: i32, max: i32, step: i32, default: i32) -> Option<ControlRange> {
    Some(ControlRange {
        min,
        max,
        step,
        default,
    })
}

#[test]
fn ranges_match_the_measured_windows_values_for_all_mapped_controls() {
    let mock = MockControls::new();
    let mut t = transport(&mock);
    let rows = [
        (BRIGHTNESS, range(0, 100, 1, 50)),
        (CONTRAST, range(0, 100, 1, 50)),
        (SATURATION, range(0, 100, 1, 50)),
        (HUE, range(0, 100, 1, 50)),
        (SHARPNESS, range(0, 100, 1, 50)),
        (EXPOSURE_COMPENSATION, range(0, 18, 1, 9)),
        (GAIN, range(1, 64, 1, 1)),
        (WHITE_BALANCE_AUTO, range(0, 1, 1, 1)),
        (WHITE_BALANCE_TEMPERATURE, range(2000, 10000, 100, 5000)),
        (EXPOSURE_MODE, range(0, 1, 1, 0)),
        (EXPOSURE_TIME, range(1, 2500, 1, 313)),
        (FOCUS_AUTO, range(0, 1, 1, 1)),
        (FOCUS_ABSOLUTE, range(0, 100, 1, 0)),
        (POWER_LINE, range(0, 3, 1, 3)),
        (ZOOM_ABSOLUTE, range(0, 100, 1, 0)),
    ];
    for (id, expected) in rows {
        assert_eq!(t.ctrl_range(id), Ok(expected), "{id:#010x}");
    }
    assert_eq!(t.ctrl_range(0), Ok(None));
    assert_eq!(t.ctrl_range(0x0001_0001), Ok(None));
    let calls = mock.calls();
    assert!(calls.contains(&Call::VpRange(VP_BRIGHTNESS)));
    assert!(calls.contains(&Call::VpRange(VP_POWERLINE_FREQUENCY)));
    assert!(calls.contains(&Call::CcRange(CC_EXPOSURE)));
    assert!(calls.contains(&Call::CcRange(CC_FOCUS)));
    assert!(calls.contains(&Call::CcRange(CC_ZOOM)));
    assert_eq!(
        calls
            .iter()
            .filter(|call| **call == Call::VpRange(VP_WHITE_BALANCE))
            .count(),
        1
    );
}

#[test]
fn every_plain_value_maps_to_its_backend_property_and_manual_flag() {
    let rows = [
        (
            BRIGHTNESS,
            75,
            Call::VpSet {
                property: VP_BRIGHTNESS,
                value: 75,
                flags: FLAG_MANUAL,
            },
            75,
        ),
        (
            CONTRAST,
            40,
            Call::VpSet {
                property: VP_CONTRAST,
                value: 40,
                flags: FLAG_MANUAL,
            },
            40,
        ),
        (
            SATURATION,
            40,
            Call::VpSet {
                property: VP_SATURATION,
                value: 40,
                flags: FLAG_MANUAL,
            },
            40,
        ),
        (
            HUE,
            40,
            Call::VpSet {
                property: VP_HUE,
                value: 40,
                flags: FLAG_MANUAL,
            },
            40,
        ),
        (
            SHARPNESS,
            40,
            Call::VpSet {
                property: VP_SHARPNESS,
                value: 40,
                flags: FLAG_MANUAL,
            },
            40,
        ),
        (
            EXPOSURE_COMPENSATION,
            5,
            Call::VpSet {
                property: VP_BACKLIGHT_COMPENSATION,
                value: 5,
                flags: FLAG_MANUAL,
            },
            5,
        ),
        (
            POWER_LINE,
            1,
            Call::VpSet {
                property: VP_POWERLINE_FREQUENCY,
                value: 1,
                flags: FLAG_MANUAL,
            },
            1,
        ),
        (
            ZOOM_ABSOLUTE,
            50,
            Call::CcSet {
                property: CC_ZOOM,
                value: 50,
                flags: FLAG_MANUAL,
            },
            50,
        ),
    ];
    for (id, target, expected_call, readback) in rows {
        let mock = MockControls::new();
        let mut t = transport(&mock);
        assert_eq!(t.ctrl_set(id, target), Ok(()), "{id:#010x}");
        assert!(mock.calls().contains(&expected_call), "{id:#010x}");
        assert_eq!(t.ctrl_get(id), Ok(readback), "{id:#010x}");
    }
}

#[test]
fn automatic_controls_map_flags_and_preserve_the_current_value() {
    let mock = MockControls::new();
    let mut t = transport(&mock);

    assert_eq!(t.ctrl_get(EXPOSURE_MODE), Ok(0));
    mock.clear_calls();
    assert_eq!(t.ctrl_set(EXPOSURE_MODE, 1), Ok(()));
    assert_eq!(
        mock.calls(),
        vec![
            Call::CcGet(CC_EXPOSURE),
            Call::CcSet {
                property: CC_EXPOSURE,
                value: -2,
                flags: FLAG_MANUAL
            },
        ]
    );
    assert_eq!(t.ctrl_get(EXPOSURE_MODE), Ok(1));
    mock.clear_calls();
    assert_eq!(t.ctrl_set(EXPOSURE_MODE, 0), Ok(()));
    assert_eq!(mock.calls()[0], Call::CcGet(CC_EXPOSURE));
    assert_eq!(
        mock.calls()[1],
        Call::CcSet {
            property: CC_EXPOSURE,
            value: -2,
            flags: FLAG_AUTO as i32
        }
    );
    assert_eq!(t.ctrl_get(EXPOSURE_MODE), Ok(0));
    mock.clear_calls();
    assert!(matches!(
        t.ctrl_set(EXPOSURE_MODE, 2),
        Err(CameraError::Rejected(_))
    ));
    assert!(mock.calls().is_empty());

    assert_eq!(t.ctrl_get(WHITE_BALANCE_AUTO), Ok(1));
    mock.clear_calls();
    assert_eq!(t.ctrl_set(WHITE_BALANCE_AUTO, 0), Ok(()));
    assert_eq!(
        mock.calls()[1],
        Call::VpSet {
            property: VP_WHITE_BALANCE,
            value: 4100,
            flags: 2
        }
    );
    assert_eq!(t.ctrl_get(WHITE_BALANCE_AUTO), Ok(0));
    mock.clear_calls();
    assert_eq!(t.ctrl_set(WHITE_BALANCE_AUTO, 1), Ok(()));
    assert_eq!(
        mock.calls()[1],
        Call::VpSet {
            property: VP_WHITE_BALANCE,
            value: 4100,
            flags: 1
        }
    );
    assert_eq!(t.ctrl_get(WHITE_BALANCE_AUTO), Ok(1));

    assert_eq!(t.ctrl_get(FOCUS_AUTO), Ok(1));
    mock.clear_calls();
    assert_eq!(t.ctrl_set(FOCUS_AUTO, 0), Ok(()));
    assert_eq!(
        mock.calls()[1],
        Call::CcSet {
            property: CC_FOCUS,
            value: 7,
            flags: 2
        }
    );
    assert_eq!(t.ctrl_get(FOCUS_AUTO), Ok(0));
    mock.clear_calls();
    assert_eq!(t.ctrl_set(FOCUS_AUTO, 1), Ok(()));
    assert_eq!(
        mock.calls()[1],
        Call::CcSet {
            property: CC_FOCUS,
            value: 7,
            flags: 1
        }
    );
    assert_eq!(t.ctrl_get(FOCUS_AUTO), Ok(1));

    for (id, bad) in [
        (WHITE_BALANCE_AUTO, 2),
        (WHITE_BALANCE_AUTO, -1),
        (FOCUS_AUTO, 2),
        (FOCUS_AUTO, -1),
    ] {
        assert!(matches!(t.ctrl_set(id, bad), Err(CameraError::Rejected(_))));
    }
}

#[test]
fn manual_controls_are_refused_while_their_automatic_control_is_on() {
    let mock = MockControls::new();
    let mut t = transport(&mock);

    let cases = [
        (
            WHITE_BALANCE_TEMPERATURE,
            3800,
            Call::VpGet(VP_WHITE_BALANCE),
            "0x0098091a",
        ),
        (EXPOSURE_TIME, 1250, Call::CcGet(CC_EXPOSURE), "0x009a0902"),
        (GAIN, 10, Call::CcGet(CC_EXPOSURE), "0x00980913"),
        (FOCUS_ABSOLUTE, 20, Call::CcGet(CC_FOCUS), "0x009a090a"),
    ];
    for (id, value, gate_read, hex) in cases {
        mock.clear_calls();
        let result = t.ctrl_set(id, value);
        assert!(
            matches!(&result, Err(CameraError::Rejected(message)) if message.contains(hex) && message.contains("automatic")),
            "{id:#010x}: {result:?}"
        );
        let calls = mock.calls();
        assert_eq!(calls, vec![gate_read], "{id:#010x}");
        assert!(
            !calls
                .iter()
                .any(|call| matches!(call, Call::VpSet { .. } | Call::CcSet { .. })),
            "{id:#010x}"
        );
    }

    assert_eq!(t.ctrl_set(EXPOSURE_MODE, 1), Ok(()));
    mock.clear_calls();
    assert_eq!(t.ctrl_set(EXPOSURE_TIME, 1250), Ok(()));
    assert_eq!(
        mock.calls()[1],
        Call::CcSet {
            property: CC_EXPOSURE,
            value: -3,
            flags: 2
        }
    );
    assert_eq!(t.ctrl_get(EXPOSURE_TIME), Ok(1250));
    mock.clear_calls();
    assert_eq!(t.ctrl_set(GAIN, 10), Ok(()));
    assert_eq!(
        mock.calls()[1],
        Call::VpSet {
            property: VP_GAIN,
            value: 10,
            flags: 2
        }
    );
    assert_eq!(t.ctrl_get(GAIN), Ok(10));

    assert_eq!(t.ctrl_set(WHITE_BALANCE_AUTO, 0), Ok(()));
    mock.clear_calls();
    assert_eq!(t.ctrl_set(WHITE_BALANCE_TEMPERATURE, 3800), Ok(()));
    assert_eq!(
        mock.calls()[1],
        Call::VpSet {
            property: VP_WHITE_BALANCE,
            value: 3800,
            flags: 2
        }
    );
    assert_eq!(t.ctrl_get(WHITE_BALANCE_TEMPERATURE), Ok(3800));

    assert_eq!(t.ctrl_set(FOCUS_AUTO, 0), Ok(()));
    mock.clear_calls();
    assert_eq!(t.ctrl_set(FOCUS_ABSOLUTE, 20), Ok(()));
    assert_eq!(
        mock.calls()[1],
        Call::CcSet {
            property: CC_FOCUS,
            value: 20,
            flags: 2
        }
    );
    assert_eq!(t.ctrl_get(FOCUS_ABSOLUTE), Ok(20));
}

#[test]
fn exposure_time_converts_between_units_and_log2_steps_and_clamps() {
    let mock = MockControls::new();
    let mut t = transport(&mock);
    assert_eq!(t.ctrl_set(EXPOSURE_MODE, 1), Ok(()));
    for (units, log2, readback) in [
        (1, -13, 1),
        (625, -4, 625),
        (1250, -3, 1250),
        (2500, -2, 2500),
        (330, -5, 313),
        (3000, -2, 2500),
    ] {
        mock.clear_calls();
        assert_eq!(t.ctrl_set(EXPOSURE_TIME, units), Ok(()), "{units}");
        assert_eq!(
            mock.calls()[1],
            Call::CcSet {
                property: CC_EXPOSURE,
                value: log2,
                flags: 2
            },
            "{units}"
        );
        assert_eq!(t.ctrl_get(EXPOSURE_TIME), Ok(readback), "{units}");
    }
    for bad in [0, -1, i32::MIN] {
        mock.clear_calls();
        let result = t.ctrl_set(EXPOSURE_TIME, bad);
        assert!(
            matches!(&result, Err(CameraError::Rejected(message)) if message.contains("0x009a0902")),
            "{bad}: {result:?}"
        );
        assert!(
            !mock
                .calls()
                .iter()
                .any(|call| matches!(call, Call::CcSet { .. })),
            "{bad}: {:?}",
            mock.calls()
        );
    }
}

#[test]
fn backend_errors_keep_their_kind_and_name_the_control() {
    let mock = MockControls::new();
    let mut t = transport(&mock);
    let cases = [
        (KsError::Gone, "gone"),
        (KsError::Rejected("refused".into()), "refused"),
        (KsError::NoAnswer("timed out".into()), "timed out"),
        (KsError::Io("broken pipe".into()), "broken pipe"),
        (KsError::MoreData(4), "4-byte buffer"),
    ];
    for (failure, needle) in cases {
        mock.set_failure(Some(failure.clone()));
        let get = t.ctrl_get(BRIGHTNESS);
        let set = t.ctrl_set(BRIGHTNESS, 40);
        let matches_kind = match failure {
            KsError::Gone => {
                matches!(get, Err(CameraError::Gone)) && matches!(set, Err(CameraError::Gone))
            }
            KsError::Rejected(_) => {
                matches!(&get, Err(CameraError::Rejected(message)) if message.contains("0x00980900") && message.contains(needle))
                    && matches!(&set, Err(CameraError::Rejected(message)) if message.contains("0x00980900") && message.contains(needle))
            }
            KsError::NoAnswer(_) => {
                matches!(&get, Err(CameraError::NoAnswer(message)) if message.contains(needle))
                    && matches!(&set, Err(CameraError::NoAnswer(message)) if message.contains(needle))
            }
            KsError::Io(_) | KsError::MoreData(_) => {
                matches!(&get, Err(CameraError::Io(message)) if message.contains(needle))
                    && matches!(&set, Err(CameraError::Io(message)) if message.contains(needle))
            }
        };
        assert!(matches_kind, "{needle}: get={get:?} set={set:?}");
    }
    mock.set_failure(None);
    mock.set_range_failure(Some(KsError::Gone));
    assert!(matches!(t.ctrl_range(BRIGHTNESS), Err(CameraError::Gone)));
    mock.set_range_failure(Some(KsError::Rejected("no property".into())));
    assert!(matches!(
        &t.ctrl_range(BRIGHTNESS),
        Err(CameraError::Rejected(message)) if message.contains("no property")
    ));
    assert_eq!(t.ctrl_range(WHITE_BALANCE_AUTO), Ok(range(0, 1, 1, 1)));
    mock.set_range_failure(None);
}

#[test]
fn unknown_controls_and_a_missing_backend_report_errors() {
    let mock = MockControls::new();
    let mut t = transport(&mock);
    for id in [0u32, 0x0001_0001, 0x0098_0904] {
        assert_eq!(t.ctrl_range(id), Ok(None));
        assert!(matches!(
            &t.ctrl_get(id),
            Err(CameraError::Io(message)) if message.contains(&format!("{id:#010x}")) && message.contains("not mapped")
        ));
        assert!(matches!(
            &t.ctrl_set(id, 5),
            Err(CameraError::Io(message)) if message.contains("not mapped")
        ));
    }
    assert!(mock.calls().is_empty());

    let mut bare = Xu::new(DummyChannel, TINY2LITE_XU_GUID, 2);
    assert!(matches!(
        &bare.ctrl_get(BRIGHTNESS),
        Err(CameraError::Io(message)) if message.contains("not attached")
    ));
    assert!(matches!(
        &bare.ctrl_set(BRIGHTNESS, 5),
        Err(CameraError::Io(message)) if message.contains("not attached")
    ));
    assert!(matches!(
        &bare.ctrl_range(BRIGHTNESS),
        Err(CameraError::Io(message)) if message.contains("not attached")
    ));
    assert_eq!(bare.ctrl_range(0), Ok(None));
}
