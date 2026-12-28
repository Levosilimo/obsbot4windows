# AGENTS.md

Repository: `Levosilimo/obsbot4windows`, a Windows port of `hellwand/obsbot4linux`. Read `PLAN.md` before starting. Work is driven by GitHub issues in this repo; issue bodies carry `Done when:` and `blocked-by:` lines that `project-state` derives the next task from.

## Port doctrine

- One issue in progress at a time. `state`/project-state shows the next ready issue; do not start another before the current one is closed.
- Every change belongs to an issue and a pull request is optional (docs-only changes can commit directly when justified); reference the issue in the commit body with `Fixes #N`.
- Rust source owned by the port has no comments. Upstream `obsbot-device`, `obsbot-proto`, `obsbot4linux` and `obsbot4linuxd` files keep upstream comments until rewritten; that exception is recorded in `docs/decisions.md`.
- No dead code, no speculative public APIs, no `allow` attributes added to silence warnings. `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo fmt --check` are gates.
- Tests are real: replay/fake transports exercise the same code path; Windows compile checks run on a Windows target; hardware claims need a measured capture or read-back on the Tiny 2 Lite.
- Every measured decision and number goes into `docs/decisions.md`; hardware evidence goes into fixtures or the field ledger.
- Commits follow conventional commits and are checked by commitlint. Upstream PR commits are signed; never use `--no-verify`.
- New source files must be added to the module map below. `crates/obsbot-gates` enforces the comment and docs-map rules for port-owned crates.

## Build and checks

- `cargo fmt --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked`
- On Windows: the same three commands with the MSVC toolchain, plus `npm ci`, `npm run check`, `npm test` and `npm run build` in `app/` before cargo clippy/test so the Tauri context has `app/dist`; build the production desktop app with `npm run tauri build` in `app/` for installers and updater artifacts, or `npm run tauri build -- --no-bundle` for a quick desktop compile (plain `cargo build` embeds the dev URL). The NSIS build expects `scripts/prepare-desktop.ps1` and signing expects `TAURI_SIGNING_PRIVATE_KEY`/`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
- `lefthook` pre-commit runs format, clippy, the doctrine gates and aislop; the full `cargo test --workspace --locked` runs on pre-push and in CI. `bunx @commitlint/cli@21 --edit <file>` checks the message; `bunx block-no-verify` forbids bypasses.

## Module map

Upstream crates (kept, comments retained per decision):

- `crates/obsbot-proto/src/**` - protocol 2 types, schemas, client, socket path and cross-platform IPC over Unix sockets or Windows named pipes.
- `crates/obsbot-proto/tests/ipc.rs` - cross-platform IPC framing, EOF, instance-lock and stale-endpoint tests.
- `crates/obsbot-device/src/**` - transport contract, UVC frame/link, Tiny 2 Lite model, replay/fake transports, sysfs enumeration on Linux.
- `crates/obsbot4linuxd/src/**` - Linux daemon: acceptor, registry, workers, queue, table, hotplug, fake control socket.
- `crates/obsbot4linux/src/**` - Linux CLI: args, read/write/describe/select/render/session/watch.

Port-owned crates:

- `crates/obsbot-gates/Cargo.toml` - doctrine gate package.
- `crates/obsbot-gates/src/lib.rs` - owned-crate discovery and Rust source listing used by gate tests.
- `crates/obsbot-gates/tests/no_comments.rs` - comment-free check for port-owned crates.
- `crates/obsbot-gates/tests/no_duplicates.rs` - duplicate production item check for port-owned crates.
- `crates/obsbot-gates/tests/docs.rs` - module-map and documentation presence check.
- `crates/obsbot-windows/Cargo.toml` - Windows transport package with target-gated `windows` dependency.
- `crates/obsbot-windows/src/lib.rs` - module exports and the Windows `open` re-export.
- `crates/obsbot-windows/src/guid.rs` - extension-unit GUID type, parser and display.
- `crates/obsbot-windows/src/error.rs` - Kernel Streaming error categories and mapping to `CameraError`.
- `crates/obsbot-windows/src/hresult.rs` - HRESULT classification for gone, refused, timeout, more-data and open errors.
- `crates/obsbot-windows/src/xu.rs` - extension-unit transport over a mockable KS channel, selector length/get/set, standard-control delegation and `Transport` implementation.
- `crates/obsbot-windows/src/controls.rs` - V4L2-to-IAM control mapping, exposure conversion, ranges, automatic-mode gating and the mockable `StandardControls` backend trait.
- `crates/obsbot-windows/src/topology.rs` - KS topology node selection and extension-unit open flow.
- `crates/obsbot-windows/src/bus.rs` - Windows device scan/open backend seam and `ObservedDevice` facts.
- `crates/obsbot-windows/src/transport.rs` - `DeviceTransport` combining the XU transport with the Windows host operations.
- `crates/obsbot-windows/src/usb.rs` - USB configuration descriptor parsing and USB facts for `obsbot_proto::Usb`.
- `crates/obsbot-windows/src/windows/bus.rs` - `WindowsHost` and `WindowsSource`: USB facts, serial, on-air, per-camera lock and camera open.
- `crates/obsbot-windows/src/windows/enumerate.rs` - SetupAPI/CM enumeration, hub port information, descriptor reads and presence checks.
- `crates/obsbot-windows/src/windows/lock.rs` - per-camera named mutex with the 5 s node lock wait.
- `crates/obsbot-windows/src/windows/on_air.rs` - Media Foundation sensor activity monitor for streaming state and app names.
- `crates/obsbot-windows/src/device_path.rs` - Media Foundation and DirectShow device-path normalisation and matching.
- `crates/obsbot-windows/src/windows/mod.rs` - Windows `open`: Media Foundation first, DirectShow fallback.
- `crates/obsbot-windows/src/windows/com.rs` - COM apartment session guard.
- `crates/obsbot-windows/src/windows/ks.rs` - `IKsControl::KsProperty` channel and COM keep-alive.
- `crates/obsbot-windows/src/windows/controls.rs` - `IAMVideoProcAmp`/`IAMCameraControl` backend opened on topology nodes and COM error classification.
- `crates/obsbot-windows/src/windows/mf.rs` - Media Foundation device activation, topology adapter and MF session.
- `crates/obsbot-windows/src/preview/mod.rs` - preview module exports.
- `crates/obsbot-windows/src/preview/types.rs` - preview state, error, format, raw RGBA frame event, status, snapshot types, `WindowsPreviewSource` trait and factory/sink aliases.
- `crates/obsbot-windows/src/preview/frame.rs` - YUY2/NV12 to RGBA color conversion, explicit-snapshot PNG encoding and collision-safe snapshot files.
- `crates/obsbot-windows/src/preview/metrics.rs` - rolling-window FPS sampling and latest-frame replacement/drop tracking.
- `crates/obsbot-windows/src/preview/mock.rs` - mock preview source for tests and `--fake` development.
- `crates/obsbot-windows/src/preview/manager.rs` - explicit Start/Stop worker, first-frame timeout, stalled warning, bounded UI-rate raw RGBA frame emission without per-frame PNG work, `is_active` and explicit snapshot access.
- `crates/obsbot-windows/src/preview/tests.rs` - preview state-machine, timeout, stall, drop, error, snapshot collision, FPS and YUY2/NV12 tests.
- `crates/obsbot-windows/src/windows/preview.rs` - Media Foundation `IMFSourceReader` preview transport selecting YUY2 640x480@30 or NV12 1280x720@30 and reporting the negotiated media type.
- `crates/obsbot-windows/src/windows/ds.rs` - DirectShow fallback enumeration, filter binding and topology adapter.
- `crates/obsbot-windows/tests/xu.rs` - mock KS channel/topology, selector frame, 60-byte, error, stale-answer and path tests.
- `crates/obsbot-windows/tests/controls.rs` - mock standard-control backend tests for ranges, every V4L2 mapping, flag preservation, automatic-mode refusals, exposure conversion and error classification.
- `crates/obsbot-windows/tests/bus.rs` - fake-backend bus tests for scan/open, USB descriptor facts, replug devnum identity and transport delegation.
- `crates/obsbot-windows/examples/probe.rs` - read-only Windows hardware probe for MF/DirectShow device enumeration and selector `0x06`/`0x02` reads.
- `crates/obsbot-windows/examples/controls_probe.rs` - Windows hardware probe for standard-control ranges, write/read round-trips, automatic-mode refusals, exposure clamps, zoom settling and state restore.
- `crates/obsbot-windows/examples/bus_probe.rs` - Windows hardware probe for bus scan facts, open/status/usb/on-air reads, video-node open checks and lock contention.
- `crates/obsbot-windows/examples/on_air_probe.rs` - Windows hardware probe that streams the camera in a child process and records on-air transitions and the streaming app name.
- `crates/obsbot-windows/tests/fixtures.rs` - Windows hardware fixture assertions for the captured status block, firmware reply, controls probe, bus/on-air probe and #11 hardware-matrix output.
- `crates/obsbot-windows/tests/fixtures/windows_matrix.txt` - recorded Windows Tiny 2 Lite #11 hardware-matrix rows (controls, focus/framing, tracking/gimbal/presets, sleep/wake, restarts, daemon concurrency and on-air apps).

- `crates/obsbot4windows/Cargo.toml` - Windows binary package for `obsbot4windowsd`.
- `crates/obsbot4windows/src/bin/obsbot4windowsd.rs` - Windows daemon entry point: arguments, fake mode, console Ctrl handler and clean shutdown.
- `crates/obsbot4windows/src/bin/obsbot4windows.rs` - Windows CLI entry point dispatching to the shared command-line library.
- `crates/obsbot4windows/tests/cli.rs` - CLI integration tests over the local IPC endpoint: commands, JSON output, watch events and error paths.
- `scripts/prepare-desktop.ps1` - stages the desktop sidecar `obsbot4windows.exe` and license for the Tauri NSIS build.
- `scripts/package-desktop.ps1` - collects the NSIS installer, updater signature, `.sig` and `latest.json` into `dist/`.
- `scripts/sign-windows.ps1` - optional Authenticode signing of binaries before bundling and the installer after bundling, refreshing the updater signature.
- `scripts/package-windows.ps1` - Windows packaging: version from `cargo metadata`, portable zip with docs and internal `SHA256SUMS.txt`, plus external checksums for all release assets.
- `.github/workflows/windows.yml` - Windows CI: frontend checks, fmt, clippy, workspace tests, release CLI build, sidecar staging, NSIS/updater build, optional signing, packaging, artifact upload and tag release asset publication.

Desktop app (#13):

- `app/src-tauri/Cargo.toml` - Tauri desktop package `obsbot4windows-gui`, Windows-gated Tauri dependencies and workspace members shared with the daemon.
- `app/src-tauri/build.rs` - runs `tauri-build::build()` on Windows only.
- `app/src-tauri/tauri.conf.json` - Tauri 2 product, window, CSP, frontend build commands, updater public key/endpoint and NSIS bundle metadata.
- `app/src-tauri/installer/hooks.nsh` - NSIS hooks that stop the app and daemon before install/uninstall, clear autostart values and refresh shell icons.
- `app/src-tauri/capabilities/default.json` - main-window capability with core permissions.
- `app/src-tauri/icons/32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, `icon.ico` - generated application icons.
- `app/src-tauri/src/lib.rs` - crate root exposing the bridge and Windows `run` entry.
- `app/src-tauri/src/main.rs` - binary entry point calling the Windows app entry and rejecting other platforms.
- `app/src-tauri/src/bridge.rs` - re-export of the shared `obsbot4windows-gui-bridge` crate for the frozen Tauri shell.
- `app/src-tauri/src/desktop.rs` - Windows-only Tauri commands (`bridge_hello`, `bridge_get`, `bridge_set`, `bridge_do`, `preview_status`, `preview_start`, `preview_stop`, `preview_snapshot`, `diagnostics_info`, `check_update`, `install_update`, `set_autostart`, `open_external_link`), single-instance/autostart/window-state/updater plugins, tray icon and menus, close-to-tray, watch-thread state sync, event emission and app lifecycle.
- `app/src-tauri/src/updater.rs` - updater check/install bridge over `tauri-plugin-updater`, typed update info and shutdown-before-install handling.
- `app/src-tauri/src/diagnostics.rs` - app version, bounded application log, sanitized devices report, project link allow-list and Windows shell open.
- `app/src-tauri/src/preview.rs` - Tauri preview controller over the shared manager, mock/real source selection, status events, PNG conversion only for the frozen Tauri data-URL frame event, and typed start/stop/snapshot replies.
- `app/src-tauri/src/tray_model.rs` - tray status, tooltip, wake/sleep, tracking-mode and preset view model built from bridge events, with unit tests.
- `app/src-tauri/src/window_fit.rs` - work-area window clamping helper for high DPI and small desktops, with unit tests.
- `app/package.json`, `app/package-lock.json` - Vite + Svelte 5 + TypeScript frontend dependencies and scripts (`check`, `test`, `build`).
- `app/vite.config.ts`, `app/svelte.config.js`, `app/tsconfig.json`, `app/index.html` - frontend build, Vitest, type-check and JSON fixture configuration.
- `app/src/main.ts` - Svelte mount point.
- `app/src/App.svelte`, `app/src/styles.css` - generated Overview, grouped control panels, Devices, Describe, Preview and Diagnostics views with live state, gating, confirmations, autostart toggle, report/log copy and disconnect handling over the protocol bridge.
- `app/src/SettingRow.svelte`, `app/src/FieldControl.svelte`, `app/src/ActionCard.svelte`, `app/src/PromptModal.svelte` - setting/action editors, typed controls, validation and confirmation prompts.
- `app/src/GimbalPad.svelte` - interactive gimbal pad (click/drag release-to-move, arrow-key nudges, hold-to-jog and safety stop) wired to `gimbal.move`/`gimbal.turn`/`gimbal.stop` and the tracking-step prompt.
- `app/src/labels.ts`, `app/src/logic.ts`, `app/src/gimbal.ts` - Tiny 2 Lite labels, help text, enum value labels, panel generation, validation, gating and display logic; gimbal geometry, bounds, command construction and jog session safety.
- `app/src/logic.test.ts`, `app/src/gimbal.test.ts` - Vitest tests over the real Tiny 2 Lite description, labels, gating, validation, drafts, action parameters and display formatting, plus gimbal geometry/nudge/command/jog-session tests.
- `app/src/api.ts`, `app/src/types.ts` - Tauri invoke/listen wrappers and protocol 2 TypeScript types.

Native GUI migration (#28):

- `crates/obsbot4windows-gui-core/Cargo.toml` - platform-neutral GUI model, layout, views, preview data, theme and painter/host contracts with no Windows dependency.
- `crates/obsbot4windows-gui-core/src/lib.rs` - core UI module exports.
- `crates/obsbot4windows-gui-core/src/theme.rs` - dark/light color palettes, WCAG contrast helper and layout constants.
- `crates/obsbot4windows-gui-core/src/layout.rs` - responsive card layout for the status-first shell.
- `crates/obsbot4windows-gui-core/src/model.rs` - UI state, hit regions, pointer/drag handling, effects, gimbal mapping, commands and keyboard shortcuts.
- `crates/obsbot4windows-gui-core/src/overlay.rs` - preview overlay geometry and visual area editor: linear approximate pan/tilt-to-frame mapping with degree rounding/clamping, handle drag/resize/nudge rules, letterbox-aware frame containment, target-box/return-pose parsing, draft/sent/readback state and Apply/Reset/Cancel command construction.
- `crates/obsbot4windows-gui-core/src/a11y.rs` - AccessKit accessibility tree update builder: stable hit node ids, roles, names, values, toggled/selected/numeric state, focus, modal dialog nodes and node-to-hit resolution.
- `crates/obsbot4windows-gui-core/src/binding.rs` - protocol description/state mapping into labels, values, units, constraints, requirements, pending/unread flags, actions and gating-ready field views.
- `crates/obsbot4windows-gui-core/src/panels.rs` - description-driven panel definitions grouping every described setting and action.
- `crates/obsbot4windows-gui-core/src/filter.rs` - pure settings/action search, Common/All and modified-only filtering, foldable section state, dirty-summary and setting help helpers.
- `crates/obsbot4windows-gui-core/src/profile.rs` - versioned writable settings profile export, validation/diff/ordered import plan, sanitized schema and import state machine helpers.
- `crates/obsbot4windows-gui-core/tests/profile.rs` - profile export/redaction, validation rejections, ordering, nullable handling, import preview/apply/failure state tests.
- `crates/obsbot4windows-gui-core/src/camera_check/mod.rs` - guided camera self-check entry, gating, tick loop, cancel, disconnect abort and command completion.
- `crates/obsbot4windows-gui-core/src/camera_check/types.rs` - self-check constants, statuses, row/run/report types, safe pose/tracking helpers and report JSON/text serialization.
- `crates/obsbot4windows-gui-core/src/camera_check/run.rs` - initial device/awake/identity/USB checks and preview start/first-frame/measurement steps.
- `crates/obsbot4windows-gui-core/src/camera_check/gimbal.rs` - tracking pause, gimbal center/stop/restore, cleanup sequencing and final-stop handling.
- `crates/obsbot4windows-gui-core/src/camera_check/commands.rs` - command acknowledgement/error/timeout transitions across self-check phases.
- `crates/obsbot4windows-gui-core/src/camera_check/finish.rs` - self-check finalization, overall status and report emission.
- `crates/obsbot4windows-gui-core/tests/camera_check.rs` - camera check sequencing, gating, preview skip/conflict/timeout, gimbal failure/restore, cancel cleanup, command timeout, report serialization and Diagnostics rendering tests.
- `crates/obsbot4windows-gui-core/src/preset_cards/mod.rs` - preset/view card module exports.
- `crates/obsbot4windows-gui-core/src/preset_cards/data.rs` - card kind/list parsing, pose comparison tolerances, cache-key sanitization/hash and next free slot helpers.
- `crates/obsbot4windows-gui-core/src/preset_cards/types.rs` - card action outcomes, recall run, command plan and editor flow types.
- `crates/obsbot4windows-gui-core/src/preset_cards/actions.rs` - card save/rename/delete/set-mode plans, confirmations, command readback outcomes, thumbnail gate/state/clear and device-change reset.
- `crates/obsbot4windows-gui-core/src/preset_cards/recall.rs` - recall command, bounded settle/timeout tick, pose/mode readback comparison and reached/mismatch/failure outcomes.
- `crates/obsbot4windows-gui-core/src/preset_cards/view.rs` - visual Presets/Views card panel, action buttons, thumbnail slot/outcome banner and collapsed advanced raw-action section.
- `crates/obsbot4windows-gui-core/tests/cards.rs` - pose tolerance, cache-key, save/rename/delete/set-mode, recall reached/mismatch/mode/timeout, explicit thumbnail gating/cache/clear and card rendering tests.
- `crates/obsbot4windows-gui-core/src/panel_state.rs` - per-panel field/action lists, drafts, submit/confirm paths, settings edits and action parameter handling.
- `crates/obsbot4windows-gui-core/src/editor.rs` - modal editor and confirm state, component/typed input validation, keyboard editing and parameter building.
- `crates/obsbot4windows-gui-core/src/shell.rs` - platform-neutral lifecycle helpers: tray state/icons from live state, diagnostics data and sanitized report, window placement encode/decode/clamping, autostart command, close-to-tray lifecycle and allowed project links.
- `crates/obsbot4windows-gui-core/src/status.rs` - prioritized Overview status model derived from connection/device/asleep/on-air/preview/pending/unread/restart/command/self-check state, with severity, explanation and actions.
- `crates/obsbot4windows-gui-core/src/support.rs` - sanitized support bundle files and bounded stored ZIP archive: manifest, sanitized report, redacted state snapshot, latest check report, events and bounded log tail with device/preset/view/on-air/path redaction.
- `crates/obsbot4windows-gui-core/src/preview.rs` - neutral preview state, format, statistics, snapshot result and frame data shared by the core and platform layers.
- `crates/obsbot4windows-gui-core/src/painter.rs` - minimal `Painter` trait, `TextStyle` and text alignment contract implemented by backends.
- `crates/obsbot4windows-gui-core/src/host.rs` - `Host` contract for theme, confirmed preview start, preview stop/snapshot, redraw, clipboard and file dialogs.
- `crates/obsbot4windows-gui-core/src/view.rs` - view drawing helpers for cards, buttons, pills and text over a mockable painter.
- `crates/obsbot4windows-gui-core/src/views/mod.rs` - top-level native view composition.
- `crates/obsbot4windows-gui-core/src/views/sidebar.rs` - grouped sidebar, device card and theme switch.
- `crates/obsbot4windows-gui-core/src/views/modal.rs` - modal editor and confirmation dialog rendering.
- `crates/obsbot4windows-gui-core/src/views/panel.rs` - generic panel composition over described settings, sections and actions.
- `crates/obsbot4windows-gui-core/src/views/panel_fields.rs` - dense setting rows and action cards for every field kind and action parameter type.
- `crates/obsbot4windows-gui-core/src/views/panel_special.rs` - Devices, Description and Diagnostics panels with recent event log.
- `crates/obsbot4windows-gui-core/src/views/overview.rs` - readiness header, status strip, prioritized actionable health rows, recent activity and quick controls.
- `crates/obsbot4windows-gui-core/src/views/settings.rs` - dense image settings rows for brightness, frame rate, auto zoom and exposure.
- `crates/obsbot4windows-gui-core/src/views/preview_card.rs` - preview card with explicit Start/Stop/Snapshot, overlay/target/Apply/Reset/Cancel toolbar, idle/starting/running/stopping/asleep/conflict/unavailable/error states, conflict app names, live/stalled and format badges, FPS/age/drop/first-frame stats and snapshot/error result; when live, draws letterboxed frame overlays (target box, zone/hand rectangles with active handles, pose crosshair, return-pose markers, zoom chip) and feeds the live draft/readback legend.
- `crates/obsbot4windows-gui-core/src/views/gimbal.rs` - interactive gimbal pad card and Center/Stop controls.
- `crates/obsbot4windows-gui-core/src/views/tooltip.rs` - dwell-delayed hover tooltip overlay clamped to the client area.
- `crates/obsbot4windows-gui-core/src/views/context_menu.rs` - keyboard-navigable right-click context menu overlay with focus and hover state.
- `crates/obsbot4windows-gui-core/tests/render.rs` - mock painter/host integration coverage for all views with protocol-derived state, effects, clipboard and file dialogs on Linux CI, plus live preview overlay/visual area editor drag/apply/readback/reset/stopped/hidden coverage.
- `crates/obsbot4windows-gui-core/tests/controls.rs` - native control-panel inventory, typed field/action editing, meshes, validation, warnings, confirms, gating and error tests over the real Tiny 2 Lite description.
- `crates/obsbot4windows-gui-core/tests/shell.rs` - pure shell helper tests: tray states/actions from live state, sanitized report, window placement round-trip/clamping, autostart command, close-to-tray lifecycle and allowed project links.
- `crates/obsbot4windows-gui-core/tests/status.rs` - prioritized Overview status, disconnect stale reset, on-air/preview, command/in-flight, restart countdown, self-check severity, event timestamps/device-switch clear and unsupported/re-identifying tests.
- `crates/obsbot4windows-gui-core/tests/support.rs` - support bundle manifest/redaction, valid bounded ZIP content, no-check-report and export/copy-path hit tests.
- `crates/obsbot4windows-gui-core/tests/overlay.rs` - pure overlay mapping round-trip/clamping/rounding, minimum span and handle move/resize rules, handle hit ordering and letterbox containment tests.
- `crates/obsbot4windows-gui-core/tests/a11y.rs` - accessibility tree node id resolution, roles/names, focus, slider values and window boundary tests.
- `crates/obsbot4windows-gui-native/Cargo.toml` - Windows Direct2D/DirectWrite shell package with the shared preview backend.
- `crates/obsbot4windows-gui-native/src/lib.rs` - Windows entry export and non-Windows stub.
- `crates/obsbot4windows-gui-native/src/main.rs` - native GUI binary entry parsing `--light`/`--dark` (default follows the Windows theme), `--no-preview` and `--fake` (through the shared bridge parser), plus the daemon endpoint.
- `crates/obsbot4windows-gui-native/src/app.rs` - native app state, Direct2D paint pass, event dispatch, daemon command sending, Host implementation, clipboard and file dialogs.
- `crates/obsbot4windows-gui-native/src/backend.rs` - daemon bridge worker thread: attach/embedded daemon, initial hello/state, live watch subscription, command execution and backend event queue.
- `crates/obsbot4windows-gui-bridge/Cargo.toml` - shared protocol-2 daemon bridge crate used by both the native and frozen Tauri GUIs.
- `crates/obsbot4windows-gui-bridge/src/lib.rs` - daemon endpoint attachment or embedded fake/real daemon, hello/get/set/do replies, event watch loop with interruptible receiver, fake CLI argument parser and bridge tests.
- `crates/obsbot4windows-gui-bridge/tests/native_state.rs` - real fake-daemon integration tests driving the native core `State` through hello/state/live-pose, write/action readback, pending/error and disconnect cleanup.
- `crates/obsbot4windows-gui-native/src/platform.rs` - Win32 window, DWM dark/light theme, DPI handling, message loop and input dispatch.
- `crates/obsbot4windows-gui-native/src/app_log.rs` - app data/log paths under `%APPDATA%\dev.levosilimo.obsbot4windows`, bounded log append with rotation and tail reading, support directory and wall-clock timestamp helper.
- `crates/obsbot4windows-gui-native/src/support.rs` - native support bundle export writing the sanitized ZIP under the app support directory plus filesystem archive test.
- `crates/obsbot4windows-gui-native/src/autostart.rs` - current-user Run registry entry read/write/remove for Start with Windows.
- `crates/obsbot4windows-gui-native/src/instance.rs` - named-mutex single-instance claim and existing-window focus.
- `crates/obsbot4windows-gui-native/src/tray.rs` - `tray-icon`/`muda` native tray icon states, tooltip, menu construction, event bridge and state-driven sync.
- `crates/obsbot4windows-gui-native/src/window_state.rs` - saved window placement restore/save with high-DPI work-area clamping and minimum track size.
- `crates/obsbot4windows-gui-native/src/desktop_info.rs` - native Diagnostics snapshot assembly and allow-listed project link launching.
- `crates/obsbot4windows-gui-native/src/ime.rs` - native Win32 `EDIT` input overlay for modal fields with IME/clipboard/selection support and key interception.
- `crates/obsbot4windows-gui-native/src/painter.rs` - Direct2D/DirectWrite `Painter` implementation, preview bitmap upload and BGRA conversion.
- `crates/obsbot4windows-gui-native/src/preview.rs` - `NativePreview` wrapping the shared `PreviewManager` with mock/real source selection, raw RGBA/status sink handoff to `PreviewData`, blocking/conflict notes, explicit snapshot directory, explicit thumbnail PNG capture/load/clear/64-file prune under `%APPDATA%\dev.levosilimo.obsbot4windows\thumbnails` and unit tests.

## Hardware

Owned camera: OBSBOT Tiny 2 Lite, USB `3564:fef9` (Remo Tech), `bcdDevice` 5.10, composite UVC `MI_00` + UAC `MI_02`, no HID. Vendor control is UVC XU unit 2 GUID `9a1e7291-6843-4683-6d92-39bc7906ee49`; selector `6` = status/short settings, selector `2` = framed `AA` V3-16 messages with CRC-16/USB; modules `0x02` camera, `0x03` gimbal, `0x04` AI, `0x0d` upgrade. Read-only probes first; preserve factory state and restore before detaching; malformed vendor writes can drop the camera off USB. The camera may be attached to Windows; write that fact and firmware in `docs/decisions.md` after probing.

## Rules for issues

- Create task issues from `.github/ISSUE_TEMPLATE/port-task.md`.
- `Done when:` is one measurable line. `blocked-by: #N` lists hard dependencies; the next ready issue is the lowest-numbered unblocked issue.
- Close an issue only after the command evidence in its Done-when line is recorded in the issue/commit and gates pass.
