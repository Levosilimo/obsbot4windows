use obsbot_device::contract::CameraError;
use obsbot_device::contract::Transport;
use obsbot_windows::device_path::{directshow_matches, normalise_device_path};
use obsbot_windows::error::KsError;
use obsbot_windows::guid::XuGuid;
use obsbot_windows::hresult::{
    E_ACCESS_DENIED, E_FAIL, ERROR_DEVICE_NOT_AVAILABLE_HR, ERROR_DEVICE_NOT_CONNECTED_HR,
    ERROR_DEVICE_REMOVED_HR, ERROR_GEN_FAILURE_HR, ERROR_INSUFFICIENT_BUFFER_HR,
    ERROR_INVALID_PARAMETER_HR, ERROR_IO_DEVICE_HR, ERROR_MORE_DATA_HR, ERROR_NO_SUCH_DEVICE_HR,
    ERROR_NOT_FOUND_HR, ERROR_NOT_SUPPORTED_HR, ERROR_OPERATION_ABORTED_HR,
    ERROR_SHUTDOWN_IN_PROGRESS_HR, ERROR_TIMEOUT_HR, ERROR_WAIT_TIMEOUT_HR, MF_E_SHUTDOWN_HR,
    classify_hresult, is_gone, open_error,
};
use obsbot_windows::topology::{
    KSNODETYPE_DEV_SPECIFIC, TopologyNode, XuSource, open_xu, select_xu_nodes,
};
use obsbot_windows::xu::{
    KS_GET, KS_SET, KS_TOPOLOGY, KsChannel, KsRequest, TINY2LITE_XU_GUID, Xu,
};
use std::collections::BTreeMap;

const SELECTORS: [u8; 4] = [2, 6, 0x0c, 0x0d];
const LENGTH: u16 = 60;
const NODE: u32 = 7;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Call {
    request: KsRequest,
    buffer_len: usize,
    written: Vec<u8>,
}

#[derive(Default)]
struct MockChannel {
    lengths: BTreeMap<u8, u16>,
    values: BTreeMap<u8, Vec<u8>>,
    calls: Vec<Call>,
    failure: Option<KsError>,
    length_reply: Option<std::result::Result<u32, KsError>>,
}

impl MockChannel {
    fn with_selectors() -> Self {
        let mut channel = Self::default();
        for selector in SELECTORS {
            channel.lengths.insert(selector, LENGTH);
        }
        channel
    }

    fn set_value(&mut self, selector: u8, value: Vec<u8>) {
        self.values.insert(selector, value);
    }

    fn set_failure(&mut self, failure: Option<KsError>) {
        self.failure = failure;
    }

    fn set_length_reply(&mut self, reply: std::result::Result<u32, KsError>) {
        self.length_reply = Some(reply);
    }

    fn calls(&self) -> &[Call] {
        &self.calls
    }
}

impl KsChannel for MockChannel {
    fn property(
        &mut self,
        request: KsRequest,
        data: &mut [u8],
    ) -> std::result::Result<u32, KsError> {
        let written = if request.flags & KS_SET != 0 {
            data.to_vec()
        } else {
            Vec::new()
        };
        self.calls.push(Call {
            request,
            buffer_len: data.len(),
            written,
        });
        if let Some(failure) = self.failure.clone() {
            return Err(failure);
        }
        if request.flags & KS_SET != 0 {
            let expected = usize::from(
                self.lengths
                    .get(&request.selector)
                    .copied()
                    .ok_or_else(|| KsError::Rejected("unknown selector".into()))?,
            );
            if data.len() != expected {
                return Err(KsError::Rejected(format!(
                    "SET buffer is {} bytes, not {expected}",
                    data.len()
                )));
            }
            self.values.insert(request.selector, data.to_vec());
            return Ok(0);
        }
        if request.flags & KS_GET != 0 {
            if data.is_empty() {
                if let Some(reply) = self.length_reply.clone() {
                    return reply;
                }
                let length = self
                    .lengths
                    .get(&request.selector)
                    .copied()
                    .ok_or_else(|| KsError::Rejected("unknown selector".into()))?;
                return Err(KsError::MoreData(u32::from(length)));
            }
            let value = self
                .values
                .get(&request.selector)
                .cloned()
                .ok_or_else(|| KsError::Rejected("selector has no value".into()))?;
            if data.len() < value.len() {
                return Err(KsError::MoreData(value.len() as u32));
            }
            data[..value.len()].copy_from_slice(&value);
            return Ok(value.len() as u32);
        }
        Err(KsError::Io("unsupported KS flags".into()))
    }
}

struct MockTopology {
    nodes: Vec<TopologyNode>,
    channels: BTreeMap<u32, MockChannel>,
    control_failure: Option<KsError>,
    opened: Vec<u32>,
}

impl MockTopology {
    fn new(nodes: Vec<TopologyNode>, channels: Vec<(u32, MockChannel)>) -> Self {
        Self {
            nodes,
            channels: channels.into_iter().collect(),
            control_failure: None,
            opened: Vec::new(),
        }
    }
}

impl XuSource for MockTopology {
    type Channel = MockChannel;

    fn nodes(&mut self) -> std::result::Result<Vec<TopologyNode>, KsError> {
        Ok(self.nodes.clone())
    }

    fn control(&mut self, node_id: u32) -> std::result::Result<MockChannel, KsError> {
        self.opened.push(node_id);
        if let Some(failure) = self.control_failure.clone() {
            return Err(failure);
        }
        self.channels
            .remove(&node_id)
            .ok_or_else(|| KsError::Rejected(format!("node {node_id} has no control")))
    }
}

fn xu_with_channel(mut channel: MockChannel) -> Xu<MockChannel> {
    if channel.lengths.is_empty() {
        channel = MockChannel::with_selectors();
    }
    Xu::new(channel, TINY2LITE_XU_GUID, NODE)
}

fn pattern(seed: u8) -> Vec<u8> {
    (0..LENGTH)
        .map(|index| seed.wrapping_add(index as u8))
        .collect()
}

#[test]
fn the_tiny2lite_guid_round_trips_canonically() {
    let text = "9a1e7291-6843-4683-6d92-39bc7906ee49";
    assert_eq!(TINY2LITE_XU_GUID.to_string(), text);
    assert_eq!(XuGuid::parse(text), Ok(TINY2LITE_XU_GUID));
    assert_eq!(XuGuid::parse(&format!("{{{text}}}")), Ok(TINY2LITE_XU_GUID));
    assert_eq!(text.parse::<XuGuid>(), Ok(TINY2LITE_XU_GUID));
    for bad in [
        "",
        "9a1e7291-6843-4683-6d92-39bc7906ee4",
        "9a1e7291-6843-4683-6d92-39bc7906ee49-00",
        "9a1e7291_6843_4683_6d92_39bc7906ee49",
        "zzzzzzzz-6843-4683-6d92-39bc7906ee49",
    ] {
        assert!(XuGuid::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn selector_requests_carry_the_xu_guid_node_and_topology_flag() {
    let mut xu = xu_with_channel(MockChannel::with_selectors());
    for selector in SELECTORS {
        assert_eq!(xu.len(selector), Ok(LENGTH));
    }
    assert_eq!(xu.channel().calls().len(), SELECTORS.len());
    for (call, selector) in xu.channel().calls().iter().zip(SELECTORS) {
        assert_eq!(
            call.request,
            KsRequest {
                property_set: TINY2LITE_XU_GUID,
                selector,
                flags: KS_GET | KS_TOPOLOGY,
                node_id: NODE,
            }
        );
        assert_eq!(call.buffer_len, 0);
        assert!(call.written.is_empty());
    }
    assert_eq!(xu.property_set(), TINY2LITE_XU_GUID);
    assert_eq!(xu.node_id(), NODE);
}

#[test]
fn get_len_reads_more_data_and_rejects_impossible_lengths() {
    let mut xu = xu_with_channel(MockChannel::with_selectors());
    assert_eq!(xu.len(6), Ok(60));

    xu.channel_mut().set_length_reply(Ok(0));
    let zero = xu.len(6).unwrap_err();
    assert!(
        matches!(&zero, CameraError::Io(message) if message.contains("returned no length")),
        "{zero}"
    );

    xu.channel_mut()
        .set_length_reply(Ok(u32::from(u16::MAX) + 1));
    let large = xu.len(6).unwrap_err();
    assert!(
        matches!(&large, CameraError::Io(message) if message.contains("too large")),
        "{large}"
    );

    xu.channel_mut().set_length_reply(Ok(13));
    assert_eq!(xu.len(6), Ok(13));

    xu.channel_mut()
        .set_failure(Some(KsError::Rejected("selector lacks GET_LEN".into())));
    let rejected = xu.len(6).unwrap_err();
    assert!(
        matches!(&rejected, CameraError::Rejected(message) if message.contains("selector 0x06 GET_LEN")),
        "{rejected}"
    );
}

#[test]
fn a_sixty_byte_get_transfers_the_selector_value() {
    let mut channel = MockChannel::with_selectors();
    let value = pattern(1);
    channel.set_value(6, value.clone());
    let mut xu = xu_with_channel(channel);
    let mut buffer = [0u8; 60];

    assert_eq!(xu.get(6, &mut buffer), Ok(()));
    assert_eq!(buffer.as_slice(), value.as_slice());

    let calls = xu.channel().calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].request.flags, KS_GET | KS_TOPOLOGY);
    assert_eq!(calls[0].buffer_len, 0);
    assert_eq!(calls[1].request.flags, KS_GET | KS_TOPOLOGY);
    assert_eq!(calls[1].buffer_len, 60);

    let before = xu.channel().calls().len();
    let mut short = [0u8; 59];
    let wrong = xu.get(6, &mut short).unwrap_err();
    assert!(
        matches!(&wrong, CameraError::Io(message) if message.contains("is 60 bytes, not 59")),
        "{wrong}"
    );
    assert_eq!(xu.channel().calls().len(), before + 1);
    assert_eq!(xu.channel().calls()[before].buffer_len, 0);
}

#[test]
fn get_reports_a_truncated_or_short_device_answer() {
    let mut channel = MockChannel::with_selectors();
    channel.set_value(6, vec![1u8; 13]);
    let mut xu = xu_with_channel(channel);
    let mut buffer = [0u8; 60];
    let result = xu.get(6, &mut buffer);
    let error = result.unwrap_err();
    assert!(
        matches!(&error, CameraError::Io(message) if message.contains("returned 13 bytes")),
        "{error}"
    );
}

#[test]
fn set_pads_a_short_frame_and_refuses_an_overlong_one() {
    let mut xu = xu_with_channel(MockChannel::with_selectors());
    assert_eq!(xu.set(2, &[0xaa, 0xbb, 0xcc]), Ok(()));
    let calls = xu.channel().calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].request.flags, KS_GET | KS_TOPOLOGY);
    assert_eq!(calls[1].request.flags, KS_SET | KS_TOPOLOGY);
    assert_eq!(calls[1].request.selector, 2);
    assert_eq!(calls[1].buffer_len, 60);
    assert_eq!(&calls[1].written[..3], &[0xaa, 0xbb, 0xcc]);
    assert!(calls[1].written[3..].iter().all(|byte| *byte == 0));

    let before = xu.channel().calls().len();
    let error = xu.set(2, &[0u8; 61]).unwrap_err();
    assert!(
        matches!(&error, CameraError::Io(message) if message.contains("61 bytes") && message.contains("takes 60")),
        "{error}"
    );
    assert_eq!(xu.channel().calls().len(), before + 1);
    assert_eq!(
        xu.channel().calls()[before].request.flags,
        KS_GET | KS_TOPOLOGY
    );
}

#[test]
fn transport_methods_delegate_to_the_extension_unit() {
    let mut channel = MockChannel::with_selectors();
    channel.set_value(6, pattern(3));
    let mut xu = xu_with_channel(channel);
    assert_eq!(Transport::xu_len(&mut xu, 6), Ok(60));
    let mut buffer = [0u8; 60];
    assert_eq!(Transport::xu_get(&mut xu, 6, &mut buffer), Ok(()));
    assert_eq!(buffer.as_slice(), pattern(3).as_slice());
    assert_eq!(Transport::xu_set(&mut xu, 6, &buffer), Ok(()));
    let control_error = Transport::ctrl_get(&mut xu, 0x0098_0900).unwrap_err();
    assert!(matches!(control_error, CameraError::Io(_)));
}

#[test]
fn topology_selects_target_guid_nodes_before_dev_specific_nodes() {
    let other = XuGuid::from_u128(1);
    let target = TINY2LITE_XU_GUID;
    let nodes = vec![
        TopologyNode { id: 0, kind: other },
        TopologyNode {
            id: 2,
            kind: KSNODETYPE_DEV_SPECIFIC,
        },
        TopologyNode {
            id: 9,
            kind: target,
        },
        TopologyNode {
            id: 10,
            kind: KSNODETYPE_DEV_SPECIFIC,
        },
    ];
    assert_eq!(select_xu_nodes(&nodes, target), vec![9, 2, 10]);
    let mut topology = MockTopology::new(
        nodes,
        vec![
            (2, MockChannel::with_selectors()),
            (9, MockChannel::with_selectors()),
        ],
    );
    let xu = open_xu(&mut topology, target).unwrap();
    assert_eq!(topology.opened, vec![9]);
    assert_eq!(xu.node_id(), 9);
    assert_eq!(xu.property_set(), target);
}

#[test]
fn topology_falls_back_to_a_dev_specific_node_when_target_is_not_a_node_type() {
    let nodes = vec![
        TopologyNode {
            id: 1,
            kind: XuGuid::from_u128(0x1234),
        },
        TopologyNode {
            id: 2,
            kind: KSNODETYPE_DEV_SPECIFIC,
        },
    ];
    let mut topology = MockTopology::new(nodes, vec![(2, MockChannel::with_selectors())]);
    let xu = open_xu(&mut topology, TINY2LITE_XU_GUID).unwrap();
    assert_eq!(xu.node_id(), 2);
    assert_eq!(topology.opened, vec![2]);
}

#[test]
fn absent_unit_is_an_io_error_naming_the_guid() {
    let nodes = vec![
        TopologyNode {
            id: 0,
            kind: XuGuid::from_u128(1),
        },
        TopologyNode {
            id: 1,
            kind: XuGuid::from_u128(2),
        },
    ];
    let mut topology = MockTopology::new(nodes, Vec::new());
    let error = match open_xu(&mut topology, TINY2LITE_XU_GUID) {
        Ok(_) => panic!("the unit is absent"),
        Err(error) => error,
    };
    let text = error.to_string();
    assert!(matches!(error, CameraError::Io(_)), "{text}");
    assert!(
        text.contains("9a1e7291-6843-4683-6d92-39bc7906ee49"),
        "{text}"
    );
    assert!(topology.opened.is_empty());
}

#[test]
fn a_gone_control_during_open_is_gone_and_other_failures_try_the_next_candidate() {
    let nodes = vec![
        TopologyNode {
            id: 2,
            kind: KSNODETYPE_DEV_SPECIFIC,
        },
        TopologyNode {
            id: 5,
            kind: KSNODETYPE_DEV_SPECIFIC,
        },
    ];
    let mut gone = MockTopology::new(nodes.clone(), Vec::new());
    gone.control_failure = Some(KsError::Gone);
    match open_xu(&mut gone, TINY2LITE_XU_GUID) {
        Ok(_) => panic!("the node is gone"),
        Err(error) => assert_eq!(error, CameraError::Gone),
    }

    let mut second = MockTopology::new(nodes, vec![(5, MockChannel::with_selectors())]);
    let xu = open_xu(&mut second, TINY2LITE_XU_GUID).unwrap();
    assert_eq!(xu.node_id(), 5);
    assert_eq!(second.opened, vec![2, 5]);
}

#[test]
fn a_disconnect_is_gone_and_stays_gone() {
    let mut channel = MockChannel::with_selectors();
    channel.set_value(6, pattern(4));
    let mut xu = xu_with_channel(channel);
    let mut buffer = [0u8; 60];
    assert_eq!(xu.get(6, &mut buffer), Ok(()));
    xu.channel_mut().set_failure(Some(KsError::Gone));
    assert_eq!(xu.get(6, &mut buffer), Err(CameraError::Gone));
    assert_eq!(xu.set(6, &buffer), Err(CameraError::Gone));
    assert_eq!(xu.len(6), Err(CameraError::Gone));
}

#[test]
fn a_refusal_is_rejected_without_a_retry_and_timeout_is_no_answer() {
    let mut channel = MockChannel::with_selectors();
    channel.set_failure(Some(KsError::Rejected("selector is inactive".into())));
    let mut xu = xu_with_channel(channel);
    let mut buffer = [0u8; 60];
    let error = xu.get(6, &mut buffer).unwrap_err();
    assert!(
        matches!(&error, CameraError::Rejected(message) if message.contains("selector 0x06 GET_LEN") && message.contains("inactive")),
        "{error}"
    );
    assert_eq!(xu.channel().calls().len(), 1);

    xu.channel_mut().set_failure(None);
    xu.channel_mut()
        .set_length_reply(Err(KsError::NoAnswer("timed out".into())));
    let error = xu.len(6).unwrap_err();
    assert!(
        matches!(&error, CameraError::NoAnswer(message) if message.contains("selector 0x06 GET_LEN") && message.contains("timed out")),
        "{error}"
    );
}

#[test]
fn a_stale_answer_is_replaced_by_the_next_read() {
    let mut channel = MockChannel::with_selectors();
    channel.set_value(6, pattern(1));
    let mut xu = xu_with_channel(channel);
    let mut buffer = [0u8; 60];
    assert_eq!(xu.get(6, &mut buffer), Ok(()));
    assert_eq!(buffer.as_slice(), pattern(1).as_slice());
    xu.channel_mut().set_value(6, pattern(9));
    assert_eq!(xu.get(6, &mut buffer), Ok(()));
    assert_eq!(buffer.as_slice(), pattern(9).as_slice());
    let gets = xu
        .channel()
        .calls()
        .iter()
        .filter(|call| call.buffer_len == 60)
        .count();
    assert_eq!(gets, 2);
}

#[test]
fn hresult_classification_maps_every_family() {
    assert_eq!(
        classify_hresult(ERROR_MORE_DATA_HR, "", 60),
        KsError::MoreData(60)
    );
    assert_eq!(
        classify_hresult(ERROR_INSUFFICIENT_BUFFER_HR, "", 13),
        KsError::MoreData(13)
    );
    for code in [
        ERROR_DEVICE_NOT_CONNECTED_HR,
        ERROR_NO_SUCH_DEVICE_HR,
        ERROR_DEVICE_REMOVED_HR,
        ERROR_DEVICE_NOT_AVAILABLE_HR,
        ERROR_SHUTDOWN_IN_PROGRESS_HR,
        MF_E_SHUTDOWN_HR,
    ] {
        assert!(is_gone(code));
        assert_eq!(classify_hresult(code, "removed", 0), KsError::Gone);
    }
    for code in [
        E_ACCESS_DENIED,
        E_FAIL,
        ERROR_NOT_FOUND_HR,
        ERROR_INVALID_PARAMETER_HR,
        ERROR_NOT_SUPPORTED_HR,
    ] {
        assert!(matches!(
            classify_hresult(code, "refused", 0),
            KsError::Rejected(message) if message.contains("refused") && message.contains("HRESULT")
        ));
    }
    for code in [ERROR_TIMEOUT_HR, ERROR_WAIT_TIMEOUT_HR] {
        assert!(matches!(
            classify_hresult(code, "timed out", 0),
            KsError::NoAnswer(message) if message.contains("timed out")
        ));
    }
    for code in [
        ERROR_GEN_FAILURE_HR,
        ERROR_IO_DEVICE_HR,
        ERROR_OPERATION_ABORTED_HR,
        0x8000_4002_u32 as i32,
        0x8000_4003_u32 as i32,
    ] {
        assert!(matches!(
            classify_hresult(code, "failed", 0),
            KsError::Io(message) if message.contains("failed") && message.contains("HRESULT")
        ));
    }
    assert_eq!(
        classify_hresult(0x1234, "", 0),
        KsError::Io("HRESULT 0x00001234".into())
    );
}

#[test]
fn open_errors_keep_permission_and_missing_device_distinct() {
    assert_eq!(
        open_error(ERROR_DEVICE_NOT_CONNECTED_HR, "gone"),
        KsError::Gone
    );
    let denied = open_error(E_ACCESS_DENIED, "camera in use");
    assert!(
        matches!(&denied, KsError::Io(message) if message.contains("camera in use")),
        "{denied:?}"
    );
    let other = open_error(ERROR_OPERATION_ABORTED_HR, "");
    assert_eq!(other, KsError::Io("HRESULT 0x800703e3".into()));
}

#[test]
fn directshow_display_names_match_the_symbolic_link_by_device_path() {
    let symbolic = "\\\\?\\usb#vid_3564&pid_fef9&mi_00#7&1a2b3c4d&0&0000#{9a1e7291-6843-4683-6d92-39bc7906ee49}";
    let display = "@device:pnp:\\\\?\\usb#vid_3564&pid_fef9&mi_00#7&1a2b3c4d&0&0000#{65e8773d-8f56-11d0-a3b9-00a0c9223196}";
    assert!(directshow_matches(symbolic, display));
    assert_eq!(
        normalise_device_path(symbolic),
        "\\\\?\\usb#vid_3564&pid_fef9&mi_00#7&1a2b3c4d&0&0000"
    );
    assert!(!directshow_matches(
        symbolic,
        "@device:pnp:\\\\?\\usb#vid_1234&pid_5678&mi_00#1&0#0#{x}"
    ));
    assert!(!directshow_matches("", display));
}
