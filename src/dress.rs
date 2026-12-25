//! The logo wears the colours of your theme: in the window, in the taskbar, on the desktop and in the start menu.

use std::path::{Path, PathBuf};

use crate::look;

/// The logo as an .ico file, in the sizes Windows uses.
pub fn ico() -> Vec<u8> {
    let pictures: Vec<(usize, Vec<u8>)> = [16, 24, 32, 48, 64, 256].into_iter().filter_map(|size| {
        let pixels: Vec<u8> = look::creature(size, true).iter().flat_map(|color| color.to_srgba_unmultiplied()).collect();
        let mut png = std::io::Cursor::new(Vec::new());
        image::write_buffer_with_format(&mut png, &pixels, size as u32, size as u32, image::ExtendedColorType::Rgba8, image::ImageFormat::Png).ok()?;
        Some((size, png.into_inner()))
    }).collect();
    let mut file: Vec<u8> = [0u16, 1, pictures.len() as u16].iter().flat_map(|number| number.to_le_bytes()).collect();
    let mut at = 6 + 16 * pictures.len();
    for (size, png) in &pictures {
        let side = if *size == 256 { 0 } else { *size as u8 }; // (0 means 256)
        file.extend([side, side, 0, 0, 1, 0, 32, 0]);
        file.extend((png.len() as u32).to_le_bytes());
        file.extend((at as u32).to_le_bytes());
        at += png.len();
    }
    pictures.iter().for_each(|(_, png)| file.extend(png));
    file
}

/// Only shortcuts that start this very program are changed.
const ICONS: &str = r#"
$shell = New-Object -ComObject WScript.Shell
foreach ($place in $env:VELORA_PLACES -split '\|') {
    foreach ($name in 'Velora.lnk', 'Velora Canvas.lnk') {
        $path = Join-Path $place $name
        if (-not (Test-Path $path)) { continue }
        $link = $shell.CreateShortcut($path)
        if ($link.TargetPath -eq $env:VELORA_EXE) { $link.IconLocation = "$env:VELORA_ICO,0"; $link.Save() }
    }
}"#;

const PLACES: &str = r#"
$env:VELORA_PLACES = @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'), (Join-Path $env:APPDATA 'Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar')) -join '|'
"#;

/// Puts the logo of the theme you picked in a file, and on the shortcuts to `exe`.
pub fn shortcuts(exe: &Path) {
    let folder = crate::space::data_dir().join("logos");
    let Some(ico) = save(&folder) else { return };
    crate::setup::powershell(&format!("{PLACES}{ICONS}"), &[("VELORA_EXE", exe), ("VELORA_ICO", &ico)]);
    #[cfg(windows)]
    draw_again(&folder);
}

/// Windows remembers what is in a logo file: it has to look again.
#[cfg(windows)]
fn draw_again(folder: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_FLUSHNOWAIT, SHChangeNotify, SHUpdateImageW, Shell_GetCachedImageIndexW};

    for file in logos(folder) {
        let name: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: the name ends with a zero and lives longer than both calls.
        unsafe {
            let number = Shell_GetCachedImageIndexW(name.as_ptr(), 0, 0);
            SHUpdateImageW(name.as_ptr(), 0, 0, number);
        }
    }
    // SAFETY: this message has no pointers.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_FLUSHNOWAIT, std::ptr::null(), std::ptr::null()) };
}

/// Every logo file in the folder.
fn logos(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|end| end == "ico")).collect()
}

/// The desktop only looks again when the file has a new name. The taskbar goes on using the file it knows, so the older ones get the new logo too.
fn save(folder: &Path) -> Option<PathBuf> {
    std::fs::create_dir_all(folder).ok()?;
    let ico = ico();
    let mut old = logos(folder);
    old.sort_by_key(|file| std::cmp::Reverse(file.metadata().and_then(|about| about.created()).ok()));
    for (at, file) in old.iter().enumerate() {
        let _ = if at < 24 { std::fs::write(file, &ico) } else { std::fs::remove_file(file) };
    }
    let file = folder.join(format!("velora-{}.ico", chrono::Utc::now().timestamp_micros()));
    std::fs::write(&file, &ico).ok()?;
    Some(file)
}

/// You picked another theme.
pub fn change() {
    if cfg!(test) {
        return;
    }
    std::thread::spawn(|| {
        // One after the other: the last one draws what you picked last.
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        if crate::setup::known_to_windows() && let Ok(me) = std::env::current_exe() {
            shortcuts(&me);
        } else {
            save(&crate::space::data_dir().join("logos"));
        }
        #[cfg(windows)]
        if let Some(ico) = logos(&crate::space::data_dir().join("logos")).first() {
            taskbar(ico);
        }
    });
}

/// The big logo of a window is the one in the taskbar. (egui only changes the small one.)
#[cfg(windows)]
fn taskbar(ico: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use windows_sys::core::BOOL;

    unsafe extern "system" fn mine(window: HWND, list: LPARAM) -> BOOL {
        let mut owner = 0;
        // SAFETY: Windows gives a valid window, and `list` is the Vec below, which lives until EnumWindows is done.
        unsafe {
            GetWindowThreadProcessId(window, &mut owner);
            if owner == std::process::id() && IsWindowVisible(window) != 0 {
                (*(list as *mut Vec<HWND>)).push(window);
            }
        }
        1
    }
    let name: Vec<u16> = ico.as_os_str().encode_wide().chain([0]).collect();
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: the name ends with a zero, the list outlives the call, and the pictures stay loaded as long as the windows use them.
    unsafe {
        EnumWindows(Some(mine), &mut windows as *mut Vec<HWND> as LPARAM);
        for (which, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let size = GetSystemMetrics(metric);
            let picture = LoadImageW(std::ptr::null_mut(), name.as_ptr(), IMAGE_ICON, size, size, LR_LOADFROMFILE);
            for window in windows.iter().filter(|_| !picture.is_null()) {
                SendMessageW(*window, WM_SETICON, which as usize, picture as LPARAM);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logo_file_can_be_read() {
        let file = ico();
        assert_eq!(&file[..6], [0, 0, 1, 0, 6, 0]);
        let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        for one in 0..6 {
            let (long, at) = (number(6 + one * 16 + 8), number(6 + one * 16 + 12));
            assert!(image::load_from_memory(&file[at..at + long]).is_ok());
        }
    }

    #[test]
    fn older_logo_files_get_the_new_logo() {
        let folder = crate::space::data_dir().join("old-logos");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("velora-4.ico"), "old").unwrap();
        let file = save(&folder).unwrap();
        assert!(!file.ends_with("velora-4.ico"));
        assert_eq!(std::fs::read(folder.join("velora-4.ico")).unwrap(), std::fs::read(file).unwrap());
    }

    /// Two shortcuts in a folder of the test: only the one to our program changes.
    #[test]
    #[cfg(windows)]
    fn only_our_shortcuts_change() {
        let folder = crate::space::data_dir().join("shortcuts");
        std::fs::create_dir_all(&folder).unwrap();
        let ico = save(&folder).unwrap();
        let exe = std::env::current_exe().unwrap();
        let make = r#"$shell = New-Object -ComObject WScript.Shell
foreach ($one in @('Velora.lnk', $env:VELORA_EXE), @('Velora Canvas.lnk', "$env:WINDIR\notepad.exe")) { $link = $shell.CreateShortcut((Join-Path $env:VELORA_PLACES $one[0])); $link.TargetPath = $one[1]; $link.Save() }"#;
        let check = r#"$shell = New-Object -ComObject WScript.Shell
$ours = $shell.CreateShortcut((Join-Path $env:VELORA_PLACES 'Velora.lnk')).IconLocation
$other = $shell.CreateShortcut((Join-Path $env:VELORA_PLACES 'Velora Canvas.lnk')).IconLocation
if (($ours -ne "$env:VELORA_ICO,0") -or ($other -like '*velora*')) { exit 1 }"#;
        let values = [("VELORA_EXE", exe.as_path()), ("VELORA_ICO", ico.as_path()), ("VELORA_PLACES", folder.as_path())];
        for script in [make, ICONS, check] {
            assert!(crate::setup::powershell(script, &values), "{script}");
        }
    }
}
