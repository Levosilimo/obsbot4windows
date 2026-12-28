# OBSBot4Windows port plan

Fork of [hellwand/obsbot4linux](https://github.com/hellwand/obsbot4linux) at `119c23e` (v1.5.0 + project page), GPL-3.0-or-later. Goal: the same protocol-2 daemon, CLI and Tiny 2 Lite support on Windows, without a Linux VM, without replacing the camera's `usbvideo.sys` driver, and without breaking OBS/Teams/browser capture.

## Scope

In scope:

- Windows transport for the OBSBOT UVC Extension Unit 2 (GUID `9a1e7291-6843-4683-6d92-39bc7906ee49`), selectors `0x06`, `0x02`, `0x0c`, `0x0d`.
- Standard UVC camera controls used by the Tiny 2 Lite through Windows APIs, preserving the V4L2 control ids internally so the existing `obsbot-device` model stays shared.
- Windows bus enumeration and USB facts for the Tiny 2 Lite (`3564:fef9`), hotplug by polling like the Linux daemon.
- Protocol 2 over a Windows local IPC channel, single-instance lock, graceful console shutdown.
- Windows CLI using the same commands and JSON output as `obsbot4linux`.
- Windows CI, release artifacts, docs, and hardware verification against the owned Tiny 2 Lite.
- Windows desktop app (GUI, tray, installer and updater) over protocol 2, with the native Direct2D/DirectWrite GUI replacing the Tauri shell, for the Tiny 2 Lite.

Out of scope for this port:

- Custom HID/USB filter drivers, WinUSB/libusb binding of `MI_00`, kernel changes, registry hacks, firmware update flow, and unsupported camera models.
- Camera preview (deferred until after the control, tray and installer flow is stable).
- Linux packaging changes.

## Transport decision

Use **Media Foundation + `IKsTopologyInfo`/`IKsControl`** as the primary path. Both DirectShow and Media Foundation end at the same Kernel Streaming proxy (`usbvideo.sys` -> topology nodes -> `PROPERTIES_VIDCAP_EXTENSION_UNIT`); Media Foundation is the modern, Microsoft-recommended source, while DirectShow remains the proven fallback (used by reference OBSBOT clients). `IMFExtendedCameraController`/`IMFExtendedCameraControl` is insufficient: it exposes only standardized `KSPROPERTY_CAMERACONTROL_EXTENDED_*` controls, not arbitrary vendor GUID property sets. WinUSB/libusb is rejected because binding `MI_00` replaces `usbvideo.sys` and breaks normal capture.

Standard UVC controls use `IAMVideoProcAmp`, `IAMCameraControl` and/or the matching KS property sets on the topology nodes, mapped to the V4L2 control ids the model already uses. Mapping and unit conversions must be measured on the Tiny 2 Lite, not assumed from the UVC spec.

## Desktop app decision

The desktop app is a native Windows Direct2D/DirectWrite shell over the protocol-2 daemon and Media Foundation preview backend, built from `crates/obsbot4windows-gui-core` (platform-neutral model, layout, views, `Painter`/`Host` contracts and mock tests) plus `crates/obsbot4windows-gui-native` (Win32 window, DWM themes, Direct2D painter, clipboard and file dialogs). The earlier Tauri 2 + Svelte `app/` shell was removed after native parity; the native GUI now ships through the NSIS installer, native updater and Windows CI. The app attaches to an existing daemon or hosts `obsbot4linuxd` in-process; the portable daemon and CLI remain for headless use. Preview, tray, autostart, updater and installer are ported issue by issue; a Linux backend is deferred in #35.

## Quality doctrine for this port

- Rust source owned by the port has no comments; names and structure carry intent. Upstream files retain their comments until rewritten, to keep upstream sync and review possible (decision recorded in `docs/decisions.md`).
- `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` are gates.
- New port code is dead-code-free, has real unit tests and Windows compile checks, not simulated success.
- `lefthook` pre-commit runs gates; commit-msg runs commitlint and `block-no-verify`.
- Every change is tied to one issue. One issue in progress at a time. Issue descriptions carry a single measurable `Done when:` line and `blocked-by:` links.
- Every measured decision and its numbers go to `docs/decisions.md`; hardware evidence goes to the field ledger and fixtures.
- New source files are listed in `AGENTS.md`.

## Issues

| Issue | Deliverable | Blocked by |
| --- | --- | --- |
| #1 | Port doctrine, plan, issue template, gates, hooks, CI baseline | none |
| #2 | Workspace builds and tests on Windows | #1 |
| #3 | Media Foundation UVC XU transport with replay/unit tests | #2 |
| #4 | Tiny 2 Lite read-only hardware probe and Windows XU fixtures | #3 |
| #5 | Windows standard UVC control mapping and unit conversions | #4 |
| #6 | Windows bus enumeration, USB facts, on-air probe, device lock | #4 |
| #7 | Windows daemon IPC, single-instance lock, lifecycle | #2 |
| #8 | Cross-platform client and Windows CLI | #7 |
| #9 | Port daemon/CLI test harness to Windows | #8 |
| #10 | Windows release workflow, packaging and README | #8 |
| #11 | Full Tiny 2 Lite hardware verification matrix and docs update | #5, #6, #8, #10 |
| #12 | Split fork work into upstreamable PRs and open them | #11 |
| #13 | Tauri desktop app shell, protocol bridge and embedded daemon fallback | none |
| #14 | Full Tiny 2 Lite control panels with gating and confirmations | #13 |
| #15 | Tray utility, autostart, close-to-tray and diagnostics | #14 |
| #16 | NSIS installer, updater artifacts and release CI | #15 |
| #17 | GUI, tray and installer hardware/VM verification matrix | #16 |

## Architecture

- Keep `obsbot-proto`, `obsbot-device`, `obsbot4linux` and `obsbot4linuxd` crate names and protocol types for upstream sync. Add target-gated Windows modules where the existing crate needs platform code.
- Add `crates/obsbot-windows` for the Windows-only transport, enumeration, facts and lock. It implements the existing `Transport` and `Bus` contracts so `Tiny2Lite` remains shared.
- Transport methods keep the existing control-id vocabulary (`0x00980900` style V4L2 ids, selectors and frame bytes). Windows translation tables are isolated in the transport and calibrated by hardware tests.
- Extension unit calls use selector `0x06` (short GET_LEN/GET_CUR/SET_CUR and status block), `0x02` (framed commands and answers), `0x0c`/`0x0d` (preset list/entries). No direct HID or generic USB handles.
- Windows binaries are named `obsbot4windowsd.exe` and `obsbot4windows.exe`; Linux binaries keep their upstream names. Both speak protocol 2.
- IPC on Windows is a byte-mode named pipe (`\\.\pipe\obsbot4windows`, overridable by `OBSBOT4WINDOWS_PIPE`), newline-delimited JSON, one pipe instance per connection, per-user security. Unix keeps its Unix socket. A named mutex provides the single-instance lock; there is no systemd socket activation, udev or `flock`.
- Device lock uses a named mutex per camera instance with the same 5 s `NODE_LOCK_WAIT` semantics; it is not an advisory `flock` on a video node.
- Device facts come from the Windows enumeration/SetupAPI path, not `/sys`. The model-facing `Usb` struct is filled from the device instance and descriptors. `on_air` is best effort on Windows and must be measured; if no reliable probe exists it must report honestly rather than guess.

## Phases and acceptance

### Phase 0 - Foundation (#1)

- `PLAN.md`, `AGENTS.md`, `docs/decisions.md`, issue and PR templates.
- `crates/obsbot-gates`: comment-free spell and duplicate-production check for port-owned crates, docs map check.
- `lefthook.yml`, `commitlint.config.js`, hooks installed.
- Baseline gates run on the untouched upstream tree.

### Phase 1 - Build and transport (#2, #3, #4)

- Split workspace into Linux-only and Windows dependencies; `nix`, V4L2 ioctls, sysfs, Unix sockets, signals and `/proc` must compile out on Windows.
- `cargo test --workspace` green on Linux and Windows CI; `cargo clippy --workspace --all-targets -- -D warnings` green on both.
- `obsbot-windows` implements XU `xu_len`/`xu_get`/`xu_set` through Media Foundation KS, with DirectShow fallback behind the same transport.
- Replay/unit tests cover selector framing, 60-byte transfers, GET_LEN, absent unit, disconnect and stale answers.
- Hardware probe on the owned Tiny 2 Lite reads selector `0x06` status and `0x02` firmware reply, saves byte-for-byte fixtures and proves the reply matches `obsbot-proto`.

### Phase 2 - Controls and enumeration (#5, #6)

- Standard controls map V4L2 ids to Windows controls: brightness, contrast, saturation, hue, sharpness, gain, white balance auto/temperature, exposure auto/time/compensation, power line, zoom, focus auto/absolute. Ranges, units and rejected-when-auto behavior are measured on the Tiny 2 Lite.
- `ctrl_range` returns the camera's actual range/step/default in the model's V4L2 units; `inactive_control` behavior matches Linux where the camera refuses a write.
- Bus scans enumerate supported cameras without opening a stream, open the correct extension unit, identify serial/firmware, report the video interface name, and expose the on-air probe.
- Hotplug: unplug and replug under the same USB port produce a new enumeration; daemon drops the old camera and opens the new one.

### Phase 3 - Daemon and CLI (#7, #8, #9)

- `obsbot4windowsd` serves protocol 2 over the named pipe, enforces one instance, handles Ctrl+C/Ctrl+Break and clean shutdown, and works in `--fake` mode.
- `obsbot4windows` speaks the same `hello`, `status`, `get`, `set`, `do`, `describe`, `devices`, `watch` commands and JSON formats; JSON output stays machine-parseable with no monitor noise.
- The daemon/CLI test suites run on Windows (`--fake` plus replay transport) and Linux; no Unix-only test APIs in shared tests.
- `OBSBOT4WINDOWS_PIPE` and default pipe naming are documented; legacy env override behavior is defined and tested.

### Phase 4 - Release and verification (#10, #11)

- Windows release workflow builds and tests on `windows-latest`, publishes a portable zip and checksum; README has Windows install/use and known limitations.
- Hardware matrix on the owned Tiny 2 Lite covers identity, status, gimbal, tracking, framing, exposure, image, focus, presets, sleep/wake, restart, OBS/Teams concurrent streaming, hotplug and daemon restart. Each result is recorded in the ledger/decisions with the date and firmware.

### Phase 5 - Upstream (#12)

- Split the fork into reviewable PRs: portability/build gates, Windows transport/bus, Windows daemon/CLI/CI/docs. Follow upstream `CONTRIBUTING.md` (issue per PR, signed commits, green CI, evidence for camera commands, AI-assistance note).

### Phase 6 - Desktop app (#13-#17)

- #13: Tauri 2 + Svelte 5 + Vite + TypeScript shell, Rust protocol bridge, read-only devices/status/describe views, single-instance and embedded daemon fallback when no pipe is present.
- #14: All Tiny 2 Lite settings and actions from `describe`, dependency gating, pending/echo state, live state/pose/on-air subscriptions, explicit confirmations for destructive and restarting operations.
- #15: Tray icon and quick actions, close-to-tray, autostart, window state, Settings/Diagnostics with sanitized report copy; quitting stops only an owned daemon.
- #16: Per-user NSIS installer with hooks and shortcuts, portable CLI zip kept, Tauri updater with minisign signatures and `latest.json`, tag-driven release CI, Authenticode signing hook documented.
- #17: Hardware GUI/tray sweep on the owned Tiny 2 Lite and clean-VM install/upgrade/uninstall matrix recorded in `docs/field-ledger.md` and `docs/decisions.md`.

### Phase 7 - Native GUI migration (#28-#35)

- #28: Promote the Direct2D spike into `obsbot4windows-gui-core` and `obsbot4windows-gui-native`; keep Windows/COM/Direct2D types out of core/views and render all views through a mock painter on Linux CI.
- #29: Wire daemon state, live pose and gimbal actions into the native GUI; replace the spike's hardcoded gimbal readout.
- #30: Stream preview frames from `PreviewManager` through a raw RGBA sink into the native Direct2D bitmap.
- #31: Native control parity for all Tiny 2 Lite panels, gating, confirmations, presets, views and diagnostics.
- #32: Native tray, autostart, single-instance, window state, updater and embedded daemon lifecycle.
- #33: Keyboard navigation, accessibility, IME and high-DPI verification for the native shell.
- #34: Package and update the native GUI (NSIS per-user installer, native WinHTTP/minisign updater, tag release artifacts), switch CI to native checks/packaging and remove the Tauri/Svelte `app/` shell.
- #35: Deferred native Linux GUI backend over the same core/views and `Painter`/`Host` boundary.

## Risks and unknowns

- Media Foundation activation may not expose `IKsTopologyInfo` on every Windows build; probe before committing and keep DirectShow fallback.
- `IAMCameraControl` and `IAMVideoProcAm` expose different units/ranges than V4L2; all conversions need Tiny 2 Lite measurements.
- The on-air probe has no direct V4L2 equivalent; determine whether Windows exposes a reliable read-only signal or document a reduced best-effort behavior.
- Windows named pipe semantics differ from Unix sockets for half-close, shutdown and connection limit; tests must cover exact protocol edge cases.
- Upstream keeps extensive comments and docs; any rewrite shared with upstream must preserve their documentation or keep a fork-only layer.
- CI runner availability and unsigned binaries: portable zip is the default; installer code signing needs a certificate and is deferred.
