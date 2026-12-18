//! Installing and completely removing the BT Surround virtual audio driver.
//!
//! The driver drives a root-enumerated device (`Root\BtSurroundVad`), so installing means
//! creating that device node and pointing it at our INF, and removing means deleting every
//! trace: device nodes (including Windows' ghost audio-endpoint nodes), the driver-store
//! package, the service entry, the audio endpoint registry records and any test certificate.
//! Everything here needs administrator rights.

use anyhow::{bail, Context, Result};
use std::path::Path;
use std::process::Command;
use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DiUninstallDevice, SetupDiCallClassInstaller, SetupDiCreateDeviceInfoList, SetupDiCreateDeviceInfoW,
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDeviceRegistryPropertyW,
    SetupDiGetINFClassW, SetupDiSetDeviceRegistryPropertyW, SetupUninstallOEMInfW, UpdateDriverForPlugAndPlayDevicesW,
    DICD_GENERATE_ID, DIF_REGISTERDEVICE, DIF_REMOVE, DIGCF_ALLCLASSES, DIGCF_PRESENT, HDEVINFO,
    INSTALLFLAG_FORCE, SETUP_DI_REGISTRY_PROPERTY, SPDRP_DEVICEDESC, SPDRP_FRIENDLYNAME, SPDRP_HARDWAREID,
    SP_DEVINFO_DATA, SUOI_FORCEDELETE,
};
use windows::core::BOOL;
use windows::Win32::Foundation::HWND;

pub const HWID: &str = "Root\\BtSurroundVad";
const NAME_MARK: &str = "BT Surround";
const SERVICE: &str = "BtSurroundVad";
const TEST_CERT: &str = "BT Surround Test Signing";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

struct DevInfoSet(HDEVINFO);
impl Drop for DevInfoSet {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

fn reg_prop(set: HDEVINFO, dev: &SP_DEVINFO_DATA, prop: SETUP_DI_REGISTRY_PROPERTY) -> Option<String> {
    let mut buf = vec![0u8; 4096];
    let mut needed = 0u32;
    unsafe { SetupDiGetDeviceRegistryPropertyW(set, dev, prop, None, Some(&mut buf), Some(&mut needed)).ok()? };
    let n = (needed as usize).min(buf.len()) / 2;
    let u: Vec<u16> = buf[..n * 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(String::from_utf16_lossy(&u).trim_end_matches('\0').replace('\0', "\n"))
}

/// Calls `f(set, dev, hardware_ids, name)` for every device node (optionally present ones only).
fn for_each_device(present_only: bool, mut f: impl FnMut(HDEVINFO, &SP_DEVINFO_DATA, &str, &str)) -> Result<()> {
    let flags = if present_only { DIGCF_ALLCLASSES | DIGCF_PRESENT } else { DIGCF_ALLCLASSES };
    let set = DevInfoSet(unsafe { SetupDiGetClassDevsW(None, PCWSTR::null(), None, flags)? });
    for i in 0.. {
        let mut dev = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        if unsafe { SetupDiEnumDeviceInfo(set.0, i, &mut dev) }.is_err() {
            break;
        }
        let hw = reg_prop(set.0, &dev, SPDRP_HARDWAREID).unwrap_or_default();
        let name = reg_prop(set.0, &dev, SPDRP_FRIENDLYNAME)
            .or_else(|| reg_prop(set.0, &dev, SPDRP_DEVICEDESC))
            .unwrap_or_default();
        f(set.0, &dev, &hw, &name);
    }
    Ok(())
}

fn is_our_hwid(hw: &str) -> bool {
    hw.lines().any(|h| h.eq_ignore_ascii_case(HWID))
}

pub fn is_admin() -> bool {
    // `net session` only succeeds in an elevated process.
    Command::new("net").arg("session").output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn test_signing_enabled() -> bool {
    Command::new("reg")
        .args(["query", r"HKLM\SYSTEM\CurrentControlSet\Control", "/v", "SystemStartOptions"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_uppercase().contains("TESTSIGNING"))
        .unwrap_or(false)
}

/// Create the device node (if needed) and install our driver on it.
pub fn install(inf: &Path) -> Result<()> {
    if !is_admin() {
        bail!("installing the driver needs administrator rights");
    }
    if !test_signing_enabled() {
        bail!("Windows test mode is off; the test-signed driver can't load (bcdedit /set testsigning on, then reboot)");
    }
    let inf = std::fs::canonicalize(inf).with_context(|| format!("INF not found: {}", inf.display()))?;
    let inf_str = inf.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let inf_w = wide(&inf_str);
    let hwid_w = wide(HWID);

    let mut exists = false;
    for_each_device(true, |_, _, hw, _| exists |= is_our_hwid(hw))?;

    let mut created: Option<(DevInfoSet, SP_DEVINFO_DATA)> = None;
    if !exists {
        unsafe {
            let mut class_guid = GUID::zeroed();
            let mut class_name = [0u16; 256];
            SetupDiGetINFClassW(PCWSTR(inf_w.as_ptr()), &mut class_guid, &mut class_name, None)
                .context("reading the INF class")?;
            let set = DevInfoSet(SetupDiCreateDeviceInfoList(Some(&class_guid), None)?);
            let mut dev =
                SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            SetupDiCreateDeviceInfoW(
                set.0,
                PCWSTR(class_name.as_ptr()),
                &class_guid,
                PCWSTR::null(),
                None,
                DICD_GENERATE_ID,
                Some(&mut dev),
            )
            .context("creating the device")?;
            let multi: Vec<u8> =
                HWID.encode_utf16().chain([0, 0]).flat_map(|c| c.to_le_bytes()).collect();
            SetupDiSetDeviceRegistryPropertyW(set.0, &mut dev, SPDRP_HARDWAREID, Some(&multi))?;
            SetupDiCallClassInstaller(DIF_REGISTERDEVICE, set.0, Some(&dev)).context("registering the device")?;
            created = Some((set, dev));
        }
    }

    let mut reboot = BOOL(0);
    let result = unsafe {
        UpdateDriverForPlugAndPlayDevicesW(
            None,
            PCWSTR(hwid_w.as_ptr()),
            PCWSTR(inf_w.as_ptr()),
            INSTALLFLAG_FORCE,
            Some(&mut reboot),
        )
    };
    if let Err(e) = result {
        // Don't leave a driverless device node behind.
        if let Some((set, dev)) = &created {
            unsafe {
                let _ = SetupDiCallClassInstaller(DIF_REMOVE, set.0, Some(dev));
            }
        }
        return Err(e).context("installing the driver (did you allow the driver prompt?)");
    }
    if reboot.as_bool() {
        println!("Windows asks for a reboot to finish the driver install.");
    }
    Ok(())
}

/// Remove every trace of the driver. Returns a log of what was done; keeps going on errors.
pub fn uninstall() -> Result<Vec<String>> {
    if !is_admin() {
        bail!("removing the driver needs administrator rights");
    }
    let mut log = Vec::new();

    // 1. Don't leave Windows playing into a device that is about to disappear.
    if let Ok(d) = crate::winaudio::current_defaults() {
        let on_ours = [&d.multimedia, &d.communications]
            .iter()
            .any(|e| e.as_ref().is_some_and(|e| e.name.contains(NAME_MARK)));
        if on_ours {
            if let Some(other) =
                crate::winaudio::outputs().unwrap_or_default().into_iter().find(|e| !e.name.contains(NAME_MARK))
            {
                match crate::winaudio::set_default_by_name(&other.name) {
                    Ok(()) => log.push(format!("default output -> {}", other.name)),
                    Err(e) => log.push(format!("couldn't change default output: {e:#}")),
                }
            }
        }
    }

    // 2. Device nodes: ours, plus the audio endpoint nodes Windows created for it
    //    (including non-present "ghost" nodes).
    let mut removed = 0;
    for_each_device(false, |set, dev, hw, name| {
        if is_our_hwid(hw) || name.contains(&format!("({NAME_MARK})")) || name == NAME_MARK {
            let ok = unsafe { DiUninstallDevice(HWND::default(), set, dev, 0, None) }.is_ok();
            log.push(format!("{} device: {name}", if ok { "removed" } else { "FAILED to remove" }));
            removed += ok as u32;
        }
    })?;
    if removed == 0 {
        log.push("no devices to remove".into());
    }

    // 3. Driver store packages (oemNN.inf that install our hardware ID).
    let inf_dir = Path::new(&std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("INF");
    for entry in std::fs::read_dir(&inf_dir).into_iter().flatten().flatten() {
        let file = entry.file_name().to_string_lossy().to_string();
        let lower = file.to_lowercase();
        if !(lower.starts_with("oem") && lower.ends_with(".inf")) {
            continue;
        }
        let bytes = std::fs::read(entry.path()).unwrap_or_default();
        let text = if bytes.starts_with(&[0xFF, 0xFE]) {
            String::from_utf16_lossy(&bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
        } else {
            String::from_utf8_lossy(&bytes).to_string()
        };
        if text.to_lowercase().contains(&HWID.to_lowercase()) {
            let w = wide(&file);
            let ok = unsafe { SetupUninstallOEMInfW(PCWSTR(w.as_ptr()), SUOI_FORCEDELETE, None) }.as_bool();
            log.push(format!("{} driver package {file}", if ok { "deleted" } else { "FAILED to delete" }));
        }
    }

    // 4. Service entry (normally gone with the package; make sure).
    let exists = Command::new("sc.exe").args(["query", SERVICE]).output().map(|o| o.status.success()).unwrap_or(false);
    if exists {
        let ok = Command::new("sc.exe").args(["delete", SERVICE]).output().map(|o| o.status.success()).unwrap_or(false);
        log.push(format!("{} service {SERVICE}", if ok { "deleted" } else { "FAILED to delete" }));
    }

    // 5. Audio endpoint records Windows keeps for removed devices.
    for flow in ["Render", "Capture"] {
        let root = format!(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\{flow}");
        let out = Command::new("reg").args(["query", &root, "/s", "/f", NAME_MARK, "/d"]).output();
        let text = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        let mut keys: Vec<String> = text
            .lines()
            .filter(|l| l.starts_with("HKEY_"))
            .filter_map(|l| l.strip_suffix(r"\Properties").map(str::to_string))
            .collect();
        keys.dedup();
        for k in keys {
            let ok = Command::new("reg").args(["delete", &k, "/f"]).output().map(|o| o.status.success()).unwrap_or(false);
            let id = k.rsplit('\\').next().unwrap_or(&k);
            if ok {
                log.push(format!("deleted endpoint record {id}"));
            } else {
                // Owned by SYSTEM / the Windows audio service; Windows keeps a "not present"
                // record for every audio device ever removed. Left alone on purpose.
                log.push(format!("kept Windows' own not-present endpoint record {id} (protected system key)"));
            }
        }
    }

    // 6. Test certificate in the machine stores (from development installs).
    for store in ["Root", "TrustedPublisher"] {
        let out = Command::new("certutil").args(["-delstore", store, TEST_CERT]).output();
        if let Ok(o) = out {
            let s = String::from_utf8_lossy(&o.stdout);
            if o.status.success() && s.contains("Deleting") {
                log.push(format!("removed test certificate from {store}"));
            }
        }
    }
    Ok(log)
}
