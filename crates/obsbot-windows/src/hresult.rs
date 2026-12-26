use crate::error::KsError;

pub const E_ACCESS_DENIED: i32 = 0x8007_0005_u32 as i32;
pub const E_FAIL: i32 = 0x8000_4005_u32 as i32;
pub const ERROR_NOT_FOUND_HR: i32 = 0x8007_0490_u32 as i32;
pub const ERROR_INVALID_PARAMETER_HR: i32 = 0x8007_0057_u32 as i32;
pub const ERROR_NOT_SUPPORTED_HR: i32 = 0x8007_0032_u32 as i32;
pub const ERROR_GEN_FAILURE_HR: i32 = 0x8007_001F_u32 as i32;
pub const ERROR_IO_DEVICE_HR: i32 = 0x8007_045D_u32 as i32;
pub const ERROR_MORE_DATA_HR: i32 = 0x8007_00EA_u32 as i32;
pub const ERROR_INSUFFICIENT_BUFFER_HR: i32 = 0x8007_007A_u32 as i32;
pub const ERROR_DEVICE_NOT_CONNECTED_HR: i32 = 0x8007_048F_u32 as i32;
pub const ERROR_NO_SUCH_DEVICE_HR: i32 = 0x8007_01B1_u32 as i32;
pub const ERROR_DEVICE_REMOVED_HR: i32 = 0x8007_0651_u32 as i32;
pub const ERROR_DEVICE_NOT_AVAILABLE_HR: i32 = 0x8007_10DF_u32 as i32;
pub const ERROR_SHUTDOWN_IN_PROGRESS_HR: i32 = 0x8007_045B_u32 as i32;
pub const ERROR_TIMEOUT_HR: i32 = 0x8007_05B4_u32 as i32;
pub const ERROR_WAIT_TIMEOUT_HR: i32 = 0x8007_0102_u32 as i32;
pub const MF_E_SHUTDOWN_HR: i32 = 0xC00D_3E85_u32 as i32;
pub const ERROR_OPERATION_ABORTED_HR: i32 = 0x8007_03E3_u32 as i32;
pub const E_NOINTERFACE_HR: i32 = 0x8000_4002_u32 as i32;
pub const E_POINTER_HR: i32 = 0x8000_4003_u32 as i32;

const GONE: &[i32] = &[
    ERROR_DEVICE_NOT_CONNECTED_HR,
    ERROR_NO_SUCH_DEVICE_HR,
    ERROR_DEVICE_REMOVED_HR,
    ERROR_DEVICE_NOT_AVAILABLE_HR,
    ERROR_SHUTDOWN_IN_PROGRESS_HR,
    MF_E_SHUTDOWN_HR,
];

const REJECTED: &[i32] = &[
    E_ACCESS_DENIED,
    E_FAIL,
    ERROR_NOT_FOUND_HR,
    ERROR_INVALID_PARAMETER_HR,
    ERROR_NOT_SUPPORTED_HR,
];

const TIMEOUT: &[i32] = &[ERROR_TIMEOUT_HR, ERROR_WAIT_TIMEOUT_HR];

pub fn is_gone(code: i32) -> bool {
    GONE.contains(&code)
}

pub fn classify_hresult(code: i32, message: &str, returned: u32) -> KsError {
    if code == ERROR_MORE_DATA_HR || code == ERROR_INSUFFICIENT_BUFFER_HR {
        return KsError::MoreData(returned);
    }
    if is_gone(code) {
        return KsError::Gone;
    }
    if TIMEOUT.contains(&code) {
        return KsError::NoAnswer(describe(code, message));
    }
    if REJECTED.contains(&code) {
        return KsError::Rejected(describe(code, message));
    }
    KsError::Io(describe(code, message))
}

pub fn open_error(code: i32, message: &str) -> KsError {
    if is_gone(code) {
        KsError::Gone
    } else {
        KsError::Io(describe(code, message))
    }
}

fn describe(code: i32, message: &str) -> String {
    let trimmed = message.trim();
    let status = format!("HRESULT {code:#010x}");
    if trimmed.is_empty() {
        status
    } else {
        format!("{status}: {trimmed}")
    }
}
