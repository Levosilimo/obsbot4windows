use obsbot_device::contract::CameraError;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum KsError {
    MoreData(u32),
    Gone,
    Rejected(String),
    NoAnswer(String),
    Io(String),
}

impl KsError {
    pub fn into_camera(self, what: &str) -> CameraError {
        match self {
            KsError::MoreData(length) => CameraError::Io(format!(
                "{what}: the device asked for a {length}-byte buffer"
            )),
            KsError::Gone => CameraError::Gone,
            KsError::Rejected(reason) => CameraError::Rejected(format!("{what}: {reason}")),
            KsError::NoAnswer(reason) => CameraError::NoAnswer(format!("{what}: {reason}")),
            KsError::Io(reason) => CameraError::Io(format!("{what}: {reason}")),
        }
    }
}
