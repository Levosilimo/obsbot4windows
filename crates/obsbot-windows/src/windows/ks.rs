use crate::error::KsError;
use crate::guid::XuGuid;
use crate::hresult::classify_hresult;
use crate::windows::com::ComSession;
use crate::windows::mf::MfSession;
use crate::xu::{KsChannel, KsRequest};
use std::ffi::c_void;
use std::rc::Rc;
use windows::Win32::Media::DirectShow::IBaseFilter;
use windows::Win32::Media::KernelStreaming::{IKsControl, IKsTopologyInfo, KSP_NODE};
use windows::Win32::Media::MediaFoundation::IMFMediaSource;
use windows::core::GUID;

pub enum KeepAlive {
    Mf {
        _session: MfSession,
        _source: IMFMediaSource,
        _topology: IKsTopologyInfo,
    },
    Ds {
        _session: ComSession,
        _filter: IBaseFilter,
        _topology: IKsTopologyInfo,
    },
}

pub struct KsControl {
    control: IKsControl,
    _keep: Rc<KeepAlive>,
}

unsafe impl Send for KsControl {}

impl KsControl {
    pub fn new(control: IKsControl, keep: Rc<KeepAlive>) -> Self {
        Self {
            control,
            _keep: keep,
        }
    }
}

pub fn guid(value: XuGuid) -> GUID {
    GUID::from_u128(value.0)
}

pub fn from_guid(value: GUID) -> XuGuid {
    XuGuid::from_u128(value.to_u128())
}

impl KsChannel for KsControl {
    fn property(
        &mut self,
        request: KsRequest,
        data: &mut [u8],
    ) -> std::result::Result<u32, KsError> {
        let mut node = KSP_NODE::default();
        node.Property.Anonymous.Anonymous.Set = guid(request.property_set);
        node.Property.Anonymous.Anonymous.Id = u32::from(request.selector);
        node.Property.Anonymous.Anonymous.Flags = request.flags;
        node.NodeId = request.node_id;
        let mut returned = 0u32;
        let (pointer, length) = if data.is_empty() {
            (std::ptr::null_mut(), 0u32)
        } else {
            (data.as_mut_ptr().cast::<c_void>(), data.len() as u32)
        };
        let result = unsafe {
            self.control.KsProperty(
                &node.Property,
                std::mem::size_of::<KSP_NODE>() as u32,
                pointer,
                length,
                &mut returned,
            )
        };
        match result {
            Ok(()) => Ok(returned),
            Err(error) => {
                let code = error.code().0;
                let message = error.message();
                Err(classify_hresult(code, &message, returned))
            }
        }
    }
}
