use crate::error::KsError;
use crate::guid::XuGuid;
use crate::hresult::{classify_hresult, open_error};
use crate::topology::{TopologyNode, XuSource, open_xu};
use crate::windows::com::ComSession;
use crate::windows::controls::WindowsControls;
use crate::windows::ks::{KeepAlive, KsControl, from_guid};
use crate::xu::Xu;
use obsbot_device::contract::CameraError;
use obsbot_device::contract::camera::Result;
use std::rc::Rc;
use windows::Win32::Media::KernelStreaming::{IKsControl, IKsTopologyInfo};
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaSource, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_VERSION, MFCreateAttributes,
    MFCreateDeviceSource, MFSTARTUP_FULL, MFShutdown, MFStartup,
};
use windows::core::{Error, Interface, PCWSTR};

pub struct MfSession {
    _com: ComSession,
}

impl MfSession {
    pub fn start() -> Result<Self> {
        let com = ComSession::start()?;
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }
            .map_err(|error| open_failure(&error, "Media Foundation startup"))?;
        Ok(Self { _com: com })
    }
}

impl Drop for MfSession {
    fn drop(&mut self) {
        let _ = unsafe { MFShutdown() };
    }
}

fn open_failure(error: &Error, context: &str) -> CameraError {
    open_error(error.code().0, &error.message()).into_camera(context)
}

fn ks_failure(error: &Error) -> KsError {
    classify_hresult(error.code().0, &error.message(), 0)
}

pub fn open(symbolic_link: &str, xu_guid: XuGuid) -> Result<Xu<KsControl>> {
    let session = MfSession::start()?;
    let source = activate(symbolic_link)?;
    let topology: IKsTopologyInfo = source
        .cast()
        .map_err(|error| open_failure(&error, "Media Foundation topology interface"))?;
    let keep = Rc::new(KeepAlive::Mf {
        _session: session,
        _source: source.clone(),
        _topology: topology.clone(),
    });
    let controls = WindowsControls::from_topology(&topology, Rc::clone(&keep));
    let mut adapter = MfTopology {
        topology,
        keep: Rc::clone(&keep),
    };
    let xu = open_xu(&mut adapter, xu_guid)?;
    Ok(xu.with_controls(Box::new(controls)))
}

fn activate(symbolic_link: &str) -> Result<IMFMediaSource> {
    let mut attributes: Option<IMFAttributes> = None;
    unsafe { MFCreateAttributes(&mut attributes, 2) }
        .map_err(|error| open_failure(&error, "Media Foundation attributes"))?;
    let attributes = attributes
        .ok_or_else(|| CameraError::Io("MFCreateAttributes returned no attribute store".into()))?;
    unsafe {
        attributes.SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )
    }
    .map_err(|error| open_failure(&error, "Media Foundation source type"))?;
    let wide: Vec<u16> = symbolic_link
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        attributes.SetString(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
            PCWSTR::from_raw(wide.as_ptr()),
        )
    }
    .map_err(|error| open_failure(&error, "Media Foundation symbolic link"))?;
    let source = unsafe { MFCreateDeviceSource(&attributes) }
        .map_err(|error| open_failure(&error, "Media Foundation device activation"))?;
    drop(attributes);
    Ok(source)
}

struct MfTopology {
    topology: IKsTopologyInfo,
    keep: Rc<KeepAlive>,
}

impl XuSource for MfTopology {
    type Channel = KsControl;

    fn nodes(&mut self) -> std::result::Result<Vec<TopologyNode>, KsError> {
        let count = unsafe { self.topology.NumNodes() }.map_err(|error| ks_failure(&error))?;
        let mut nodes = Vec::with_capacity(count as usize);
        for id in 0..count {
            let kind =
                unsafe { self.topology.get_NodeType(id) }.map_err(|error| ks_failure(&error))?;
            nodes.push(TopologyNode {
                id,
                kind: from_guid(kind),
            });
        }
        Ok(nodes)
    }

    fn control(&mut self, node_id: u32) -> std::result::Result<KsControl, KsError> {
        let mut raw: *mut std::ffi::c_void = std::ptr::null_mut();
        unsafe {
            self.topology
                .CreateNodeInstance(node_id, &IKsControl::IID, &mut raw)
        }
        .map_err(|error| ks_failure(&error))?;
        let control: IKsControl = unsafe { IKsControl::from_raw(raw) };
        Ok(KsControl::new(control, Rc::clone(&self.keep)))
    }
}
