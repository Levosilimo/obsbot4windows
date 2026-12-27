# Decisions

Every measured decision and its evidence belongs here. Append; do not rewrite old decisions without marking supersession.

## 2026-12-26: Windows UVC vendor transport

**Decision.** Use Media Foundation (`IMFMediaSource`/`IMFActivate`/`MEDIASOURCE` activation) with `IKsTopologyInfo` and `IKsControl` as the primary path for UVC Extension Unit calls; keep DirectShow (`IAMCameraControl`, `IKsTopologyInfo`/`IKsControl`) as fallback. Do not bind WinUSB/libusb to `MI_00`, and do not add a kernel filter driver.

**Why.** Both MF and DirectShow reach the same `usbvideo.sys`/KS proxy; MF is the modern, Microsoft-recommended source and KS interfaces can be obtained from the activated media source, while DirectShow is proven in reference OBSBOT clients. `IMFExtendedCameraController`/`IMFExtendedCameraControl` only covers standardized `KSPROPERTY_CAMERACONTROL_EXTENDED_*` properties and cannot carry arbitrary vendor XU GUID sets. WinUSB binding replaces `usbvideo.sys` and breaks OBS/Teams/browser capture. A kernel filter driver adds signing and maintenance without changing the actual control transfer path.

**Evidence.** `hellwand/obsbot4linux` Linux transport uses `/dev/videoN` + `UVCIOC_CTRL_QUERY`; `lxman/obsbot-mcp/native/windows/helper.cpp` uses DirectShow `IKsTopologyInfo`/`IKsControl` with `PROPSETID_VIDCAP_EXTENSION_UNIT`; `RowLabCode/mmdevice-uvc` `MFCapture.cpp` uses `MFEnumDeviceSources` + `IMFMediaSource` + `IKsTopologyInfo`; `3dtof/voxelsdk/Voxel/UVCXU.cpp` and `OrbbecSDK_v2` use MF/KS for UVC XU; `chromium/media/capture/video/win/video_capture_device_mf_win.cc` uses MF for capture with standard controls; `Pangolin` `uvc_mediafoundation.cpp` uses MF capture but not XU; `webcamoid` provides both MF and DirectShow implementations with `uvc_get_len`/`uvc_get_cur`/`uvc_set_cur` through KS. All paths end at `usbvideo.sys`; the transfer cost is dominated by firmware/USB, not the COM wrapper.

**Consequence.** `obsbot-windows` implements `Transport` with MF/KS first and a DirectShow fallback behind the same trait; standard controls are mapped separately in issue #5.

## 2026-12-26: Shared crates and Windows names

**Decision.** Keep upstream crate names (`obsbot-proto`, `obsbot-device`, `obsbot4linux`, `obsbot4linuxd`) and protocol 2 unchanged for upstream sync; add `crates/obsbot-windows` for Windows-only transport/bus/facts/lock and expose Windows binaries named `obsbot4windowsd.exe` and `obsbot4windows.exe`.

**Why.** Upstream has 200+ model/protocol tests and a documented protocol surface; rewriting or renaming the workspace would make future upstream sync a merge conflict and break the public protocol schema.

## 2026-12-26: Upstream comments exception for port-owned code

**Decision.** Port-owned Rust crates and files carry no comments. Existing upstream files keep their upstream comments until a file is rewritten for a port change. `crates/obsbot-gates` enforces the rule on port-owned crates only.

**Why.** Stripping documentation from 140 upstream Rust files (including schema/ledger comments) would make upstream review and sync impractical. New port code follows the no-comment doctrine; any upstream rewrite follows it when touched.

## 2026-12-26: Fork baseline and repo

**Decision.** Forked `hellwand/obsbot4linux` default branch `main` at `119c23e` (v1.5.0 plus project page) to `Levosilimo/obsbot4windows`, public, issues enabled, upstream remote retained. Linux test baseline: workspace tests pass except `check_model` which requires `numpy` in the test Python environment; it ran 23 passed, 1 failed for that missing dependency before environment setup.

**Evidence.** `gh repo fork hellwand/obsbot4linux --clone=false --fork-name obsbot4windows`; `gh repo view Levosilimo/obsbot4windows` shows `isFork: true`, parent `hellwand/obsbot4linux`.

## 2026-12-26: Windows build baseline (#2)

**Decision.** Windows builds compile the shared protocol, model, replay/fake and gate code; Linux-only subsystems (`nix`, V4L2 ioctls, sysfs, Unix sockets, signals, `/proc`) are behind `cfg(unix)`. Until issues #7 and #8 replace them, the Windows `obsbot4linuxd` and `obsbot4linux` binaries exit with an explicit not-implemented message, and Unix-only integration tests are `cfg(unix)`.

**Why.** This gives a real Windows compile/test baseline and CI without pretending the Linux transport or IPC exists on Windows. The shared model, replay transport, protocol schema/transcripts/validator and doctrine gates run on Windows now; daemon/CLI porting remains issues #7-#9.

**Evidence.** `cargo check --locked --target x86_64-pc-windows-msvc -p obsbot-device -p obsbot-proto -p obsbot4linux -p obsbot4linuxd --all-targets` finished successfully; Linux workspace tests pass after the cfg split. Windows CI job runs the same gates on `windows-latest`.

**Hook optimization.** The workspace suite takes ~170 s on this tree because `check_model` alone takes ~108 s and the daemon/CLI suites add ~30 s. Pre-commit now runs only format, clippy, `obsbot-gates` (~0.1 s) and aislop; the full `cargo test --workspace --locked` moved to pre-push and CI. A commit now costs about 5 s instead of ~170 s; a push still pays the full suite once.

## 2026-12-26: Extension-unit transport over Media Foundation KS (#3)

**Decision.** The KS property set for an extension-unit selector is the camera's XU descriptor GUID (`9a1e7291-6843-4683-6d92-39bc7906ee49` for the Tiny 2 Lite), with `Property.Id = selector`, `Property.Flags = KSPROPERTY_TYPE_GET|KSPROPERTY_TYPE_TOPOLOGY` (or `SET`), `NodeId` from `IKsTopologyInfo::get_NodeType`. The node is chosen by matching the XU GUID first, then `KSNODETYPE_DEV_SPECIFIC`. MF activation uses `MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID` plus `..._SYMBOLIC_LINK`, `MFCreateDeviceSource`, `IKsTopologyInfo`, and `CreateNodeInstance(node, IID_IKsControl)`; DirectShow fallback enumerates `CLSID_VideoInputDeviceCategory`, matches the moniker display name's device path against the symbolic link, binds `IBaseFilter` and queries `IKsTopologyInfo`.

**Why.** Windows KS exposes UVC extension units through the descriptor GUID in `Property.Set`, not a fixed PROPSETID: `IntelRealSense/librealsense` `src/mf/mf-uvc.cpp` uses `xu.id` and a node id, `Pangolin` `uvc_mediafoundation.cpp` uses the XU descriptor GUID with `KSPROPERTY_TYPE_TOPOLOGY`, and `3dtof/voxelsdk` `Voxel/UVCXU.cpp` obtains `IKsTopologyInfo` from the filter/source and `CreateNodeInstance`. The DirectShow path in `Pangolin` matches the moniker's device path up to the final GUID because MF and DirectShow generate different symbolic-link GUIDs.

**Error mapping.** `ERROR_MORE_DATA`/`ERROR_INSUFFICIENT_BUFFER` become `KsError::MoreData(returned)`; `xu_len` reads the length from that returned count. Device-not-connected/no-such-device/device-removed/device-not-available/system-shutdown/`MF_E_SHUTDOWN` map to `CameraError::Gone`. Property refusals (`E_ACCESSDENIED`, `E_FAIL`, not-found, invalid-parameter, not-supported) map to `Rejected` inside `KsProperty`, but `open` maps the same codes to `Io` (permission is not a refusal); timeouts become `NoAnswer`. Other codes are `Io` with the HRESULT and message. `xu_get` first checks the selector length and requires an exact buffer/returned count; `xu_set` pads a short frame with zeros to the selector length and refuses an over-long one before sending.

**Scope boundary.** `Xu<C>` implements the existing `Transport` extension-unit methods now; standard UVC controls, USB facts, video name and on-air still return an explicit `Io` error until issues #5 and #6 fill them. `KsControl` is `unsafe impl Send` because the windows-rs COM interface is not `Send`; the transport is moved to one worker thread at a time under MTA COM initialization, and the daemon must call COM initialization on the worker in #7. The keep-alive handle is `Rc`, not shared; moving the transport moves the only handle. This is recorded so the port does not treat the interface as shareable.

**Evidence.** Linux `cargo test -p obsbot-windows`: 17 tests passed (selector GUID/node/flags, 60-byte GET/SET, GET_LEN MoreData and invalid lengths, zero padding, absent unit with GUID in error, disconnected device, refusal without retry, timeout to NoAnswer, stale answer overwritten, HRESULT classification, DirectShow path matching). Windows target `cargo check --all-targets` compiles the MF and DirectShow modules; hardware probing of the Tiny 2 Lite remains issue #4, so no real-device claim is made here.

## 2026-12-26: Tiny 2 Lite hardware probe and Windows fixtures (#4)

**Probe.** On the owned camera (`3564:fef9`, USB instance `USB\VID_3564&PID_FEF9&MI_00\8&34A56107&0&0000`, attached to Windows, not usbipd) on Windows 10.0.22621.0 (build 22621), Rust 1.92.0, `cargo run --example probe -p obsbot-windows` enumerated MF video inputs:
`USB Video Device`, link `\\?\usb#vid_3564&pid_fef9&mi_00#8&34a56107&0&0000#{e5323777-f976-4f5b-9b55-b94699c46e44}\global`. Media Foundation activation and topology succeeded (`source=media_foundation`, `node_id=2`, XU GUID `9a1e7291-6843-4683-6d92-39bc7906ee49`); DirectShow fallback was not needed.

**Selectors.** `GET_LEN` returned 60 bytes for `0x06`, `0x02`, `0x0c`, and `0x0d`.

**Status block (selector `0x06`, 60 bytes).**
`270101020000000100037800000001070100000001002100000103000000553c00011200020000000000000000000000000000000000000000000000`
Decodes through `tiny2lite::decode::status` to asleep=true, anti_flicker=60hz, HDR=false, region=face, noise_reduction=off, auto sleep enabled 120 s, focus.region=global, field_of_view=wide, mirror=false, wake_zoom=1.99, tracking.mode=static, auto_gain=true, sleep.background=black, frame_rate=60, power_on.mode=static, led.brightness=1, tracking.profile=sport. These are the camera's current user settings, not the upstream capture 01 values; the values differ accordingly.

**Firmware reply (query `0x0408` rcv `0x0d`, sequence `0x97f8`, selector `0x02`, 60 bytes).**
`aa29f8970c00af9f0d0a08040800e6d50305020600000000000000000000000000000000000000000000000000000000000000000000000000000000`
`parse_answer` accepts it as `Answer::Value([03 05 02 06 00 00 00 00])`; `decode::firmware` gives **6.2.5.3**. The raw selector reply header has byte 8 = `0x0d` and byte 9 = `0x0a`; the parser checks the header/data CRCs and command word, so the fixture assertion does not assume a fixed reply header order beyond the codec.

**Writes.** No vendor state was written. The only outgoing frame was the standard identity query `0x0408` on selector `0x02` (in the Tiny 2 Lite send table); the camera settings were left as found.

**Fixtures.** `crates/obsbot-windows/tests/fixtures/windows_status.hex`, `windows_firmware_reply.hex`, and the probe output `windows_probe.txt` are asserted in `tests/fixtures.rs` (3 tests: status decode, query codec plus firmware decode, metadata/guid/lengths). The probe is `crates/obsbot-windows/examples/probe.rs`; `open_media_foundation`/`open_directshow` are separate functions so a probe can record which path worked. Linux workspace tests plus Windows target clippy/check are rerun before commit.


## 2026-12-26: Windows standard UVC controls (#5)

**Decision.** Map the model's V4L2 control ids to `IAMVideoProcAmp` and `IAMCameraControl` obtained by `IKsTopologyInfo::CreateNodeInstance` (first topology node exposing each interface) and attach the backend to `Xu<C>` behind a mockable `StandardControls` trait. `Xu<C>::new` keeps tests independent of COM; the Windows open paths attach `WindowsControls` to both Media Foundation and DirectShow transports. This supersedes the #3 scope boundary that standard controls returned `Io` until #5.

**Mapping.** `0x0098_0900`/`0901`/`0902`/`0903` -> VideoProcAmp Brightness/Contrast/Saturation/Hue; `0x0098_091b` -> Sharpness; `0x0098_091c` -> BacklightCompensation; `0x0098_0913` -> Gain; `0x0098_0918` -> PowerLineFrequency (property 13, outside the DirectShow `VideoProcAmpProperty` enum but accepted by KSPROXY); `0x0098_090c` and `0x0098_091a` -> WhiteBalance flags/value; `0x009a_0901` and `0x009a_0902` -> CameraControl Exposure flags/value; `0x009a_090c` and `0x009a_090a` -> CameraControl Focus flags/value; `0x009a_090d` -> CameraControl Zoom.

**Measured ranges.** Tiny 2 Lite on Windows 10.0.22621.0 build 22621, firmware 6.2.5.3, `cargo run --example controls_probe -p obsbot-windows`: brightness/contrast/saturation/hue/sharpness `0..100` step 1 default 50; exposure compensation `0..18` step 1 default 9; gain `1..64` step 1 default 1; white-balance temperature `2000..10000` step 100 default 5000; white-balance auto `0..1` step 1 default 1; exposure mode `0..1` step 1 default 0 (manual=1, auto=0/3); exposure time `1..2500` 100 us units step 1 default 313 from IAM `-13..-2` step 1 default `-5`; focus mode `0..1` step 1 default 1; focus position `0..100` step 1 default 0; power line `0..3` step 1 default 3 (current 2 restored); zoom `0..100` step 1 default 0.

**Exposure conversion.** IAM camera exposure is integer log2 seconds while the model uses 100 us units: units = round(2^v * 10000) clamped to v in `-13..-2`; v = round(log2(units * 0.0001)) clamped to `-13..-2`; units <= 0 is rejected before hardware. Hardware round-trips: 1250 -> -3 -> 1250, 625 -> -4 -> 625, 2500 -> -2 -> 2500, 1 -> -13 -> 1; raw 3000 -> -2 -> 2500 (IAM clamps -14/-1 to -13/-2 too); raw 330 maps to -5 and reads back 313. Windows integer log2 cannot represent arbitrary 100 us values; the converted range default is therefore 313 while the camera's raw UVC descriptor default is 330. This is recorded as an honest Windows API quantization, not replaced with 330.

**Automatic-mode behavior.** Measured IAM `Set` while automatic is on switches the flag (and preserves the current value when setting Auto: white balance kept 4800, exposure kept -13, focus kept 50) instead of refusing; setting Manual with a value writes that value. To preserve the shared model's Linux contract, `ctrl_set` checks the automatic counterpart first for white-balance temperature, exposure time, exposure gain and focus position, returns `CameraError::Rejected` naming the control with no write call, and sets Auto/Manual flags while preserving the current value when changing mode. Invalid enum values (exposure mode not 0/1/3, white-balance auto or focus auto not 0/1) are rejected without a backend call. IAM rejects out-of-range plain controls (brightness 101, focus 101, zoom 101) with HRESULT `0x80070057`, classified `Rejected`; unknown ids have `ctrl_range == Ok(None)` and `ctrl_get`/`ctrl_set` an `Io` "not mapped" error.

**Zoom.** IAM Zoom is asynchronous and ignored while the camera sleeps (the probe wakes and restores sleep): setting 50 settled to readback 50 after 1658 ms and the `0x6804` query reported factor 2.51; restoring 0 settled after 1654 ms. The model's daemon must allow for the movement lag when reading zoom back. All other mapped controls round-tripped in the probe, including power line 0..3, white balance auto/manual, focus auto/position, exposure mode/time/gain, and the probe restored every value and the asleep state (`failures=[]`).

**Evidence.** `crates/obsbot-windows/examples/controls_probe.rs`; recorded output `crates/obsbot-windows/tests/fixtures/windows_controls.txt` asserted in `tests/fixtures.rs`; mock tests in `tests/controls.rs` and conversion/table tests in `src/controls.rs`. `cargo test -p obsbot-windows` (Linux) passes; Windows target clippy and tests are rerun before commit.

## 2026-12-26: Windows bus, USB facts, lock and on-air (#6)

**Decision.** `WindowsSource` enumerates `3564:fef9` video devices through SetupAPI (`USB` enumerator, `MI_00` camera child and its composite parent), resolves the symbolic link with `CM_Get_Device_Interface_ListW`, opens the parent USB hub with `CreateFileW` and reads `USB_NODE_CONNECTION_INFORMATION_EX` plus the configuration descriptor with `IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX`/`IOCTL_USB_GET_DESCRIPTOR_FROM_NODE_CONNECTION`. `usb.path` is the parent instance's location suffix (e.g. `7&2d79cc36&0&3`), `devnum` is the hub-reported device address (`DeviceAddress`), and the port address (location suffix's final component) is used for hub IOCTLs. The composite parent's `BusReportedDeviceDesc` supplies `usb.product_name`; the `MI_00` child's supplies the video interface name (`video_name`); descriptor strings are read from the camera; `serial_present` is `serialIndex != 0` and the serial string is read on demand by index. `hold`/`release` use a per-video-instance named mutex (`Local\obsbot4windows-camera-<fnv64>`), case-insensitive and held across processes, with `NODE_LOCK_WAIT = 5 s`; timeout maps to `CameraError::Locked` and `WAIT_ABANDONED` counts as acquired. `on_air` checks the device node is present, then runs a Media Foundation `IMFSensorActivityMonitor` for one report: a matching device path yields `active` when any process reports streaming, and `apps` lists the streaming process image names excluding the daemon's own pid; absent reports after 500 ms yield the honest default `{active:false, apps:[]}`.

**Measured facts.** Tiny 2 Lite on Windows 10.0.22621.0 build 22621, attached to Windows, `cargo run --example bus_probe -p obsbot-windows`: one supported device `path=7&2d79cc36&0&3 devnum=54 vendor=3564 product=fef9 bcd=0510 product_name=Some("OBSBOT Tiny 2 Lite") interfaces=["0e","0e","01","01"] units=["2:9a1e7291-6843-4683-6d92-39bc7906ee49:19"] serial_present=false`. `bus.open` succeeded, `status` read 20 values with `asleep=true`, `usb` read `name=Some("OBSBOT Tiny 2 Lite StreamCamera")`, idle `on_air={active:false, apps:[]}`. Opening the video node with `CreateFileW` exclusive (`share=0`) and shared (`FILE_SHARE_READ|WRITE`) both returned `Ok` on this node, so no exclusive-open failure is claimed. Lock probe: `NODE_LOCK_WAIT=5 s`, first holder acquired, a second holder in another thread got `Err(Locked)` while held, and reacquired after release.

**On-air measurement.** `cargo run --example on_air_probe -p obsbot-windows` streams the camera in a child process for 6 s (`MF` source reader, 85 samples) while polling `camera.read("on_air")`: idle `{active:false, apps:[]}`, during streaming `{active:true, apps:["on_air_probe.exe"]}`, after child exit `{active:false, apps:[]}`. This validates `IMFSensorActivityMonitor` activity and process-name reporting on the owned unit. Hardware fixtures recorded in `crates/obsbot-windows/tests/fixtures/windows_bus.txt` and `windows_onair.txt` and asserted in `tests/fixtures.rs` (scan facts, open/status/usb/on_air idle, lock contention, streaming detection/name/clear). Replug identity is covered by `Found { usb.path, devnum }`: the bus reports the hub `DeviceAddress` in `devnum` and tests keep devnum changes distinct for the same path.

**Limits.** The Windows device path format differs from Linux sysfs (`7&2d79cc36&0&3` is the parent instance location suffix) but remains stable per hub port; a replug increments `devnum` (USB device address). The sensor activity monitor reports the process that holds the camera streaming; the daemon's own pid is excluded from `apps`. No vendor state was written by the probe; the camera settings were left as found.

**Evidence.** Windows target `cargo test --offline -p obsbot-windows` passed 46 tests (8 unit, 8 bus, 7 controls, 6 fixtures, 17 xu); Linux `cargo fmt --check`, clippy and workspace tests pass before commit. Probe outputs: `bus_probe` and `on_air_probe` recorded in fixtures.

## 2026-12-26: Windows named-pipe daemon IPC (#7)

**Decision.** `obsbot-proto::ipc` is the single platform IPC layer. Unix keeps the Unix domain socket at `$OBSBOT4LINUX_SOCKET` or `$XDG_RUNTIME_DIR/obsbot4linux.sock` with `flock` single-instance locking and systemd socket activation for `LISTEN_FDS`. Windows serves byte-mode, overlapped `CreateNamedPipeW` instances at `\\.\pipe\obsbot4windows`, overridable by `OBSBOT4WINDOWS_PIPE`, with `PIPE_REJECT_REMOTE_CLIENTS` and a per-user DACL `D:P(A;;GA;;;OW)(A;;GA;;;SY)`. The Windows single-instance lock is a named mutex `Local\obsbot4windows-daemon-<fnv64>` hashed from the case-insensitive endpoint; a second instance returns `another daemon holds <endpoint>`. The listener pre-creates the next overlapped pipe instance before blocking in `ConnectNamedPipe`, and clients retry `ERROR_PIPE_BUSY` through `WaitNamedPipeW` for up to 500 ms. Windows named pipes have no native half-close: `shutdown(Write)` and `shutdown(Both)` close the connection handle, which the peer observes as EOF (`ERROR_BROKEN_PIPE` mapped to end of stream). Cancelled or timed-out overlapped operations use `CancelIoEx` and drain the completion before returning. `obsbot4windowsd.exe` wraps the existing daemon library and installs a `SetConsoleCtrlHandler` for Ctrl+C, Ctrl+Break, close and shutdown events that sets the daemon stop flag.

**Evidence.** Linux `cargo test --offline -p obsbot-proto --test ipc` 6/6 and `cargo test --offline -p obsbot4linuxd --lib` 122/122; Windows `cargo test --offline -p obsbot-proto --test ipc` 6/6 and `cargo test --offline -p obsbot4linuxd --lib` 120/120.


## 2026-12-27: Windows CLI and cross-platform client (#8)

**Decision.** `obsbot-proto` client connections, the blocking and subscribe clients, and the scripted test server use `obsbot_proto::ipc::{Listener, Stream}` instead of `UnixStream`/`UnixListener`. On Windows `socket_path()` resolves to `ipc::endpoint_path()`: `OBSBOT4WINDOWS_PIPE`, or `\\.\pipe\obsbot4windows` by default. `obsbot4linux`'s command-line library now builds and runs on Windows with the same arguments, clap parser, JSON output, exit codes and error text, adding only the platform hint `obsbot4windowsd` when the daemon is unreachable and a `SetConsoleCtrlHandler` implementation for `watch` that exits 0 after the current line completes. The shared `obsbot4linux` crate and its `[[bin]]` name remain unchanged; `crates/obsbot4windows` adds the `obsbot4windows` binary that calls `obsbot4linux::run` with `socket_path()`. Existing Linux CLI test files remain `cfg(unix)` and unchanged; platform-neutral CLI integration tests were added in `crates/obsbot4windows/tests/cli.rs` to exercise commands, JSON output, `watch`, and error paths against a fake daemon on both endpoints.

**Evidence.** Linux `cargo test -p obsbot-proto --test client --test client_subscribe --test ipc` (17 + 3 + 6 passed) and `cargo test -p obsbot4windows --test cli` (3 passed); Windows `cargo test -p obsbot-proto --test client --test client_subscribe` (17 + 3 passed) and `cargo test -p obsbot4windows --test cli` (3 passed). `socket_path()` override/default resolution is asserted by `crates/obsbot-proto/tests/ipc.rs` on both platforms.
