use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde_json::Value;
use std::fmt;

pub const UPDATE_ENDPOINT: &str =
    "https://github.com/Levosilimo/obsbot4windows/releases/latest/download/latest.json";
pub const UPDATE_RELEASE_PREFIX: &str = "https://github.com/Levosilimo/obsbot4windows/releases/";
pub const UPDATE_PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEZEQzZGRTY2QjlDRTIyMzkKUldRNUlzNjVadjdHL1lYeEdwWDN0M25xbFFpREJzaWZaZXpDSU5KWExIYUQyMDUweFR5TzZpaTUK";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const UPDATE_PLATFORM_KEY: &str = "windows-x86_64";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateManifest {
    pub version: String,
    pub pub_date: Option<String>,
    pub notes: Option<String>,
    pub signature: String,
    pub url: String,
}

impl UpdateManifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text)
            .map_err(|error| format!("invalid update manifest: {error}"))?;
        Self::from_value(&value)
    }

    pub fn from_value(value: &Value) -> Result<Self, String> {
        let version = value
            .get("version")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|version| !version.is_empty())
            .ok_or_else(|| "update manifest is missing version".to_string())?;
        Version::parse(version)
            .map_err(|error| format!("update manifest version is not semver: {error}"))?;
        let platform = value
            .get("platforms")
            .and_then(Value::as_object)
            .and_then(|platforms| platforms.get(UPDATE_PLATFORM_KEY))
            .and_then(Value::as_object)
            .ok_or_else(|| format!("update manifest has no {UPDATE_PLATFORM_KEY} platform"))?;
        let signature = platform
            .get("signature")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|signature| !signature.is_empty())
            .ok_or_else(|| "update manifest has no signature".to_string())?;
        let url = platform
            .get("url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .ok_or_else(|| "update manifest has no installer URL".to_string())?;
        if !url.starts_with(UPDATE_RELEASE_PREFIX) {
            return Err("update installer URL is not an authorized release URL".into());
        }
        let pub_date = value
            .get("pub_date")
            .and_then(Value::as_str)
            .map(str::to_string);
        let notes = value
            .get("notes")
            .or_else(|| value.get("body"))
            .and_then(Value::as_str)
            .map(str::to_string);
        Ok(Self {
            version: version.to_string(),
            pub_date,
            notes,
            signature: signature.to_string(),
            url: url.to_string(),
        })
    }
}

pub fn is_newer_version(current: &str, candidate: &str) -> Result<bool, String> {
    let current = Version::parse(current)
        .map_err(|error| format!("current version is not semver: {error}"))?;
    let candidate = Version::parse(candidate)
        .map_err(|error| format!("update version is not semver: {error}"))?;
    Ok(candidate > current)
}

pub fn decode_update_public_key(public_key_base64: &str) -> Result<PublicKey, String> {
    let decoded = STANDARD
        .decode(public_key_base64.trim())
        .map_err(|_| "update public key is not valid base64".to_string())?;
    let text = String::from_utf8(decoded)
        .map_err(|_| "update public key is not valid UTF-8".to_string())?;
    PublicKey::decode(&text).map_err(|error| format!("cannot decode update public key: {error}"))
}

pub fn verify_update_signature(
    public_key_base64: &str,
    signature_text: &str,
    expected_version: &str,
    data: &[u8],
) -> Result<(), String> {
    let key = decode_update_public_key(public_key_base64)?;
    let signature = decode_update_signature(signature_text)?;
    let trusted = signature.trusted_comment().to_string();
    key.verify(data, &signature, true)
        .map_err(|error| format!("update signature verification failed: {error}"))?;
    let signed_version = trusted
        .split('\t')
        .find_map(|field| field.strip_prefix("version:"))
        .map(str::trim)
        .filter(|version| !version.is_empty())
        .ok_or_else(|| "update signature is not bound to an app version".to_string())?;
    if signed_version != expected_version {
        return Err(format!(
            "update signature is bound to version {signed_version}, not {expected_version}"
        ));
    }
    Ok(())
}

fn decode_update_signature(signature_text: &str) -> Result<Signature, String> {
    let trimmed = signature_text.trim();
    if let Ok(signature) = Signature::decode(trimmed) {
        return Ok(signature);
    }
    let decoded = STANDARD
        .decode(trimmed)
        .map_err(|_| "update signature is not valid base64".to_string())?;
    let text = String::from_utf8(decoded)
        .map_err(|_| "update signature is not valid UTF-8".to_string())?;
    Signature::decode(&text).map_err(|error| format!("cannot decode update signature: {error}"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate {
        latest: String,
    },
    Available {
        version: String,
    },
    Downloading {
        version: String,
        downloaded: u64,
        total: Option<u64>,
    },
    Verifying {
        version: String,
    },
    Installing {
        version: String,
    },
    Installed {
        version: String,
    },
    Failed {
        message: String,
    },
}

impl UpdateStatus {
    pub fn busy(&self) -> bool {
        matches!(
            self,
            UpdateStatus::Checking
                | UpdateStatus::Downloading { .. }
                | UpdateStatus::Verifying { .. }
                | UpdateStatus::Installing { .. }
        )
    }

    pub fn label(&self) -> String {
        match self {
            UpdateStatus::Idle => "not checked".into(),
            UpdateStatus::Checking => "checking for updates…".into(),
            UpdateStatus::UpToDate { latest } => format!("up to date ({latest})"),
            UpdateStatus::Available { version } => format!("update {version} available"),
            UpdateStatus::Downloading {
                version,
                downloaded,
                total,
            } => match total {
                Some(total) if *total > 0 => format!(
                    "downloading {version} · {:.0}% ({} / {} bytes)",
                    *downloaded as f64 / *total as f64 * 100.0,
                    downloaded,
                    total
                ),
                _ => format!("downloading {version} · {downloaded} bytes"),
            },
            UpdateStatus::Verifying { version } => format!("verifying {version} signature…"),
            UpdateStatus::Installing { version } => format!("installing {version}…"),
            UpdateStatus::Installed { version } => format!("update {version} installed"),
            UpdateStatus::Failed { message } => format!("update failed: {message}"),
        }
    }
}

impl fmt::Display for UpdateStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateData {
    pub current_version: String,
    pub status: UpdateStatus,
    pub manifest: Option<UpdateManifest>,
}

impl Default for UpdateData {
    fn default() -> Self {
        Self {
            current_version: CURRENT_VERSION.to_string(),
            status: UpdateStatus::Idle,
            manifest: None,
        }
    }
}

impl UpdateData {
    pub fn check_started(&mut self) {
        self.status = UpdateStatus::Checking;
        self.manifest = None;
    }

    pub fn check_finished(&mut self, result: Result<Option<UpdateManifest>, String>) {
        match result {
            Ok(Some(manifest)) => {
                match is_newer_version(&self.current_version, &manifest.version) {
                    Ok(true) => {
                        self.status = UpdateStatus::Available {
                            version: manifest.version.clone(),
                        };
                        self.manifest = Some(manifest);
                    }
                    Ok(false) => {
                        self.status = UpdateStatus::UpToDate {
                            latest: manifest.version,
                        };
                        self.manifest = None;
                    }
                    Err(message) => self.failed(message),
                }
            }
            Ok(None) => {
                self.status = UpdateStatus::UpToDate {
                    latest: self.current_version.clone(),
                };
                self.manifest = None;
            }
            Err(message) => self.failed(message),
        }
    }

    pub fn download_started(&mut self, version: impl Into<String>) {
        self.status = UpdateStatus::Downloading {
            version: version.into(),
            downloaded: 0,
            total: None,
        };
    }

    pub fn download_progress(&mut self, downloaded: u64, total: Option<u64>) {
        if let UpdateStatus::Downloading {
            version,
            downloaded: current,
            total: current_total,
        } = &mut self.status
        {
            *current = downloaded;
            if total.is_some() {
                *current_total = total;
            }
            let _ = version;
        }
    }

    pub fn verify_started(&mut self, version: impl Into<String>) {
        self.status = UpdateStatus::Verifying {
            version: version.into(),
        };
    }

    pub fn install_started(&mut self, version: impl Into<String>) {
        self.status = UpdateStatus::Installing {
            version: version.into(),
        };
    }

    pub fn installed(&mut self, version: impl Into<String>) {
        self.status = UpdateStatus::Installed {
            version: version.into(),
        };
        self.manifest = None;
    }

    pub fn failed(&mut self, message: impl Into<String>) {
        self.status = UpdateStatus::Failed {
            message: message.into(),
        };
    }

    pub fn busy(&self) -> bool {
        self.status.busy()
    }

    pub fn available_version(&self) -> Option<&str> {
        self.manifest
            .as_ref()
            .map(|manifest| manifest.version.as_str())
    }

    pub fn summary(&self) -> String {
        self.status.label()
    }

    pub fn install_label(&self) -> Option<String> {
        self.available_version()
            .map(|version| format!("Install update v{version}"))
    }
}
