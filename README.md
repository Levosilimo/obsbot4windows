# OBSBot4Linux

Control OBSBOT webcams on Linux. `obsbot4linuxd` owns the cameras and serves protocol 2 on a
systemd user socket; `obsbot4linux` is its command line. The Dux (DankMaterialShell) bar
widget [obsbot4linux-dux](https://github.com/hellwand/obsbot4linux-dux) speaks the same
protocol. What a command sends is tested byte for byte against recorded frames, and the
evidence for every setting is cited in [docs/field-ledger.md](docs/field-ledger.md).

Version 1.0 replaces the 0.13 daemon, protocol and command line. Coming from 0.13, read
"Upgrading from 0.13" in the [CHANGELOG](CHANGELOG.md) first: the commands are new, and the
socket unit must be enabled.

## Supported cameras

| Model              | USB         | Support | Firmware tested |
| ------------------ | ----------- | ------- | --------------- |
| OBSBOT Tiny 2 Lite | `3564:fef9` | tested  | 6.2.8.1         |

`tested`: the maintainers test every setting and action of the model on a unit, and a release
candidate is published before that check is finished. `untested`: built from an owner's
recordings, not verified by the maintainers; the command line prints the level next to such a
device. Any other OBSBOT camera (USB vendor `3564`) is listed as `unsupported` and
receives nothing; `obsbot4linux devices --report` prints what an issue report needs.

Only what the camera itself offers and reports is there, and a request sends exactly what it
names: `do gimbal.move` moves the gimbal and leaves the tracking mode as it is. Everything set
is stored by the camera; the daemon keeps no file.

## Install

Download a package from the [releases](https://github.com/hellwand/obsbot4linux/releases)
(x86_64 and aarch64; `SHA256SUMS` lists the checksums), then install it, with `VER` set to the
release's version (for example `VER=1.0.0`):

```sh
sudo apt install ./obsbot4linux_${VER}_amd64.deb             # Debian, Ubuntu (arm64 too)
sudo dnf install ./obsbot4linux-$VER-1.x86_64.rpm            # Fedora, openSUSE: zypper install
sudo pacman -U obsbot4linux-$VER-1-x86_64.pkg.tar.zst        # Arch Linux, Arch Linux ARM (aarch64)
tar -xzf obsbot4linux-$VER-x86_64-linux.tar.gz               # tarball, see below
```

The Arch package of a release candidate is named without the "-" (`1.0.0rc.1`). The
deb, rpm and tarball binaries need glibc 2.34 or newer (Debian 12, Ubuntu 22.04, Fedora 35,
RHEL 9 or openSUSE Leap 15.6 and newer); the Arch package is built on current Arch.

The packages install `/usr/bin/obsbot4linux`, `/usr/bin/obsbot4linuxd`, the user units, bash
and zsh completions and the protocol schema `/usr/share/obsbot4linux/protocol-2.json`. They
enable nothing. Enable the socket once:

```sh
systemctl --user enable --now obsbot4linux.socket
```

The socket starts `obsbot4linux.service` (`obsbot4linuxd`, with `NoNewPrivileges=yes`) on the
first connection. No command starts a daemon itself: without the socket, every command exits 4
and prints the line above. After a package upgrade, restart the daemon:
`systemctl --user restart obsbot4linux.service`.

From the tarball, put both binaries on your `PATH`, copy `systemd/*` to
`~/.config/systemd/user/` and the completions where your shell reads them. The service runs
`/usr/bin/obsbot4linuxd`; for a binary elsewhere, `systemctl --user edit obsbot4linux.service`
and point it there (the empty `ExecStart=` clears the packaged one):

```ini
[Service]
ExecStart=
ExecStart=%h/.local/bin/obsbot4linuxd
```

Build from source (Rust 1.88 or newer):

```sh
cargo build --release --locked      # target/release/obsbot4linux and obsbot4linuxd
cd packaging/arch && makepkg -si    # Arch package of the committed HEAD
```

## Windows

OBSBot4Windows ports the protocol-2 daemon and command line to Windows 10/11 x64. Windows
support covers the **OBSBOT Tiny 2 Lite** (`3564:fef9`) only. The port talks to the camera
through the normal Windows UVC driver (`usbvideo.sys`) using Media Foundation with a
DirectShow fallback; it does not replace the camera driver, require WinUSB/Zadig, or stop
OBS, Teams or a browser from using the camera. Other OBSBOT cameras are listed as
`unsupported` and receive nothing.

### Requirements and download

- Windows 10 or 11, x64. The native Direct2D GUI and the CLI are a single-process native
  application with no WebView2 or other browser runtime dependency.
- Download the latest release from the
  [releases](https://github.com/Levosilimo/obsbot4windows/releases) page (or the `windows`
  workflow artifact of the build run):
  - `obsbot4windows-<version>-windows-x86_64-setup.exe` - per-user NSIS installer, no admin
    required. It installs `obsbot4windows-gui.exe`, `obsbot4windows.exe` and
    `obsbot4windowsd.exe` into `%LOCALAPPDATA%\Programs\OBSBot4Windows`, adds Start Menu
    entries and an uninstaller, and offers Start with Windows (silent updates preserve the
    existing autostart choice; uninstall removes it). The tray and Diagnostics screen can
    check for updates; the native updater downloads the signed installer to `%APPDATA%`, verifies
    its minisign signature and version binding against the bundled public key, then launches it
    silently and exits.
  - `obsbot4windows-<version>-windows-x86_64-setup.exe.sig` and `latest.json` - updater
    signature and manifest. Updates are verified with the minisign public key embedded in
    `crates/obsbot4windows-gui-core/src/updater.rs`; the signature binds the app version.
  - `obsbot4windows-<version>-windows-x86_64.zip` - portable package with
    `obsbot4windows-gui.exe`, `obsbot4windowsd.exe`, `obsbot4windows.exe`, `README.md`, `LICENSE`,
    `CHANGELOG.md` and its own `SHA256SUMS.txt`.
  - `SHA256SUMS.txt` - SHA-256 checksums for every release asset.
- The installer is unsigned unless the repository Authenticode secrets are configured;
  Windows SmartScreen may warn on first run and Smart App Control may block it. Check
  `SHA256SUMS.txt` before running any downloaded file.

To build and package from source (Rust 1.94 or newer with the MSVC toolchain, PowerShell and
NSIS on the packaging host):

```powershell
cargo build --release --locked --bins -p obsbot4windows -p obsbot4windows-gui-native -p obsbot4windows-updater-sign
$env:TAURI_SIGNING_PRIVATE_KEY = "C:\path\to\private-key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "<key password>"
.\scripts\package-desktop.ps1   # stages, signs, builds NSIS installer, writes .sig and latest.json
.\scripts\package-windows.ps1    # writes dist\obsbot4windows-<version>-windows-x86_64.zip
```

Optional Authenticode signing reads `WINDOWS_CERTIFICATE_PFX_BASE64` and
`WINDOWS_CERTIFICATE_PASSWORD`: `scripts\package-desktop.ps1` signs the release binaries
before bundling and the installer after, then creates the updater signature with the bundled
`obsbot4windows-updater-sign` tool (`--app-version`, trusted-comment version binding, base64
`.sig`) and verifies it against the embedded public key. Without the certificate variables the
binaries and installer stay unsigned; the updater signature is always required.

GitHub Actions `.github/workflows/windows.yml` uses a path classifier (docs-only pushes skip
the native verify and package jobs) and runs formatting, clippy, nextest workspace tests and
doctests in `verify`; `package` builds the native release binaries, ensures NSIS is installed,
runs `package-desktop.ps1` and `package-windows.ps1`, and uploads the installer, `.sig`,
`latest.json`, portable zip and `SHA256SUMS.txt` as an artifact. On a `v*.*.*` tag it verifies
the tag matches the Cargo version, checks the checksums and publishes those assets to the
GitHub release. Configure `TAURI_SIGNING_PRIVATE_KEY` and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` as repository secrets for a signed update build;
Authenticode signing additionally uses `WINDOWS_CERTIFICATE_PFX_BASE64` and
`WINDOWS_CERTIFICATE_PASSWORD`.

### Start the daemon and use the CLI

Extract the zip and run the daemon in a terminal. It owns the camera, serves protocol 2 on
the named pipe `\\.\pipe\obsbot4windows`, and stays in the foreground until stopped with
Ctrl+C or Ctrl+Break (closing the window also stops it):

```powershell
.\obsbot4windowsd.exe
```

Run the command line in another terminal. `OBSBOT4WINDOWS_PIPE` changes the pipe name for
both processes and must be set in each terminal before starting them:

```powershell
$env:OBSBOT4WINDOWS_PIPE = '\\.\pipe\my-obsbot4windows'
.\obsbot4windowsd.exe
# second terminal, with the same OBSBOT4WINDOWS_PIPE value:
.\obsbot4windows.exe devices
```

The command line takes the same arguments, values, JSON shapes and exit codes as the Linux
`obsbot4linux` command in [Use](#use):

```powershell
.\obsbot4windows.exe devices
.\obsbot4windows.exe status
.\obsbot4windows.exe describe gimbal.move
.\obsbot4windows.exe get tracking.mode zoom
.\obsbot4windows.exe set tracking.mode=upper_body
.\obsbot4windows.exe set exposure.mode=manual exposure.time=20000
.\obsbot4windows.exe do gimbal.move pan=20 tilt=-5
.\obsbot4windows.exe do preset.save slot=0 name=Desk
.\obsbot4windows.exe watch --live pose
```

`obsbot4windowsd.exe --fake fake-a,fake-b,unknown` (or `--fake tiny2lite` for the real Tiny 2 Lite model key) runs the daemon against fake devices for
protocol tests without a camera. Without `--fake` it enumerates connected Windows cameras.
The shared `obsbot4linuxd.exe` and `obsbot4linux.exe` binaries also build and serve the same
protocol on Windows when invoked from a source build.

### Native desktop GUI

The desktop shell is the native Direct2D/DirectWrite application `obsbot4windows-gui.exe`
(source package `obsbot4windows-gui-native`); the earlier Tauri/Svelte `app/` frontend has been
removed. It builds its sidebar and panels from the connected camera's `describe` response.
Every described setting and action is reachable in grouped panels: settings render as dense
rows with typed controls (on/off toggles, enum chips, number steppers with Apply, Clear for
nullable leaves, string fields, composite range/pose/point/box editors and read-only values)
and show units, constraints, requirements, pending readback and daemon-echo states. Actions
render with their described parameters (number/string/bool/enum and composite forms, required
markers and Clear), warning/destructive confirmation prompts, asleep/read-only/requirement
gating and error messages. **Devices**, **Description** and **Diagnostics** views inspect the
daemon and device; Diagnostics includes the current revision, pending/unread/error state, a
bounded recent-event trail that records each state revision with the leaves that changed,
update status/check/install controls, profile export/import and sanitized support-bundle export.
The preview and gimbal pad from the sections below are part of the shell. The native shell also
lives in the system tray with state-aware icon, tooltip and menu actions (Show, status,
Wake/Sleep, tracking mode, preset recall, Stop tracking, Start with Windows, Check for updates,
Install update when available, Quit), closes to the tray with a one-time notice, restores saved
window bounds with high-DPI work-area clamping, starts minimized with `--minimized` for the
current-user Run autostart entry, enforces single-instance focus, writes a bounded log under
`%APPDATA%\dev.levosilimo.obsbot4windows\logs\obsbot4windows-gui.log`, and exposes
Diagnostics with the version, log path/tail, sanitized device report copy, autostart toggle,
allow-listed README/limitations/releases links and the native updater. Tray Quit stops a live
preview and an owned embedded daemon. Build it from a Windows checkout with
`cargo run --release -p obsbot4windows-gui-native --bin obsbot4windows-gui` (add
`-- --fake fake-a` for the fake device, `--light` for the light palette, `--no-preview` to
disable preview or `--minimized` to start hidden in the tray); it attaches to the daemon pipe
or embeds the daemon when none is running.

### Desktop preview

The desktop app's **Live Preview** workspace starts a live Media Foundation stream only when
**Start preview** is pressed and stops it with **Stop preview**; a persistent right-side
preview dock keeps the same stream visible while you edit settings on other screens. The
`Format` dropdown offers `Auto` (best available, currently 1280×720 · 30 fps · NV12 on the
Tiny 2 Lite) and smart quality presets such as 4K · 30 fps, 1080p · 60/30 fps and 720p · 60/30 fps,
using the camera's native Media Foundation video formats. The panel shows device/source
presence, the negotiated format and frame rate, measured FPS, frame count, last-frame age,
first-frame time, dropped-for-UI-rate frames and errors; a stalled stream keeps the last frame
visible with a warning. **Snapshot** saves the current decoded frame as a
`snapshot-<epoch-ms>.png` in `%APPDATA%\dev.levosilimo.obsbot4windows\snapshots` and shows its
path, copy button and frame size. Preview does not open at launch, does not wake a sleeping
camera, lists `on_air.apps` and requires confirmation when another application is using the
camera, and stops when the window is minimized or hidden, the camera sleeps, or the app quits.
It reports host delivery health only, not click-to-photon latency.

### Desktop gimbal pad

The **Gimbal** panel and the compact Overview card provide an interactive pad with the live pan/tilt
marker plotted against the camera's described bounds. **Move** mode sends one `gimbal.move` when you
release after clicking or dragging, with an optional duration; **Center** returns to pan 0° / tilt 0°,
arrow keys nudge the target by 1°, 5° or 10° and Enter sends it. **Hold to jog** sends throttled
`gimbal.turn` commands while pressed and always sends `gimbal.stop` on release, Escape, window blur,
window hide or leaving the panel. Moves and turns while a tracking mode other than `static` is active
ask whether to move without stopping tracking or to stop tracking first, and a sleeping camera blocks
the pad with the daemon's reason. The raw parameter action cards remain available under **Advanced
parameter forms**.

### Known limitations

- **Hardware support is Tiny 2 Lite only.** The transport, standard controls, bus facts,
  camera lock and on-air detection were measured on the owned `3564:fef9` unit. A Windows
  hardware matrix on 2026-12-27 (firmware 6.2.5.3) verified controls, focus, framing,
  tracking, gimbal, presets, sleep/wake, restarts, hotplug, daemon concurrency and
  Media Foundation/OBS/Chrome capture; see `docs/decisions.md` and
  `crates/obsbot-windows/tests/fixtures/windows_matrix.txt`. The Microsoft Teams client
  was not driven in a signed-in meeting, and untested features remain unverified.
- **The camera must be attached to Windows.** Passing it through to WSL or another VM is not
  a supported Windows port path.
- **Unsigned installer by default.** Authenticode signing runs only when
  `WINDOWS_CERTIFICATE_PFX_BASE64` and `WINDOWS_CERTIFICATE_PASSWORD` are configured;
  SmartScreen may warn and Smart App Control may block an unsigned installer. Update
  signatures are minisign signatures over the installer and manifest, not Authenticode.
- **Installer and GUI hardware matrix.** The desktop settings, actions, gating, live pose,
  on-air, sleep/wake, tray, accessibility and live preview rows were measured on the owned
  Tiny 2 Lite after a USB replug and are recorded in `docs/decisions.md` and
  `docs/field-ledger.md`; the Windows releases `v1.6.0`, `v1.6.1`, `v1.6.2`, `v1.7.0` and `v1.7.1` are
  published from `windows.yml` and the live `v1.6.1 -> v1.6.2` updater round-trip was
  verified, while a clean Windows VM install/upgrade/autostart pass and an actual
  150%/200% Windows display-scaling session remain unverified.
- **Live preview opens the camera only on Start.** Preview uses Media Foundation, picks
  `Auto` 1280×720 · 30 fps · NV12 by default and lets you choose smart quality presets from
  the camera's native formats (including 4K · 30 fps and 1080p · 60 fps) in the `Format`
  dropdown, reports host delivery FPS and stalls rather than click-to-photon latency, asks for
  confirmation when the daemon reports another app using the camera, refuses while the
  camera is asleep (use Wake first), and stops on minimize, close-to-tray, quit, sleep or
  window hide. Snapshots are PNG files under `%APPDATA%\dev.levosilimo.obsbot4windows\snapshots`.
- **Gimbal pad uses described bounds.** The pad maps its rectangle to the `gimbal.move` pan/tilt ranges and turn speeds from `describe`; the camera's own gimbal turn starts moving only after its firmware latency (about 1–4 s to reach the first degree in the hold-to-jog measurement), and the fake daemon does not model continuous turn poses. Jog speed and nudge steps are UI controls; the daemon remains the authority for each command.

- **CLI is not added to PATH.** The installer places `obsbot4windows.exe` next to the GUI in
  `%LOCALAPPDATA%\OBSBot4Windows` without changing PATH; add that directory to PATH manually
  or use the portable zip. The standalone foreground daemon `obsbot4windowsd.exe` is in the
  portable zip; the GUI hosts the daemon while it runs.
- **Linux V4L2 tooling does not apply.** The udev rule, `obsbot4linux-v4l2map` helper and
  `v4l2-ctl` control mapping are Linux-only. Use the Windows daemon and CLI as the source of
  truth for settings.
- **Windows API quantization.** Standard UVC controls are mapped through Windows
  `IAMCameraControl`/`IAMVideoProcAmp`. Exposure is in integer log2-second steps rather than
  Linux's 100 us units: measured `exposure.time` writes of 33000 and 300 read back as 31300
  and 200, and `sleep.wake_zoom=2.0` reads back as 1.99 (integer percent encoding, 0.03 step).
- **OBS DirectShow naming.** On Windows OBS sees the camera through DirectShow as
  `USB Video Device` (with the current device path), while the daemon and PnP name is
  `OBSBOT Tiny 2 Lite StreamCamera`. A saved OBS scene with a stale device id fails until the
  camera is reselected; an active OBS capture still appears in `on_air` as `obs64.exe`.
- **Named-pipe IPC semantics.** Windows named pipes have no half-close; a client closing its
  write side closes the connection. `obsbot4windows.exe watch` exits on Ctrl+C or Ctrl+Break
  after finishing the current line.
- **Linux-only packaging and scripts** (`.deb`/`.rpm`/Arch packages, systemd units, shell
  completions, `scripts/check-model.sh`) are not part of the Windows installer or zip.

## Use

The command line is generic: it maps one to one onto protocol 2, so a camera's settings and
actions come from its description, not from commands of their own. Every command sends one
request and chains no other.

```sh
obsbot4linux devices                       # the cameras the daemon sees
obsbot4linux status                        # every setting of the camera, grouped
obsbot4linux describe                      # what the camera offers: settings, values, ranges, actions
obsbot4linux describe gimbal.move          # one setting or action
obsbot4linux get tracking.mode zoom        # some settings or groups
obsbot4linux set tracking.mode=upper_body  # one or more settings, written together
obsbot4linux set exposure.mode=manual exposure.time=20000
obsbot4linux do gimbal.move pan=20 tilt=-5 # an action with its parameters
obsbot4linux do preset.save slot=0 name=Desk
obsbot4linux watch --live pose             # the state as JSON lines, as it changes
```

- **Values:** bool `on|off|true|false`; enum by name (`upper_body`, also `upper-body`); number
  `1.5`; range `min,max`; pose `pan,tilt,zoom`; point `x,y`; string as given.
- **Devices:** with one usable camera, commands use it. Otherwise `--device` takes the full
  id, a serial suffix of at least four characters, the shortened id the output prints
  (`…0001`), or a model key.
- **Output:** human text by default; `--json` prints the protocol objects (errors as
  `{"error":{"code","message"}}`). `devices --report` prints the USB facts of every device
  for an issue report, without serial numbers.
- **Exit codes:** 0 ok; 1 internal error; 2 invalid input; 3 device not usable (asleep, busy,
  unplugged, unsupported, none); 4 daemon unreachable or of another version.
- **Moves while tracking:** `do gimbal.move` and `do gimbal.turn` send only the move. To stop
  the tracking first, run `obsbot4linux set tracking.mode=static` as its own step.
- **Destructive actions** need `confirm=true` (`do factory_reset confirm=true`); the command
  line does not ask.

Protocol 2 is described in [docs/protocol-2.md](docs/protocol-2.md); the evidence for every
setting of the Tiny 2 Lite is in [docs/field-ledger.md](docs/field-ledger.md).

## OBS and other V4L2 apps

On the Tiny 2 Lite, six settings also appear as controls of the camera's video device, so OBS
(Properties of a Video Capture Device), `v4l2-ctl` and other V4L2 apps can set them without the
daemon running:

| Control                    | Values                                                                  |
| -------------------------- | ----------------------------------------------------------------------- |
| `OBSBOT Tracking Mode`     | Static, Group, Normal, Upper body, Close-up, Headless, Lower body, Hand |
| `OBSBOT Field of View`     | Wide, Medium, Narrow                                                    |
| `OBSBOT HDR`               | Off, On                                                                 |
| `OBSBOT Exposure Metering` | Global, Face                                                            |
| `OBSBOT Mirror`            | Off, On                                                                 |
| `OBSBOT LED Brightness`    | Off, Low, Medium, High                                                  |

Find the camera's node with `v4l2-ctl --list-devices`; `/dev/video0` below is an example.

```sh
v4l2-ctl -d /dev/video0 -L                                  # lists them with their value names
v4l2-ctl -d /dev/video0 --set-ctrl=obsbot_led_brightness=2  # the name v4l2-ctl derives
```

The packages install a udev rule and a small helper (`/usr/lib/obsbot4linux/obsbot4linux-v4l2map`)
that map the controls into the kernel's `uvcvideo` driver whenever the camera is plugged in. The
rule is active by default; without it nothing else changes. To apply it to a camera that is
already plugged in, without re-plugging:

```sh
sudo udevadm trigger --action=add --subsystem-match=video4linux
```

Limits you should know about:

- **The controls do not read back reliably.** The kernel answers a read from a cache of the
  last value written through V4L2, and before the first write it shows a raw status number that
  is none of the menu entries. A change made by the daemon, the command line, the widget or the
  camera itself (gesture, power-on mode) does not show in V4L2 apps. The command line and the
  daemon's state are the source of truth.
- **OBS writes only when you change a value.** Measured with OBS from the distro package
  (the Flatpak was not tested): the six menus appear at the end of the source's properties, and
  adding the source, opening the dialog, restarting OBS and loading a scene write nothing to
  them. Pressing "Defaults" in the dialog resets only the dialog; it writes nothing, so the
  camera keeps its values and the dialog then disagrees with the camera. qv4l2 and guvcview do
  not write the six controls on start either.
- **Field of View is lost while the camera is asleep.** The camera ignores that command asleep,
  and V4L2 cannot tell, so the app then shows a value the camera did not take. Wake the camera
  first. The daemon refuses the same write asleep; the V4L2 path cannot.
- **Choosing Hand in OBSBOT Tracking Mode wakes a sleeping camera** (the daemon's `set` does
  the same).
- **Person tracking modes fall back to Static when nobody is in the picture;** V4L2 keeps
  showing the mode you chose. With a person in the picture, Normal, Upper body, Lower body and
  Headless track and frame as named; Close-up tracks but showed no tighter framing while
  `framing.auto_zoom` was off. Choosing a mode can also change `framing.part` and `framing.size`
  (the camera does that).
- **Only these six.** Everything else (presets, zones, gimbal moves, audio, sleep settings,
  `led.blink`) stays with the daemon and the command line; zoom, pan, tilt, exposure and white
  balance are standard V4L2 controls anyway.
- **The kernel will drop the interface eventually.** The ioctl that maps the controls
  (`UVCIOC_CTRL_MAP`) is deprecated: the kernel logs
  `uvcvideo: [Deprecated]: UVCIOC_CTRL_MAP ioctl will be eventually removed.` once each time the
  `uvcvideo` module is loaded. When it is gone, the helper does nothing and the cameras work as
  before, minus these controls; the daemon and command line are not affected.

## Firmware updates

[obsbot4linux-updater](https://github.com/hellwand/obsbot4linux-updater) is a separate,
unofficial tool that flashes an official OBSBOT firmware file onto the camera from Linux,
without OBSBOT Center. Use it at your own risk; it is tested only on the Tiny 2 Lite with
firmware 6.2.8.1. Stop `obsbot4linux.socket` and `obsbot4linux.service` before an update; from
obsbot4linux 1.3 on, the daemon lends the camera to the updater and this is no longer needed.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE). Code taken over from Tiny4Linux is
EUPL-1.2 and is distributed here under the GPL by the EUPL's compatibility clause
(Article 5); files with such code say so in their header.
