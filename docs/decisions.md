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
