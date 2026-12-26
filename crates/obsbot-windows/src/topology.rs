use crate::error::KsError;
use crate::guid::XuGuid;
use crate::xu::{KsChannel, Xu};
use obsbot_device::contract::CameraError;
use obsbot_device::contract::camera::Result;

pub const KSNODETYPE_DEV_SPECIFIC: XuGuid =
    XuGuid::from_u128(0x941c_7ac0_c559_11d0_8a2b_00a0_c925_5ac1);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TopologyNode {
    pub id: u32,
    pub kind: XuGuid,
}

pub trait XuSource {
    type Channel: KsChannel;

    fn nodes(&mut self) -> std::result::Result<Vec<TopologyNode>, KsError>;

    fn control(&mut self, node_id: u32) -> std::result::Result<Self::Channel, KsError>;
}

pub fn select_xu_nodes(nodes: &[TopologyNode], target: XuGuid) -> Vec<u32> {
    let mut matching: Vec<u32> = nodes
        .iter()
        .filter(|node| node.kind == target)
        .map(|node| node.id)
        .collect();
    matching.sort_unstable();
    let mut fallback: Vec<u32> = nodes
        .iter()
        .filter(|node| node.kind == KSNODETYPE_DEV_SPECIFIC && !matching.contains(&node.id))
        .map(|node| node.id)
        .collect();
    fallback.sort_unstable();
    matching.extend(fallback);
    matching
}

pub fn open_xu<S: XuSource>(source: &mut S, target: XuGuid) -> Result<Xu<S::Channel>> {
    let nodes = source
        .nodes()
        .map_err(|error| error.into_camera(&format!("extension unit {target} topology")))?;
    let candidates = select_xu_nodes(&nodes, target);
    if candidates.is_empty() {
        return Err(CameraError::Io(format!(
            "extension unit {target} is not in the camera topology"
        )));
    }
    let mut last_error = None;
    for node in candidates {
        match source.control(node) {
            Ok(channel) => return Ok(Xu::new(channel, target, node)),
            Err(KsError::Gone) => return Err(CameraError::Gone),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error
        .unwrap_or_else(|| KsError::Io("no extension-unit node accepted a control instance".into()))
        .into_camera(&format!("extension unit {target} node")))
}
