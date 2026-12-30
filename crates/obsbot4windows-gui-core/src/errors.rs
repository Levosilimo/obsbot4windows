pub fn friendly_camera_error(message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    let has = |needle: &str| lower.contains(needle);
    if has("access is denied")
        || has("permission denied")
        || has("e_accessdenied")
        || has("0x80070005")
        || has("cameras are blocked")
    {
        return "Windows denied camera access. Allow camera access in Windows Privacy settings or close the app holding it.".into();
    }
    if has("camera busy")
        || has("device busy")
        || has("resource busy")
        || has("in use")
        || has("another application is using")
        || has("another application is streaming")
        || has("another app is streaming")
        || has("streaming the camera")
        || has("camera held")
        || has("locked")
        || has("preempted")
        || has("0x800700aa")
        || has("0x800704c6")
    {
        return "Another app is using the camera. Close it or wait until it releases the camera, then retry.".into();
    }
    if has("disconnected")
        || has("device removed")
        || has("not found")
        || has("no such device")
        || has("gone")
        || has("0x8007048f")
        || has("0x80070002")
        || has("0x80070015")
    {
        return "The camera disconnected. Reconnect it and wait for it to come back.".into();
    }
    if has("timed out") || has("timeout") || has("no answer") {
        return "The camera did not answer in time. Check the cable and try again.".into();
    }
    if has("daemon unavailable")
        || has("could not connect")
        || has("connection refused")
        || has("no such file")
    {
        return "The camera service is not running. Start the daemon or refresh the state.".into();
    }
    if has("asleep") {
        return "The camera is asleep. Wake it before starting the preview or changing settings."
            .into();
    }
    message.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_camera_failures_get_actionable_copy() {
        let cases = [
            (
                "I/O error: Access is denied. (0x80070005)",
                "Windows denied camera access",
            ),
            (
                "another application is streaming the camera: obs64.exe",
                "Another app is using the camera",
            ),
            ("camera busy", "Another app is using the camera"),
            ("device removed", "The camera disconnected"),
            (
                "timed out waiting for camera",
                "The camera did not answer in time",
            ),
            ("daemon unavailable", "The camera service is not running"),
            ("camera asleep", "The camera is asleep"),
        ];
        for (raw, want) in cases {
            let text = friendly_camera_error(raw);
            assert!(text.contains(want), "{raw} -> {text}");
        }
    }

    #[test]
    fn unknown_errors_stay_verbatim() {
        assert_eq!(
            friendly_camera_error("tracking mode is refused"),
            "tracking mode is refused"
        );
    }
}
