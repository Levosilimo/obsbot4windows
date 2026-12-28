use obsbot4windows_gui_core::updater::{
    UPDATE_ENDPOINT, UPDATE_PUBLIC_KEY, UpdateManifest, verify_update_signature,
};
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::PCWSTR;

pub const UPDATER_MESSAGE: u32 = WM_APP + 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdaterEvent {
    CheckDone(Result<Option<UpdateManifest>, String>),
    DownloadProgress { downloaded: u64, total: Option<u64> },
    VerifyStarted { version: String },
    InstallStarted { version: String },
    InstallLaunched,
    Failed(String),
}

pub type UpdaterQueue = Arc<Mutex<Vec<UpdaterEvent>>>;

struct HttpHandle(*mut c_void);

impl HttpHandle {
    fn new(handle: *mut c_void, label: &str) -> Result<Self, String> {
        if handle.is_null() {
            Err(format!("WinHTTP {label} failed"))
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for HttpHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

pub fn parse_https_url(url: &str) -> Result<(String, String), String> {
    let Some(rest) = url.strip_prefix("https://") else {
        return Err("update URL must use https".into());
    };
    let (host, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    if host.is_empty() || host.contains('?') || host.contains('#') {
        return Err("update URL has an invalid host".into());
    }
    Ok((host.to_string(), path.to_string()))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn http_get(url: &str, mut on_chunk: impl FnMut(&[u8])) -> Result<(), String> {
    let (host, path) = parse_https_url(url)?;
    let agent = wide("OBSBot4Windows-updater");
    let host_w = wide(&host);
    let path_w = wide(&path);
    let verb = wide("GET");
    let session = unsafe {
        HttpHandle::new(
            WinHttpOpen(
                PCWSTR(agent.as_ptr()),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ),
            "open",
        )?
    };
    let connect = unsafe {
        HttpHandle::new(
            WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), 443, 0),
            "connect",
        )?
    };
    let request = unsafe {
        HttpHandle::new(
            WinHttpOpenRequest(
                connect.0,
                PCWSTR(verb.as_ptr()),
                PCWSTR(path_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_OPEN_REQUEST_FLAGS(WINHTTP_FLAG_SECURE.0),
            ),
            "open request",
        )?
    };
    unsafe {
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)
            .map_err(|error| format!("update request send failed: {error}"))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|error| format!("update request receive failed: {error}"))?;
    }
    let mut status_code: u32 = 0;
    let mut status_length = std::mem::size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut c_void),
            &mut status_length,
            std::ptr::null_mut(),
        )
        .map_err(|error| format!("update status query failed: {error}"))?;
    }
    if status_code != 200 {
        return Err(format!("update request returned HTTP {status_code}"));
    }
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let mut available: u32 = 0;
        unsafe {
            WinHttpQueryDataAvailable(request.0, &mut available)
                .map_err(|error| format!("update data query failed: {error}"))?;
        }
        if available == 0 {
            break;
        }
        let to_read = available.min(buffer.len() as u32);
        let mut read: u32 = 0;
        unsafe {
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr() as *mut c_void,
                to_read,
                &mut read,
            )
            .map_err(|error| format!("update read failed: {error}"))?;
        }
        if read == 0 {
            break;
        }
        on_chunk(&buffer[..read as usize]);
    }
    Ok(())
}

pub fn content_length(url: &str) -> Option<u64> {
    let (host, path) = parse_https_url(url).ok()?;
    let agent = wide("OBSBot4Windows-updater");
    let host_w = wide(&host);
    let path_w = wide(&path);
    let verb = wide("HEAD");
    unsafe {
        let session = HttpHandle::new(
            WinHttpOpen(
                PCWSTR(agent.as_ptr()),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ),
            "open",
        )
        .ok()?;
        let connect = HttpHandle::new(
            WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), 443, 0),
            "connect",
        )
        .ok()?;
        let request = HttpHandle::new(
            WinHttpOpenRequest(
                connect.0,
                PCWSTR(verb.as_ptr()),
                PCWSTR(path_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ),
            "open request",
        )
        .ok()?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let mut length: u64 = 0;
        let mut length_size = std::mem::size_of::<u64>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut length as *mut u64 as *mut c_void),
            &mut length_size,
            std::ptr::null_mut(),
        )
        .ok()?;
        (length > 0).then_some(length)
    }
}

pub fn fetch_manifest() -> Result<Option<UpdateManifest>, String> {
    let mut body = Vec::new();
    http_get(UPDATE_ENDPOINT, |chunk| body.extend_from_slice(chunk))?;
    let text = String::from_utf8(body)
        .map_err(|_| "update manifest response is not valid UTF-8".to_string())?;
    if text.trim().is_empty() {
        return Ok(None);
    }
    UpdateManifest::parse(&text).map(Some)
}

pub fn verify_file(
    manifest: &UpdateManifest,
    path: &Path,
    public_key_base64: &str,
) -> Result<(), String> {
    let bytes =
        fs::read(path).map_err(|error| format!("cannot read downloaded updater: {error}"))?;
    verify_update_signature(
        public_key_base64,
        &manifest.signature,
        &manifest.version,
        &bytes,
    )
}

pub fn download_manifest(
    manifest: &UpdateManifest,
    destination: &Path,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<PathBuf, String> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create update download directory: {error}"))?;
    }
    let partial = destination.with_extension("exe.part");
    let mut file = fs::File::create(&partial)
        .map_err(|error| format!("cannot create update download: {error}"))?;
    let total = content_length(&manifest.url);
    let mut downloaded: u64 = 0;
    let result = http_get(&manifest.url, |chunk| {
        use std::io::Write;
        if let Err(error) = file.write_all(chunk) {
            let _ = error;
            return;
        }
        downloaded += chunk.len() as u64;
        progress(downloaded, total);
    });
    if let Err(message) = result {
        let _ = fs::remove_file(&partial);
        return Err(message);
    }
    fs::rename(&partial, destination)
        .map_err(|error| format!("cannot finalize update download: {error}"))?;
    Ok(destination.to_path_buf())
}

pub fn launch_installer(path: &Path) -> Result<(), String> {
    std::process::Command::new(path)
        .arg("/S")
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("cannot launch update installer: {error}"))
}

fn post(hwnd_raw: isize) {
    unsafe {
        let _ = PostMessageW(
            Some(HWND(hwnd_raw as *mut c_void)),
            UPDATER_MESSAGE,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

fn push(events: &UpdaterQueue, hwnd_raw: isize, event: UpdaterEvent) {
    events.lock().unwrap().push(event);
    post(hwnd_raw);
}

pub fn spawn_check(hwnd: HWND, events: UpdaterQueue) {
    let raw = hwnd.0 as isize;
    thread::spawn(move || {
        let result = fetch_manifest();
        push(&events, raw, UpdaterEvent::CheckDone(result));
    });
}

pub fn spawn_install(
    hwnd: HWND,
    events: UpdaterQueue,
    manifest: UpdateManifest,
    destination: PathBuf,
) {
    let raw = hwnd.0 as isize;
    thread::spawn(move || {
        let version = manifest.version.clone();
        let progress_events = Arc::clone(&events);
        let result = download_manifest(&manifest, &destination, |downloaded, total| {
            progress_events
                .lock()
                .unwrap()
                .push(UpdaterEvent::DownloadProgress { downloaded, total });
            post(raw);
        });
        let path = match result {
            Ok(path) => path,
            Err(message) => {
                push(&events, raw, UpdaterEvent::Failed(message));
                return;
            }
        };
        push(
            &events,
            raw,
            UpdaterEvent::VerifyStarted {
                version: version.clone(),
            },
        );
        if let Err(message) = verify_file(&manifest, &path, UPDATE_PUBLIC_KEY) {
            let _ = fs::remove_file(&path);
            push(&events, raw, UpdaterEvent::Failed(message));
            return;
        }
        push(
            &events,
            raw,
            UpdaterEvent::InstallStarted {
                version: version.clone(),
            },
        );
        if let Err(message) = launch_installer(&path) {
            push(&events, raw, UpdaterEvent::Failed(message));
            return;
        }
        push(&events, raw, UpdaterEvent::InstallLaunched);
    });
}

pub fn manifest_file_name(manifest: &UpdateManifest) -> String {
    format!("OBSBot4Windows-{}-setup.exe", manifest.version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_url_parsing_rejects_insecure_or_malformed_urls() {
        assert_eq!(
            parse_https_url(
                "https://github.com/Levosilimo/obsbot4windows/releases/latest/download/latest.json"
            )
            .unwrap(),
            (
                "github.com".to_string(),
                "/Levosilimo/obsbot4windows/releases/latest/download/latest.json".to_string()
            )
        );
        assert!(parse_https_url("http://github.com/x").is_err());
        assert!(parse_https_url("https:///x").is_err());
        assert!(parse_https_url("https://host?query").is_err());
    }

    #[test]
    fn manifest_download_name_is_versioned() {
        let manifest = UpdateManifest {
            version: "1.6.0".into(),
            pub_date: None,
            notes: None,
            signature: "sig".into(),
            url: "https://github.com/Levosilimo/obsbot4windows/releases/download/v1.6.0/setup.exe"
                .into(),
        };
        assert_eq!(
            manifest_file_name(&manifest),
            "OBSBot4Windows-1.6.0-setup.exe"
        );
    }
}
