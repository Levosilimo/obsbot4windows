use crate::device_path::directshow_matches;
use crate::guid::XuGuid;
use crate::hresult::{classify_hresult, open_error};
use crate::topology::{TopologyNode, XuSource, open_xu};
use crate::windows::com::ComSession;
use crate::windows::controls::WindowsControls;
use crate::windows::ks::{KeepAlive, KsControl, from_guid};
use crate::xu::Xu;
use obsbot_device::contract::CameraError;
use obsbot_device::contract::camera::Result;
use std::ffi::c_void;
use std::rc::Rc;
use windows::Win32::Media::DirectShow::{IBaseFilter, ICreateDevEnum};
use windows::Win32::Media::KernelStreaming::{IKsControl, IKsTopologyInfo};
use windows::Win32::Media::MediaFoundation::{
    CLSID_SystemDeviceEnum, CLSID_VideoInputDeviceCategory,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, CreateBindCtx, IEnumMoniker, IMoniker,
};
use windows::core::{Error, IUnknown, Interface};

fn open_failure(error: &Error, context: &str) -> CameraError {
    open_error(error.code().0, &error.message()).into_camera(context)
}

fn ks_failure(error: &Error) -> crate::error::KsError {
    classify_hresult(error.code().0, &error.message(), 0)
}

pub fn open(symbolic_link: &str, xu_guid: XuGuid) -> Result<Xu<KsControl>> {
    let session = ComSession::start()?;
    let device_enumerator: ICreateDevEnum = unsafe {
        CoCreateInstance(
            &CLSID_SystemDeviceEnum,
            None::<&IUnknown>,
            CLSCTX_INPROC_SERVER,
        )
    }
    .map_err(|error| open_failure(&error, "DirectShow device enumerator"))?;
    let mut enumerator: Option<IEnumMoniker> = None;
    unsafe {
        device_enumerator.CreateClassEnumerator(&CLSID_VideoInputDeviceCategory, &mut enumerator, 0)
    }
    .map_err(|error| open_failure(&error, "DirectShow video input enumeration"))?;
    let enumerator = enumerator
        .ok_or_else(|| CameraError::Io("DirectShow has no video input devices".into()))?;
    let context = unsafe { CreateBindCtx(0) }
        .map_err(|error| open_failure(&error, "DirectShow bind context"))?;
    loop {
        let mut next = [None];
        let hr = unsafe { enumerator.Next(&mut next, None) };
        if hr.0 != 0 {
            break;
        }
        let Some(moniker) = next[0].take() else {
            break;
        };
        let display = unsafe { moniker.GetDisplayName(&context, None::<&IMoniker>) }
            .map_err(|error| open_failure(&error, "DirectShow device name"))?;
        let text = unsafe { display.to_string() }.map_err(|error| {
            CameraError::Io(format!("unreadable DirectShow device name: {error}"))
        })?;
        unsafe { CoTaskMemFree(Some(display.0.cast::<c_void>())) };
        if !directshow_matches(symbolic_link, &text) {
            continue;
        }
        let filter: IBaseFilter = unsafe { moniker.BindToObject(&context, None::<&IMoniker>) }
            .map_err(|error| open_failure(&error, "DirectShow camera filter"))?;
        let topology: IKsTopologyInfo = filter
            .cast()
            .map_err(|error| open_failure(&error, "DirectShow topology interface"))?;
        let keep = Rc::new(KeepAlive::Ds {
            _session: session,
            _filter: filter.clone(),
            _topology: topology.clone(),
        });
        let controls = WindowsControls::from_topology(&topology, Rc::clone(&keep));
        let mut adapter = DsTopology {
            topology,
            keep: Rc::clone(&keep),
        };
        let xu = open_xu(&mut adapter, xu_guid)?;
        return Ok(xu.with_controls(Box::new(controls)));
    }
    Err(CameraError::Io(format!(
        "no DirectShow video input matches {symbolic_link}"
    )))
}

struct DsTopology {
    topology: IKsTopologyInfo,
    keep: Rc<KeepAlive>,
}

impl XuSource for DsTopology {
    type Channel = KsControl;

    fn nodes(&mut self) -> std::result::Result<Vec<TopologyNode>, crate::error::KsError> {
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

    fn control(&mut self, node_id: u32) -> std::result::Result<KsControl, crate::error::KsError> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        unsafe {
            self.topology
                .CreateNodeInstance(node_id, &IKsControl::IID, &mut raw)
        }
        .map_err(|error| ks_failure(&error))?;
        let control: IKsControl = unsafe { IKsControl::from_raw(raw) };
        Ok(KsControl::new(control, Rc::clone(&self.keep)))
    }
}
