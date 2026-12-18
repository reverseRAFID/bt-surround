# BT Surround virtual audio driver

This folder contains a kernel-mode virtual audio driver that adds one playback device,
**"BT Surround Speakers"**, to Windows. Apps play into it; the BT Surround app captures it
(WASAPI loopback) and routes the audio to Bluetooth speakers. It replaces the need for Steam
Streaming Speakers or VB-Cable.

## Origin and license

The code is derived from the **SysVAD** sample in
[microsoft/Windows-driver-samples](https://github.com/microsoft/Windows-driver-samples/tree/main/audio/sysvad)
(`audio/sysvad`), Copyright (c) Microsoft Corporation, licensed under the
**Microsoft Public License (MS-PL)**. See [LICENSE-MS-PL.txt](LICENSE-MS-PL.txt).
Everything in this `driver/` folder is distributed under the MS-PL. The rest of the
repository is MIT.

`tools/import_sysvad.py` performs the import.

## Changes from the original sample

- `TabletAudioSample` renamed to `BtSurroundVad` (project, output `BtSurroundVad.sys`, version
  resource).
- Only the internal **speaker** render endpoint is installed. Headphone, HDMI and S/PDIF render
  endpoints and all capture endpoints (microphones) were removed from `minipairs.h`.
- Bluetooth HFP bypass and USB sideband support compiled out (`SYSVAD_BTH_BYPASS` and
  `SYSVAD_USB_SIDEBAND` no longer defined). The sideband type declarations in `common.h` and
  helpers in `EndpointsCommon/minwavert.h` are now always declared, because shared code
  references them. No sideband device is ever created.
- `adapter.cpp`: the capture install loop tolerates an empty (NULL placeholder) list.
- New INF `BtSurroundVad.inx`: own hardware ID `Root\BtSurroundVad`, service `BtSurroundVad`,
  one endpoint, no APOs or keyword detector, targets Windows 10 2004+ (`10.0...19041`).
- The keyword detector adapter, APO and package projects were not imported.

## Build

```
powershell -File driver\build.ps1            # needs nuget.exe, VS 2022 Build Tools + WDK component
```

## Install (development / test mode)

Windows only loads drivers signed by Microsoft. Until the driver goes through Microsoft
attestation signing (which needs an EV code-signing certificate), it can only be installed with
**test signing** enabled:

```
powershell -File driver\sign-test.ps1        # self-signed test certificate + catalog
# as administrator:
bcdedit /set testsigning on                  # Secure Boot must be off; then reboot
powershell -File driver\install-test.ps1
powershell -File driver\uninstall.ps1        # removes device, driver and test certificate
```
