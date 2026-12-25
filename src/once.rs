//! Only one Velora can be open: two of them would write over each other's chats. The one that is open holds a file
//! locked; your system lets go of it when Velora ends, however it ends.

use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::space::data_dir;

/// As long as this lives, no other Velora opens.
pub struct Only(#[allow(dead_code)] Option<File>);

fn take(folder: &Path) -> Option<Only> {
    let Ok(file) = File::options().create(true).write(true).truncate(false).open(folder.join("open.lock")) else { return Some(Only(None)) };
    match file.try_lock() {
        Ok(()) => Some(Only(Some(file))),
        Err(TryLockError::WouldBlock) => None,
        // (A folder where nothing can be locked must not keep you out.)
        Err(TryLockError::Error(_)) => Some(Only(None)),
    }
}

/// None: a Velora is open already. It comes to the front.
pub fn only() -> Option<Only> {
    let number = data_dir().join("open.txt");
    let only = take(&data_dir());
    if only.is_some() {
        let _ = std::fs::write(number, std::process::id().to_string());
    } else if let Some(id) = std::fs::read_to_string(number).ok().and_then(|id| id.trim().parse().ok()) {
        show(id);
    }
    only
}

/// The same for an update, which waits until the open one is closed.
pub fn wait(most: Duration) -> Option<Only> {
    let start = Instant::now();
    loop {
        if let Some(only) = take(&data_dir()) {
            return Some(only);
        }
        if start.elapsed() > most {
            return None;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(windows)]
fn show(id: u32) {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use windows_sys::core::BOOL;

    unsafe extern "system" fn theirs(window: HWND, id: LPARAM) -> BOOL {
        let mut owner = 0;
        // SAFETY: Windows gives a valid window, and `owner` lives until the call is over.
        unsafe {
            GetWindowThreadProcessId(window, &mut owner);
            if owner as LPARAM == id && IsWindowVisible(window) != 0 {
                if IsIconic(window) != 0 {
                    ShowWindow(window, SW_RESTORE);
                }
                SetForegroundWindow(window);
                return 0;
            }
        }
        1
    }
    // SAFETY: the function above fits, and the number is only compared.
    unsafe { EnumWindows(Some(theirs), id as LPARAM) };
}

#[cfg(not(windows))]
fn show(_id: u32) {}

#[test]
fn only_one_at_a_time() {
    let folder = data_dir().join("once-test");
    std::fs::create_dir_all(&folder).unwrap();
    let first = take(&folder);
    assert!(first.is_some() && take(&folder).is_none());
    drop(first);
    assert!(take(&folder).is_some());
}
