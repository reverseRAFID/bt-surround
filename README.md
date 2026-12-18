<div align="center">

# 🔊 BT Surround

**Turn two Bluetooth speakers into a real stereo pair on Windows.**

Phones can pair two speakers as left and right. Windows can't. BT Surround fixes that.

[![Latest release](https://img.shields.io/github/v/release/reverseRAFID/bt-surround?label=download)](https://github.com/reverseRAFID/bt-surround/releases/latest)
[![CI](https://github.com/reverseRAFID/bt-surround/actions/workflows/ci.yml/badge.svg)](https://github.com/reverseRAFID/bt-surround/actions/workflows/ci.yml)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

[Quick start](#-quick-start) · [How to use](#-how-to-use) · [Troubleshooting](#-troubleshooting) · [Uninstall](#-uninstall) · [Build from source](#-build-from-source)

</div>

---

## ✨ Features

| | |
|---|---|
| 🎧 **Left / right mapping** | Give each Bluetooth speaker a role: Left, Right or Mono |
| 🎯 **Auto-calibration** | Your PC's microphone measures each speaker so both play at exactly the same moment |
| ⏱️ **Stays in sync** | Clock-drift correction keeps the speakers aligned for hours |
| 🔀 **Automatic output switching** | Press Start and Windows plays through BT Surround; press Stop and your normal speakers come back |
| 🎚️ **Fine-tuning** | Per-speaker volume and delay, an Identify beep and a one-click left/right swap |
| 🔈 **Own virtual speaker** | Optional "BT Surround Speakers" driver, so no Steam or VB-Cable is needed |

Works with any Bluetooth speakers (developed with two **JBL Flip 6**), and with wired, USB or
HDMI outputs too.

---

## 🚀 Quick start

### 1. Download

Get the latest version from the **[Releases page](https://github.com/reverseRAFID/bt-surround/releases/latest)**:

| File | Choose it if… |
|---|---|
| **`bt-surround-setup-x.y.z.exe`** | You want a normal install with a Start-menu shortcut and a clean uninstaller. Includes the virtual speaker driver (see [the note on test mode](#about-the-virtual-speaker-driver)). |
| **`bt-surround-portable.zip`** | You don't want to install anything. Unzip anywhere (even a USB stick) and run `bt-surround.exe`. Uses Steam Streaming Speakers or VB-Cable. |

### 2. Connect your speakers

Pair **both** speakers in *Windows Settings → Bluetooth & devices*. Each one must show up as its
own playback device.

> **JBL users:** if you joined the speakers with the JBL Portable app's stereo / PartyBoost
> mode, turn that off first. Windows needs to see two separate speakers.

### 3. Run BT Surround

1. Open **BT Surround**.
2. Under **Speakers**, pick your two speakers.
3. Press **▶ Start** and play some music. 🎶

That's it. With the virtual speaker driver installed, the app picks the right audio source and
switches Windows' output for you.

---

## 📖 How to use

### The main window

1. **Audio source:** where the app takes the sound from. With the driver installed this is
   *Speakers (BT Surround)* and is selected automatically. Otherwise see
   [no driver](#using-it-without-the-driver).
2. **Speakers:** choose a device and a role (Left / Right / Mono) for each speaker.
   - **🔊 Identify** plays a short beep on that speaker, so you know which is which.
   - **⇄ Swap left/right** if they're the wrong way round.
   - **Volume** and **Delay** let you fine-tune each speaker by hand.
3. **Auto-calibrate sync:** see below.

### Calibrating (recommended)

Two Bluetooth speakers rarely have the same delay, and even a few milliseconds blur the stereo
image. Calibration fixes it:

1. Put your PC (its microphone) at your listening spot, between the speakers.
2. Press **▶ Start**, then **🎯 Calibrate**, and keep the room quiet for about 10 seconds.
3. You'll hear a soft hiss and a chirp from each speaker. The app then sets the delays.
4. Press **Calibrate** again to check. It should report about 0 ms.

Recalibrate if you move the speakers or they reconnect.

### Automatic output switching

With *"Switch Windows output automatically"* on (the default):

- **Start** makes BT Surround the Windows output, so all apps play through your speakers.
- **Stop**, or closing the app, switches back to whatever you used before. You can also pick a
  fixed device under *"Back to"*.

### Using it without the driver

No driver? Any *virtual* sound device works as the source:

| Virtual device | Select in the Windows tray | Select as source in BT Surround |
|---|---|---|
| **Steam Streaming Speakers** (comes with Steam) | *Speakers (Steam Streaming Speakers)* | `Speakers (Steam Streaming Speakers) [loopback of output]` |
| **VB-Cable** (free, [vb-audio.com](https://vb-audio.com/Cable/)) | *CABLE Input* | `CABLE Output [recording device]` |

Keep the virtual device **unmuted**, and never select a Bluetooth speaker itself in the tray.
BT Surround sends the sound to them.

---

## 🛠️ Troubleshooting

<details>
<summary><b>I only see one speaker in the list</b></summary>

Both speakers must be connected to Windows at the same time. Check *Settings → Bluetooth &
devices*, turn off any speaker-to-speaker pairing mode (JBL PartyBoost / stereo), then press
**⟳ Rescan devices**.
</details>

<details>
<summary><b>Crackling, stutter or "underruns" keep increasing</b></summary>

Open **Advanced** and raise the **safety buffer** (e.g. 80 to 120 ms). Some Bluetooth adapters
struggle with two speakers at once. Moving the PC closer to the speakers, or using a better
Bluetooth adapter, helps.
</details>

<details>
<summary><b>Calibration says a speaker was too quiet</b></summary>

Turn the speaker volume up, point the speakers toward the PC, move the microphone closer, and
keep the room quiet. If your laptop mic has noise suppression turned on in Windows, try lowering
it or raising the mic level.
</details>

<details>
<summary><b>No sound after I closed the app</b></summary>

If the app was force-closed it can't switch Windows back. Click the speaker icon in the tray
and pick your normal speakers, or just start BT Surround again.
</details>

<details>
<summary><b>The sound is a bit behind the video</b></summary>

Bluetooth itself adds about 150 to 300 ms of delay. BT Surround is great for music and videos,
but not for competitive gaming. Many video players let you add an audio delay offset.
</details>

<details>
<summary><b>The installer skipped the driver</b></summary>

The driver only installs when Windows test mode is on. See below.
</details>

### About the virtual speaker driver

The *BT Surround Speakers* driver isn't signed by Microsoft yet. That takes a paid
certificate, and it's on the roadmap. Until then, Windows only loads it in **test mode**:

1. Open a terminal **as administrator** and run `bcdedit /set testsigning on`.
   (Secure Boot must be off in your BIOS.)
2. Reboot. A small "Test Mode" watermark appears in the corner. That's normal.
3. Run the installer. When Windows asks whether to install the driver, choose **Install**.

To leave test mode later, run `bcdedit /set testsigning off` and reboot. If you'd rather not
use test mode, skip the driver and [use Steam or VB-Cable](#using-it-without-the-driver).

---

## 🗑️ Uninstall

Go to *Settings → Apps → BT Surround → Uninstall*. The uninstaller removes:

- the app, its shortcuts and your settings,
- the virtual speaker device, its driver and its service,
- any BT Surround test certificate,

and it switches Windows back to your normal speakers. Finally it asks whether to turn test mode
off.

<sub>Windows itself keeps a hidden, protected "not present" record of every audio device ever
removed. That record is left as-is, and Windows cleans it up on its own.</sub>

The portable version leaves nothing behind. Just delete its folder.

---

## ⚙️ How it works

```
 your apps ──► BT Surround Speakers (virtual)  ──capture──►  BT Surround app
                                                               ├─ left  ──► 🔊 Speaker A
                                                               └─ right ──► 🔊 Speaker B
```

Windows can't split one sound across two Bluetooth speakers. So apps play into a virtual
speaker, and BT Surround captures that audio, splits the channels and plays each one on its
own Bluetooth speaker.

<details>
<summary><b>Technical details</b></summary>

- **Audio path:** WASAPI loopback capture of the virtual device, then a per-speaker queue held at
  *delay + safety buffer*, then a variable-rate Hermite resampler, then WASAPI output.
- **Sync:** each Bluetooth speaker runs on its own clock. A controller adjusts each speaker's
  playback rate by up to ±0.5 % to keep its queue on target, so the speakers don't drift apart.
- **Calibration:** a chirp is injected on the left channel and the same chirp exactly 1 s later on
  the right. Cross-correlating the microphone recording shows how far apart they really arrive.
  The deviation from 1 s is the latency difference (median of 3 rounds).
- **Output switching:** Core Audio reads the current default device; the undocumented
  `IPolicyConfig` interface (also used by EarTrumpet and SoundSwitch) changes it.
- **Driver:** a trimmed-down version of Microsoft's SysVAD sample with a single render
  endpoint. See [driver/NOTICE.md](driver/NOTICE.md).
</details>

---

## 🗺️ Roadmap

- [x] Stereo over two Bluetooth speakers, with auto-calibration
- [x] Own virtual speaker driver (test mode)
- [x] Installer and clean uninstaller
- [ ] Start with Windows, tray icon, auto-reconnect
- [ ] 2.1 / 5.1 / 7.1 layouts (any output can take a role)
- [ ] Microsoft-signed driver, so test mode isn't needed

---

## 🧑‍💻 Build from source

**You need:** [Rust](https://rustup.rs) (stable, MSVC). For the driver and installer you also
need Visual Studio 2022 Build Tools with the *Windows Driver Kit Build Tools* and
*Spectre-mitigated libraries* components, plus [Inno Setup](https://jrsoftware.org/isinfo.php).

```powershell
cargo build --release                       # the app -> target\release\bt-surround.exe
cargo test
powershell -File tools\package.ps1          # portable zip -> dist\
powershell -File driver\build.ps1           # virtual speaker driver -> driver\out\
powershell -File tools\build-installer.ps1  # installer -> dist\bt-surround-setup-<version>.exe
```

<details>
<summary><b>Command-line tools</b></summary>

| Command | What it does |
|---|---|
| `bt-surround --list` | List audio devices |
| `bt-surround --default-output ["<name>"]` | Show or set the Windows default output |
| `bt-surround --selftest "<virtual output>" "<speaker>"` | 8-second silent routing test |
| `bt-surround --calibrate "<virtual output>" "<left>" "<right>"` | Calibration from the terminal (**plays chirps**) |
| `bt-surround --install-driver "<inf>"` / `--uninstall-driver` | Driver setup, used by the installer (admin) |
| `powershell -File tools\check-leftovers.ps1` | Check a PC for anything BT Surround left behind |

Set `BT_CAL_DEBUG=<folder>` to save calibration recordings, and inspect them with
`python tools/analyze_cal.py <folder>`.
</details>

Issues and pull requests are welcome.

---

## 📄 License

- App: [MIT](LICENSE)
- Driver (`driver/`): derived from Microsoft's SysVAD sample, [MS-PL](driver/LICENSE-MS-PL.txt)

<sub>BT Surround is an independent open-source project, not affiliated with or endorsed by JBL,
Harman, Valve or VB-Audio. Product names are trademarks of their respective owners.</sub>
