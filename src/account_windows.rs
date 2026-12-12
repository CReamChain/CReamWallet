use std::{mem::size_of, os::windows::ffi::OsStringExt, path::PathBuf, ptr};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{ERROR_CANCELLED, HWND, LPARAM, LRESULT, WPARAM},
    Security::Credentials::{
        CredUIPromptForCredentialsW, CREDUI_FLAGS_ALWAYS_SHOW_UI, CREDUI_FLAGS_DO_NOT_PERSIST,
        CREDUI_FLAGS_GENERIC_CREDENTIALS, CREDUI_FLAGS_KEEP_USERNAME, CREDUI_INFOW,
    },
    System::RemoteDesktop::{
        WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    },
    UI::{
        Controls::Dialogs::{
            CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER,
            OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_NODEREFERENCELINKS, OFN_PATHMUSTEXIST,
            OPENFILENAMEW,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            WM_NCDESTROY, WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, WTS_SESSION_LOGOFF,
            WTS_SESSION_UNLOCK,
        },
    },
};
use zeroize::Zeroizing;

use crate::account::Password;

pub fn hwnd(window: &slint::Window) -> Result<HWND, String> {
    match window
        .window_handle()
        .window_handle()
        .map(|handle| handle.as_raw())
    {
        Ok(RawWindowHandle::Win32(handle)) => Ok(handle.hwnd.get() as HWND),
        _ => Err("The native Wallet window is unavailable.".into()),
    }
}

pub struct SessionWatch {
    hwnd: HWND,
    callback: Box<Box<dyn Fn(bool)>>,
}

impl SessionWatch {
    pub fn new(hwnd: HWND, on_session_change: impl Fn(bool) + 'static) -> Result<Self, String> {
        let watch = Self {
            hwnd,
            callback: Box::new(Box::new(on_session_change)),
        };
        let id = watch.id();
        // The boxed callback stays at a stable address until the subclass is removed.
        unsafe {
            if SetWindowSubclass(hwnd, Some(session_event), id, id) == 0 {
                return Err("Could not attach the Windows session monitor.".into());
            }
            if WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) == 0 {
                RemoveWindowSubclass(hwnd, Some(session_event), id);
                return Err("Could not subscribe to Windows session locking.".into());
            }
        }
        Ok(watch)
    }

    fn id(&self) -> usize {
        std::ptr::from_ref(&*self.callback) as usize
    }
}

impl Drop for SessionWatch {
    fn drop(&mut self) {
        unsafe {
            WTSUnRegisterSessionNotification(self.hwnd);
            RemoveWindowSubclass(self.hwnd, Some(session_event), self.id());
        }
    }
}

unsafe extern "system" fn session_event(
    hwnd: HWND,
    message: u32,
    event: WPARAM,
    data: LPARAM,
    id: usize,
    callback: usize,
) -> LRESULT {
    if message == WM_WTSSESSION_CHANGE
        && matches!(
            event as u32,
            WTS_SESSION_LOCK | WTS_SESSION_LOGOFF | WTS_SESSION_UNLOCK
        )
    {
        unsafe { (&*(callback as *const Box<dyn Fn(bool)>))(event as u32 == WTS_SESSION_UNLOCK) };
    }
    if message == WM_NCDESTROY {
        unsafe {
            WTSUnRegisterSessionNotification(hwnd);
            RemoveWindowSubclass(hwnd, Some(session_event), id);
        }
    }
    unsafe { DefSubclassProc(hwnd, message, event, data) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn choose_backup(owner: HWND, save: bool) -> Result<Option<PathBuf>, String> {
    let mut path = [0u16; 32768];
    let filter = wide("CReamWallet backup (*.cwbackup)\0*.cwbackup\0All files\0*.*\0");
    let extension = wide("cwbackup");
    let title = wide(if save {
        "Export account backup"
    } else {
        "Choose an account backup"
    });
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        lpstrTitle: title.as_ptr(),
        lpstrDefExt: extension.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_NODEREFERENCELINKS
            | OFN_PATHMUSTEXIST
            | if save { 0 } else { OFN_FILEMUSTEXIST },
        ..Default::default()
    };
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if ok != 0 {
        let len = path
            .iter()
            .position(|&code| code == 0)
            .unwrap_or(path.len());
        return Ok(Some(std::ffi::OsString::from_wide(&path[..len]).into()));
    }
    let error = unsafe { CommDlgExtendedError() };
    if error == 0 {
        Ok(None)
    } else {
        Err(format!("Could not open the backup file dialog ({error})."))
    }
}

pub fn backup_password(owner: HWND, prompt: &str) -> Result<Option<Password>, String> {
    let mut user = [0u16; 64];
    for (slot, code) in user.iter_mut().zip("CReamWallet backup".encode_utf16()) {
        *slot = code;
    }
    let mut password = Zeroizing::new([0u16; 512]);
    let caption = wide("CReamWallet backup password");
    let prompt = wide(prompt);
    let target = wide("CReamWallet portable backup v1");
    let info = CREDUI_INFOW {
        cbSize: size_of::<CREDUI_INFOW>() as u32,
        hwndParent: owner,
        pszMessageText: prompt.as_ptr(),
        pszCaptionText: caption.as_ptr(),
        hbmBanner: ptr::null_mut(),
    };
    let status = unsafe {
        CredUIPromptForCredentialsW(
            &info,
            target.as_ptr(),
            ptr::null(),
            0,
            user.as_mut_ptr(),
            user.len() as u32,
            password.as_mut_ptr(),
            password.len() as u32,
            ptr::null_mut(),
            CREDUI_FLAGS_ALWAYS_SHOW_UI
                | CREDUI_FLAGS_DO_NOT_PERSIST
                | CREDUI_FLAGS_GENERIC_CREDENTIALS
                | CREDUI_FLAGS_KEEP_USERNAME,
        )
    };
    match status {
        ERROR_CANCELLED => Ok(None),
        0 => {
            let len = password
                .iter()
                .position(|&code| code == 0)
                .ok_or("Invalid backup password.")?;
            let mut utf8 = Zeroizing::new(Vec::with_capacity(len * 3));
            let mut buffer = Zeroizing::new([0u8; 4]);
            for scalar in char::decode_utf16(password[..len].iter().copied()) {
                utf8.extend_from_slice(
                    scalar
                        .map_err(|_| "Invalid backup password encoding.")?
                        .encode_utf8(buffer.as_mut())
                        .as_bytes(),
                );
            }
            Ok(Some(utf8))
        }
        _ => Err(format!(
            "Could not open the backup password dialog ({status})."
        )),
    }
}
