use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign::{PublicKey, SecretKeyBox};
use minisign_verify::{PublicKey as VerifyKey, Signature as VerifySignature};
use std::env;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    if let Err(message) = run() {
        eprintln!("obsbot4windows-updater-sign: {message}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--verify") {
        return verify_from_args(&args[1..]);
    }
    let (version, file) = parse_args(&args)?;
    let key_raw = env::var("TAURI_SIGNING_PRIVATE_KEY")
        .map_err(|_| "TAURI_SIGNING_PRIVATE_KEY is required".to_string())?;
    let password = env::var("TAURI_SIGNING_PRIVATE_KEY_PASSWORD").unwrap_or_default();
    let key_text = decode_key_text(&key_raw)?;
    let key_box = SecretKeyBox::from_string(&key_text)
        .map_err(|error| format!("cannot parse signing key: {error}"))?;
    let secret = key_box
        .into_secret_key(Some(password))
        .map_err(|error| format!("cannot decrypt signing key: {error}"))?;
    let public = PublicKey::from_secret_key(&secret)
        .map_err(|error| format!("cannot derive signing public key: {error}"))?;
    let file_name = file
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "installer path has no valid file name".to_string())?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("system clock error: {error}"))?
        .as_secs();
    let trusted_comment = format!("timestamp:{timestamp}\tfile:{file_name}\tversion:{version}");
    let reader =
        File::open(&file).map_err(|error| format!("cannot open {}: {error}", file.display()))?;
    let signature = minisign::sign(
        Some(&public),
        &secret,
        reader,
        Some(&trusted_comment),
        Some("signature from tauri secret key"),
    )
    .map_err(|error| format!("cannot sign {}: {error}", file.display()))?;
    let encoded = STANDARD.encode(signature.to_string().as_bytes());
    let output = signature_path(&file);
    let mut out = File::create(&output)
        .map_err(|error| format!("cannot create {}: {error}", output.display()))?;
    writeln!(out, "{encoded}")
        .map_err(|error| format!("cannot write {}: {error}", output.display()))?;
    println!("signed {} -> {}", file.display(), output.display());
    Ok(())
}

fn verify_from_args(args: &[String]) -> Result<(), String> {
    if args.len() < 4 {
        return Err(
            "usage: --verify <public-key-base64> <installer> <version> [signature-file]".into(),
        );
    }
    let key_text = decode_key_text(&args[0])?;
    let key = VerifyKey::decode(&key_text)
        .map_err(|error| format!("cannot decode public key: {error}"))?;
    let file = PathBuf::from(&args[1]);
    let version = &args[2];
    let signature_path = args
        .get(3)
        .map(PathBuf::from)
        .unwrap_or_else(|| signature_path(&file));
    let signature_b64 = std::fs::read_to_string(&signature_path)
        .map_err(|error| format!("cannot read {}: {error}", signature_path.display()))?;
    let signature_raw = STANDARD
        .decode(
            signature_b64
                .trim()
                .bytes()
                .filter(|byte| !byte.is_ascii_whitespace())
                .collect::<Vec<_>>(),
        )
        .map_err(|error| format!("signature is not valid base64: {error}"))?;
    let signature_text =
        String::from_utf8(signature_raw).map_err(|_| "signature is not valid UTF-8".to_string())?;
    let signature = VerifySignature::decode(&signature_text)
        .map_err(|error| format!("cannot decode signature: {error}"))?;
    let bytes =
        std::fs::read(&file).map_err(|error| format!("cannot read {}: {error}", file.display()))?;
    key.verify(&bytes, &signature, true)
        .map_err(|error| format!("signature verification failed: {error}"))?;
    let signed_version = signature
        .trusted_comment()
        .split('\t')
        .find_map(|field| field.strip_prefix("version:"))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "signature is not version-bound".to_string())?;
    if signed_version != version {
        return Err(format!(
            "signature is bound to version {signed_version}, not {version}"
        ));
    }
    println!("verified {} ({version})", file.display());
    Ok(())
}

fn parse_args(args: &[String]) -> Result<(String, PathBuf), String> {
    let mut version: Option<String> = None;
    let mut file: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--app-version" | "-v" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| "--app-version requires a value".to_string())?;
                version = Some(value.clone());
            }
            value if value.starts_with("--app-version=") => {
                version = Some(value["--app-version=".len()..].to_string());
            }
            value if value.starts_with('-') => return Err(format!("unknown option: {value}")),
            value => {
                if file.is_some() {
                    return Err("only one installer file is supported".into());
                }
                file = Some(PathBuf::from(value));
            }
        }
        index += 1;
    }
    let version = version.ok_or_else(|| "--app-version <version> is required".to_string())?;
    if version.trim().is_empty() {
        return Err("--app-version cannot be empty".into());
    }
    let file = file.ok_or_else(|| "installer file is required".to_string())?;
    if !file.is_file() {
        return Err(format!("installer file does not exist: {}", file.display()));
    }
    Ok((version, file))
}

fn decode_key_text(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.contains("untrusted comment:") {
        return Ok(trimmed.to_string());
    }
    let compressed: Vec<u8> = trimmed
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    let decoded = STANDARD
        .decode(&compressed)
        .map_err(|error| format!("signing key is not valid base64: {error}"))?;
    String::from_utf8(decoded)
        .map(|text| text.trim().to_string())
        .map_err(|_| "signing key is not valid UTF-8".into())
}

fn signature_path(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_os_string();
    name.push(".sig");
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_path_appends_extension() {
        assert_eq!(
            signature_path(&PathBuf::from("installer-setup.exe")),
            PathBuf::from("installer-setup.exe.sig")
        );
    }

    #[test]
    fn key_text_accepts_raw_and_base64_key_files() {
        let raw = "untrusted comment: rsign encrypted secret key\nAAAA\n";
        assert_eq!(decode_key_text(raw).unwrap(), raw.trim());
        let encoded = STANDARD.encode(raw.as_bytes());
        assert_eq!(decode_key_text(&encoded).unwrap(), raw.trim());
        assert!(decode_key_text("not base64!!!").is_err());
    }

    #[test]
    fn args_require_version_and_existing_file() {
        assert!(parse_args(&[]).is_err());
        assert!(parse_args(&["--app-version".into()]).is_err());
        assert!(parse_args(&["--app-version".into(), "1.6.0".into()]).is_err());
        assert!(
            parse_args(&[
                "--app-version".into(),
                "1.6.0".into(),
                "missing-installer.exe".into()
            ])
            .is_err()
        );
    }
}
