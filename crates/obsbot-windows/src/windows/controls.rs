use crate::controls::StandardControls;
use crate::error::KsError;
use crate::hresult::classify_hresult;
use crate::windows::ks::KeepAlive;
use std::ffi::c_void;
use std::rc::Rc;
use windows::Win32::Media::DirectShow::{IAMCameraControl, IAMVideoProcAmp};
use windows::Win32::Media::KernelStreaming::IKsTopologyInfo;
use windows::core::{Error, Interface};

pub struct WindowsControls {
    vp: Option<IAMVideoProcAmp>,
    cc: Option<IAMCameraControl>,
    _keep: Rc<KeepAlive>,
}

unsafe impl Send for WindowsControls {}

impl WindowsControls {
    pub fn from_topology(topology: &IKsTopologyInfo, keep: Rc<KeepAlive>) -> Self {
        let mut vp = None;
        let mut cc = None;
        let count = unsafe { topology.NumNodes() }.unwrap_or(0);
        for id in 0..count {
            if vp.is_none() {
                let mut raw: *mut c_void = std::ptr::null_mut();
                if unsafe { topology.CreateNodeInstance(id, &IAMVideoProcAmp::IID, &mut raw) }
                    .is_ok()
                {
                    vp = Some(unsafe { IAMVideoProcAmp::from_raw(raw) });
                }
            }
            if cc.is_none() {
                let mut raw: *mut c_void = std::ptr::null_mut();
                if unsafe { topology.CreateNodeInstance(id, &IAMCameraControl::IID, &mut raw) }
                    .is_ok()
                {
                    cc = Some(unsafe { IAMCameraControl::from_raw(raw) });
                }
            }
        }
        Self {
            vp,
            cc,
            _keep: keep,
        }
    }
}

fn failed(error: Error) -> KsError {
    classify_hresult(error.code().0, &error.message(), 0)
}

impl StandardControls for WindowsControls {
    fn vp_get(&mut self, property: i32) -> std::result::Result<(i32, i32), KsError> {
        let vp = self
            .vp
            .as_ref()
            .ok_or_else(|| KsError::Io("the camera exposes no IAMVideoProcAmp".into()))?;
        let mut value = 0i32;
        let mut flags = 0i32;
        unsafe { vp.Get(property, &mut value, &mut flags) }.map_err(failed)?;
        Ok((value, flags))
    }

    fn vp_set(
        &mut self,
        property: i32,
        value: i32,
        flags: i32,
    ) -> std::result::Result<(), KsError> {
        let vp = self
            .vp
            .as_ref()
            .ok_or_else(|| KsError::Io("the camera exposes no IAMVideoProcAmp".into()))?;
        unsafe { vp.Set(property, value, flags) }.map_err(failed)
    }

    fn vp_range(&mut self, property: i32) -> std::result::Result<(i32, i32, i32, i32), KsError> {
        let vp = self
            .vp
            .as_ref()
            .ok_or_else(|| KsError::Io("the camera exposes no IAMVideoProcAmp".into()))?;
        let mut min = 0i32;
        let mut max = 0i32;
        let mut step = 0i32;
        let mut default = 0i32;
        let mut caps = 0i32;
        unsafe {
            vp.GetRange(
                property,
                &mut min,
                &mut max,
                &mut step,
                &mut default,
                &mut caps,
            )
        }
        .map_err(failed)?;
        Ok((min, max, step, default))
    }

    fn cc_get(&mut self, property: i32) -> std::result::Result<(i32, i32), KsError> {
        let cc = self
            .cc
            .as_ref()
            .ok_or_else(|| KsError::Io("the camera exposes no IAMCameraControl".into()))?;
        let mut value = 0i32;
        let mut flags = 0i32;
        unsafe { cc.Get(property, &mut value, &mut flags) }.map_err(failed)?;
        Ok((value, flags))
    }

    fn cc_set(
        &mut self,
        property: i32,
        value: i32,
        flags: i32,
    ) -> std::result::Result<(), KsError> {
        let cc = self
            .cc
            .as_ref()
            .ok_or_else(|| KsError::Io("the camera exposes no IAMCameraControl".into()))?;
        unsafe { cc.Set(property, value, flags) }.map_err(failed)
    }

    fn cc_range(&mut self, property: i32) -> std::result::Result<(i32, i32, i32, i32), KsError> {
        let cc = self
            .cc
            .as_ref()
            .ok_or_else(|| KsError::Io("the camera exposes no IAMCameraControl".into()))?;
        let mut min = 0i32;
        let mut max = 0i32;
        let mut step = 0i32;
        let mut default = 0i32;
        let mut caps = 0i32;
        unsafe {
            cc.GetRange(
                property,
                &mut min,
                &mut max,
                &mut step,
                &mut default,
                &mut caps,
            )
        }
        .map_err(failed)?;
        Ok((min, max, step, default))
    }
}
