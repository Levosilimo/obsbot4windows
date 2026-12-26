pub fn normalise_device_path(raw: &str) -> String {
    let without_prefix = raw
        .strip_prefix("@device:pnp:")
        .or_else(|| raw.strip_prefix("@DEVICE:PNP:"))
        .unwrap_or(raw);
    let without_guid = without_prefix.split('{').next().unwrap_or(without_prefix);
    without_guid.trim_end_matches('#').to_ascii_lowercase()
}

pub fn directshow_matches(symbolic_link: &str, display_name: &str) -> bool {
    let wanted = normalise_device_path(symbolic_link);
    let offered = normalise_device_path(display_name);
    !wanted.is_empty()
        && !offered.is_empty()
        && (wanted == offered || offered.starts_with(&wanted) || wanted.starts_with(&offered))
}
