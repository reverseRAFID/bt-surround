//! Reading and switching the Windows default playback device.
//!
//! Reading uses the documented Core Audio API (IMMDeviceEnumerator). Windows has no public API
//! for *changing* the default device, so this uses the long-standing undocumented
//! `IPolicyConfig` interface, the same one EarTrumpet and SoundSwitch use.
//!
//! All COM work runs on a short-lived worker thread with its own COM apartment, so it never
//! clashes with the GUI thread's COM state.

use anyhow::{anyhow, Result};
use std::ffi::c_void;
use windows::core::{Interface, GUID, HRESULT, IUnknown, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    eCommunications, eConsole, eMultimedia, eRender, ERole, IMMDeviceEnumerator, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
}

/// What was default before we switched, per role, so it can be put back exactly.
#[derive(Clone, Debug)]
pub struct Defaults {
    pub multimedia: Option<Endpoint>,
    pub communications: Option<Endpoint>,
}

fn on_com_thread<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    std::thread::spawn(move || unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        let r = f();
        if init.is_ok() {
            CoUninitialize();
        }
        r
    })
    .join()
    .map_err(|_| anyhow!("audio device thread panicked"))?
}

unsafe fn enumerator() -> Result<IMMDeviceEnumerator> {
    Ok(CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?)
}

unsafe fn describe(dev: &windows::Win32::Media::Audio::IMMDevice) -> Result<Endpoint> {
    let raw = dev.GetId()?;
    let id = raw.to_string()?;
    CoTaskMemFree(Some(raw.0 as *const c_void));
    let name = dev.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?.to_string();
    Ok(Endpoint { id, name })
}

/// Active playback devices, with the names Windows (and cpal) show.
pub fn outputs() -> Result<Vec<Endpoint>> {
    on_com_thread(|| unsafe {
        let col = enumerator()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        (0..col.GetCount()?).map(|i| describe(&col.Item(i)?)).collect()
    })
}

pub fn current_defaults() -> Result<Defaults> {
    on_com_thread(|| unsafe {
        let en = enumerator()?;
        let get = |role: ERole| en.GetDefaultAudioEndpoint(eRender, role).ok().and_then(|d| describe(&d).ok());
        Ok(Defaults { multimedia: get(eMultimedia), communications: get(eCommunications) })
    })
}

// ---- IPolicyConfig (undocumented) -------------------------------------------------------------

const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IID_IPOLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

/// Vtable layout: IUnknown (3), then GetMixFormat, GetDeviceFormat, ResetDeviceFormat,
/// SetDeviceFormat, GetProcessingPeriod, SetProcessingPeriod, GetShareMode, SetShareMode,
/// GetPropertyValue, SetPropertyValue (10), then SetDefaultEndpoint.
#[repr(C)]
struct IPolicyConfigVtbl {
    _iunknown: [usize; 3],
    _skipped: [usize; 10],
    set_default_endpoint: unsafe extern "system" fn(this: *mut c_void, id: PCWSTR, role: ERole) -> HRESULT,
}

unsafe fn set_default_roles(id: &str, roles: &[ERole]) -> Result<()> {
    let unk: IUnknown = CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)?;
    let mut raw: *mut c_void = std::ptr::null_mut();
    unk.query(&IID_IPOLICY_CONFIG, &mut raw).ok()?;
    let policy = IUnknown::from_raw(raw); // releases on drop
    let vtbl = &**(policy.as_raw() as *const *const IPolicyConfigVtbl);
    let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
    for &role in roles {
        (vtbl.set_default_endpoint)(policy.as_raw(), PCWSTR(wide.as_ptr()), role).ok()?;
    }
    Ok(())
}

/// Make `name` the default playback device for every role (like clicking it in the tray).
pub fn set_default_by_name(name: &str) -> Result<()> {
    let name = name.to_string();
    on_com_thread(move || unsafe {
        let col = enumerator()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..col.GetCount()? {
            let ep = describe(&col.Item(i)?)?;
            if ep.name == name {
                return set_default_roles(&ep.id, &[eConsole, eMultimedia, eCommunications]);
            }
        }
        Err(anyhow!("playback device \"{name}\" not found"))
    })
}

/// Put back what `current_defaults` recorded (devices that disappeared are skipped).
pub fn restore(d: &Defaults) -> Result<()> {
    let d = d.clone();
    on_com_thread(move || unsafe {
        if let Some(m) = &d.multimedia {
            set_default_roles(&m.id, &[eConsole, eMultimedia])?;
        }
        if let Some(c) = &d.communications {
            set_default_roles(&c.id, &[eCommunications])?;
        }
        Ok(())
    })
}
