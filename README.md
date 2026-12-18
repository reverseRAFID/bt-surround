# BT Surround

Use **two Bluetooth speakers as a left/right stereo pair on Windows**: something phone apps
like JBL Portable can do, but Windows can't.

- Map each Bluetooth speaker to **Left**, **Right** or **Mono**
- **Auto-calibration** with your PC's microphone: both speakers sound at the same moment
- Per-speaker **delay** and **volume**, with an **Identify** beep to tell them apart
- **Clock-drift correction** keeps the speakers in sync for hours
- **Automatic output switching**: Start makes the virtual device the Windows output; Stop (or
  closing the app) switches back to your normal speakers
- Single portable `.exe`, nothing to install

Works with any Bluetooth (or wired/USB/HDMI) speakers. Developed with two JBL Flip 6.

## Download

From [Releases](../../releases):

- **`bt-surround-setup-<version>.exe`**: installer with the app, Start-menu shortcut and (if Windows
  test mode is on) the BT Surround Speakers virtual driver. Windows asks once to confirm the
  driver because it is test-signed. Uninstall from *Settings → Apps*. The uninstaller removes the
  app, settings, virtual device, driver package, service and test certificate, puts the Windows
  output back, and offers to turn test mode off. (Windows itself keeps a hidden "not present"
  record of every audio device ever removed; that protected record is left as-is.)
- **`bt-surround-portable.zip`**: unzip anywhere (even a USB stick) and run `bt-surround.exe`.
  Settings are saved next to the exe. No driver; use Steam Streaming Speakers or VB-Cable.

### Enabling test mode (only for the virtual driver)

Until the driver is Microsoft-signed, Windows loads it only in test mode. As administrator run
`bcdedit /set testsigning on` and reboot (Secure Boot must be off). A "Test Mode" watermark
appears; `bcdedit /set testsigning off` reverts it.

## Setup

1. Pair and connect **both** speakers in Windows Bluetooth settings. Each must appear as its own
   output device. (If you joined them with the JBL app's stereo/PartyBoost mode, undo that first.)
2. Click the speaker icon in the Windows tray and select a **virtual sound device** as output:
   - **BT Surround Speakers**: our own virtual audio driver (see [driver/](driver/NOTICE.md)).
     The app selects it automatically. *For now it installs only in Windows test mode, until the
     driver is Microsoft-signed.*
   - **Steam Streaming Speakers** (installed with Steam): in the app choose
     `Speakers (Steam Streaming Speakers) [loopback of output]` as the source, **or**
   - **VB-Cable** (free, [vb-audio.com](https://vb-audio.com/Cable/)): select `CABLE Input` in the
     tray, choose `CABLE Output [recording device]` in the app.

   Keep the virtual device **unmuted**.
3. In the app: choose your two speakers, press **Start**, and use **Identify** to check left/right
   (**Swap** if needed).
4. Put the PC at your listening spot and press **Calibrate**. It plays a soft hiss and a chirp
   from each speaker, then sets the delays.

Don't select a Bluetooth speaker itself in the Windows tray. The app sends sound to them.

## How it works

```
apps ──► virtual sound device (selected in the Windows tray)
              │  capture (WASAPI)
              ▼
        BT Surround ── left channel ──► Speaker A (Bluetooth)
                    └─ right channel ─► Speaker B (Bluetooth)
```

Windows can't split one sound across separate Bluetooth speakers, so apps play into a virtual
device and BT Surround reads from it. Each speaker has its own queue held at
`delay + safety buffer` deep. Each Bluetooth speaker runs on its own clock, so a small
controller speeds up or slows down each speaker's playback (max ±0.5 %) to keep them aligned.

**Calibration** injects a chirp on the left channel and the same chirp exactly 1 s later on the
right. The microphone recording shows how far apart they really arrive; the difference from 1 s
is the latency gap between the speakers, measured over 3 rounds (median).

## Limitations

- Bluetooth adds ~150–300 ms of delay: great for music and video, not for competitive gaming.
- Windows uses one Bluetooth adapter; two speakers stream fine on most adapters, more may stutter.
- Bluetooth latency can shift slightly when speakers reconnect: recalibrate if sync drifts off.

## Roadmap

- 2.1 / 5.1 / 7.1 layouts (any output device can take a role)
- Start with Windows, tray icon, auto-reconnect
- ~~Own virtual audio device~~ done (test mode). Next: Microsoft attestation signing and a one-click installer
- 5.1 / 7.1 channel layout on the virtual device

## Build from source

Requires [Rust](https://rustup.rs) (stable, MSVC toolchain).

```
cargo build --release          # target\release\bt-surround.exe
cargo test
powershell -File tools\package.ps1          # dist\bt-surround-portable.zip
powershell -File tools\build-installer.ps1  # dist\bt-surround-setup-<version>.exe (needs Inno Setup + WDK)
powershell -File tools\check-leftovers.ps1  # audit a PC for anything BT Surround left behind
```

Command-line diagnostics:

```
bt-surround --list                                         # list audio devices
bt-surround --selftest "<virtual output>" "<speaker>"      # 8 s silent routing test
bt-surround --calibrate "<virtual output>" "<left>" "<right>"   # plays chirps! measure + verify
```

Set `BT_CAL_DEBUG=<folder>` to save calibration recordings; inspect them with
`python tools/analyze_cal.py <folder>`.

## License

[MIT](LICENSE)
