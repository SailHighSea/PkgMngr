//! App icons for installed packages, as Windows itself shows them.

use std::{collections::HashMap, ffi::c_void};

use base64::{engine::general_purpose::STANDARD, Engine};
use pkgmngr_core::names::normalize;
use serde::Deserialize;
use windows::{
    core::{HSTRING, PWSTR},
    Win32::{
        Foundation::SIZE,
        Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP},
        System::{
            Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED},
            Registry::{RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ},
        },
        UI::Shell::{
            BHID_EnumItems, IEnumShellItems, IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIGDN, SIGDN_NORMALDISPLAY,
            SIGDN_PARENTRELATIVEPARSING, SIIGBF_ICONONLY,
        },
    },
};

const SIZE_PX: i32 = 48;
const APPS: &str = r"shell:AppsFolder\";

#[derive(Deserialize)]
pub struct Row {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub source: String,
    /// The program of an app from GitHub. Filled in here, never taken from the page.
    #[serde(skip)]
    pub program: Option<std::path::PathBuf>,
}

/// Where each installed program's icon can be read from.
#[derive(Default)]
struct Index {
    /// Uninstall registry key name, lower case.
    by_key: HashMap<String, String>,
    by_name: HashMap<String, String>,
    /// Start menu entries: (app id in lower case, path).
    apps: Vec<(String, String)>,
}

impl Index {
    fn find(&self, row: &Row) -> Option<&str> {
        let id = row.id.to_lowercase();
        if let Some(key) = id.strip_prefix(r"arp\").and_then(|rest| rest.splitn(3, '\\').nth(2)) {
            if let Some(path) = self.by_key.get(key) {
                return Some(path);
            }
        }
        // A Store package id is Name_Version_Arch__Publisher; its apps are Name_Publisher!App.
        let family = id.strip_prefix(r"msix\").and_then(|full| {
            let (name, rest) = full.split_once('_')?;
            Some(format!("{name}_{}!", rest.rsplit_once('_')?.1))
        });
        let prefix = family.unwrap_or_else(|| format!("{id}_"));
        if let Some((_, path)) = self.apps.iter().find(|(app, _)| app.starts_with(&prefix)) {
            return Some(path);
        }
        if let Some(path) = self.by_name.get(&normalize(&row.name)) {
            return Some(path);
        }
        // "TeraCopy RC 2" (CodeSector.TeraCopy) is plain "TeraCopy" in the Start menu.
        let short = normalize(id.rsplit('.').next()?);
        if short.len() >= 4 && normalize(&row.name).starts_with(&short) {
            if let Some(path) = self.by_name.get(&short) {
                return Some(path);
            }
        }
        self.by_key.get(&id).map(String::as_str)
    }

    fn load() -> Self {
        let mut index = Self::default();
        for (hive, path) in [
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
            (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        ] {
            index.read_uninstall(hive, path);
        }
        index.read_apps();
        // Its installer records no icon and no folder; the launcher itself has one.
        if let Some(windows) = std::env::var_os("SystemRoot") {
            let launcher = std::path::Path::new(&windows).join("py.exe");
            if launcher.exists() {
                index.by_key.insert("python.launcher".into(), launcher.to_string_lossy().into_owned());
            }
        }
        index
    }

    fn read_uninstall(&mut self, hive: HKEY, path: &str) {
        let mut root = HKEY::default();
        // SAFETY: the strings are NUL-terminated, the buffers are as long as stated,
        // and the key is closed once.
        unsafe {
            if RegOpenKeyExW(hive, &HSTRING::from(path), None, KEY_READ, &mut root).is_err() {
                return;
            }
            for i in 0.. {
                let mut name = [0u16; 256];
                let mut length = name.len() as u32;
                let next = RegEnumKeyExW(root, i, Some(PWSTR(name.as_mut_ptr())), &mut length, None, None, None, None);
                if next.is_err() {
                    break;
                }
                let key = String::from_utf16_lossy(&name[..length as usize]);
                let Some(icon) = value(root, &key, "DisplayIcon").and_then(|v| icon_path(&v)) else {
                    continue;
                };
                if let Some(display) = value(root, &key, "DisplayName") {
                    self.by_name.entry(normalize(&display)).or_insert_with(|| icon.clone());
                }
                self.by_key.insert(key.to_lowercase(), icon);
            }
            let _ = RegCloseKey(root);
        }
    }

    fn read_apps(&mut self) {
        // SAFETY: COM is initialised on this thread; returned strings are freed by `text`.
        unsafe {
            let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from("shell:AppsFolder"), None) else {
                return;
            };
            let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else {
                return;
            };
            loop {
                let mut item = [None];
                if items.Next(&mut item, None).is_err() {
                    break;
                }
                let Some(item) = item[0].take() else { break };
                let (Some(name), Some(app)) = (text(&item, SIGDN_NORMALDISPLAY), text(&item, SIGDN_PARENTRELATIVEPARSING)) else {
                    continue;
                };
                let path = format!("{APPS}{app}");
                self.by_name.insert(normalize(&name), path.clone());
                self.apps.push((app.to_lowercase(), path));
            }
        }
    }
}

/// # Safety
/// COM must be initialised on this thread, for as long as `item` is used.
unsafe fn text(item: &IShellItem, kind: SIGDN) -> Option<String> {
    let raw = item.GetDisplayName(kind).ok()?;
    let text = raw.to_string().ok();
    CoTaskMemFree(Some(raw.0 as *const c_void));
    text
}

/// A string value; REG_EXPAND_SZ comes back expanded.
///
/// # Safety
/// `root` must be a predefined key or one that is open for reading.
pub(crate) unsafe fn value(root: HKEY, key: &str, name: &str) -> Option<String> {
    let mut data = [0u16; 1024];
    let mut size = size_of_val(&data) as u32;
    let result = RegGetValueW(root, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(data.as_mut_ptr().cast()), Some(&mut size));
    let length = (size as usize / 2).saturating_sub(1).min(data.len());
    result.is_ok().then(|| String::from_utf16_lossy(&data[..length]))
}

/// `"C:\x\app.exe",0` → `C:\x\app.exe`. Network paths are not followed.
fn icon_path(value: &str) -> Option<String> {
    let value = value.trim();
    let path = match value.rsplit_once(',') {
        Some((path, index)) if index.trim().parse::<i32>().is_ok() => path,
        _ => value,
    };
    let path = path.trim().trim_matches('"');
    (!path.is_empty() && !path.starts_with(r"\\")).then(|| path.to_string())
}

/// The icon as a `data:` PNG, or `None` if the item or its picture cannot be read.
fn render(path: &str) -> Option<String> {
    // SAFETY: COM is initialised on this thread; the bitmap and screen context are
    // released, and the pixel buffer matches the size described to GetDIBits.
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let bitmap = factory.GetImage(SIZE { cx: SIZE_PX, cy: SIZE_PX }, SIIGBF_ICONONLY).ok()?;
        let pixels = pixels(bitmap);
        let _ = DeleteObject(bitmap.into());
        let (width, height, data) = pixels?;
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().ok()?.write_image_data(&data).ok()?;
        Some(format!("data:image/png;base64,{}", STANDARD.encode(png)))
    }
}

/// Width, height and straight-alpha RGBA of a 32-bit shell bitmap.
///
/// # Safety
/// `bitmap` must be a bitmap that is not selected into a device context, and must stay
/// alive until this returns.
unsafe fn pixels(bitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let mut info = BITMAP::default();
    let size = size_of::<BITMAP>() as i32;
    if GetObjectW(bitmap.into(), size, Some((&raw mut info).cast())) == 0 {
        return None;
    }
    let (width, height) = (info.bmWidth, info.bmHeight.abs());
    if !(1..=256).contains(&width) || !(1..=256).contains(&height) {
        return None;
    }
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // top row first
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut data = vec![0u8; (width * height * 4) as usize];
    let screen = GetDC(None);
    let rows = GetDIBits(screen, bitmap, 0, height as u32, Some(data.as_mut_ptr().cast()), &mut header, DIB_RGB_COLORS);
    ReleaseDC(None, screen);
    if rows != height {
        return None;
    }
    let opaque = data.as_chunks::<4>().0.iter().all(|p| p[3] == 0); // no alpha channel at all
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2); // BGRA to RGBA
        let alpha = u32::from(pixel[3]);
        if opaque {
            pixel[3] = 255;
        } else {
            // A fully clear pixel is left as it is.
            for channel in &mut pixel[..3] {
                if let Some(straight) = (u32::from(*channel) * 255).checked_div(alpha) {
                    *channel = straight.min(255) as u8;
                }
            }
        }
    }
    Some((width as u32, height as u32, data))
}

/// Windows lists some programs with no picture at all (runtimes, add-ins). An entry only
/// its own uninstall list knows gets the installer's icon; winget's get a logo elsewhere.
fn installer(id: &str) -> Option<String> {
    if !id.get(..4).is_some_and(|start| start.eq_ignore_ascii_case(r"arp\")) {
        return None;
    }
    let windows = std::env::var_os("SystemRoot")?;
    Some(std::path::Path::new(&windows).join(r"System32\msiexec.exe").to_string_lossy().into_owned())
}

/// Icons for the rows that have one, by package id. Runs on its own thread for COM.
pub fn for_rows(rows: Vec<Row>) -> HashMap<String, String> {
    std::thread::spawn(move || {
        // SAFETY: paired with CoUninitialize below, on the same new thread.
        if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_err() {
            return HashMap::new();
        }
        let index = Index::load();
        let found = rows
            .iter()
            .filter_map(|row| {
                let icon = if row.source == "github" {
                    // Only its own program: an app of the same name may be something else.
                    render(&row.program.as_ref()?.to_string_lossy())?
                } else {
                    index.find(row).and_then(render).or_else(|| render(&installer(&row.id)?))?
                };
                Some((row.id.clone(), icon))
            })
            .collect();
        // SAFETY: every COM object above has been dropped.
        unsafe { CoUninitialize() };
        found
    })
    .join()
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_file_gives_a_png() {
        let mut index = Index::default();
        index.by_key.insert("shell".into(), r"C:\Windows\System32\cmd.exe".into());
        let row = Row { id: r"ARP\Machine\X64\Shell".into(), name: "x".into(), source: String::new(), program: None };
        let path = index.find(&row).unwrap().to_string();
        // SAFETY: COM for this test thread only.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap() };
        let url = render(&path).unwrap();
        assert!(url.starts_with("data:image/png;base64,iVBOR"), "{url:.40}");
        assert_eq!(render(r"C:\no\such.exe"), None);
    }

    #[test]
    fn only_bare_uninstall_entries_borrow_the_installer_icon() {
        assert!(installer(r"ARP\Machine\X64\{guid}").is_some_and(|p| p.ends_with("msiexec.exe")));
        assert_eq!(installer("Maker.Runtime"), None);
        assert_eq!(installer(""), None);
    }

    #[test]
    fn display_icon_values_are_cleaned() {
        assert_eq!(icon_path(r#""C:\a b\x.exe",0"#).as_deref(), Some(r"C:\a b\x.exe"));
        assert_eq!(icon_path(r"C:\x,y\i.ico").as_deref(), Some(r"C:\x,y\i.ico"));
        assert_eq!(icon_path(r"\\server\share\i.ico"), None);
        assert_eq!(icon_path("  "), None);
    }

    #[test]
    fn a_longer_winget_name_still_finds_its_app() {
        let index = Index { by_name: HashMap::from([(normalize("TeraCopy"), "found".into())]), ..Index::default() };
        let row = |name: &str| Row { id: "Maker.TeraCopy".into(), name: name.into(), source: String::new(), program: None };
        assert_eq!(index.find(&row("TeraCopy RC 2")), Some("found"));
        assert_eq!(index.find(&row("Something Else")), None);
    }

    #[test]
    fn store_packages_match_their_start_menu_app() {
        let index = Index { apps: vec![("maker.tool_abc!app".into(), "found".into())], ..Index::default() };
        let row = |id: &str| Row { id: id.into(), name: "none".into(), source: String::new(), program: None };
        assert_eq!(index.find(&row(r"MSIX\Maker.Tool_1.0.0.0_x64__abc")), Some("found"));
        assert_eq!(index.find(&row("Maker.Tool")), Some("found"));
        assert_eq!(index.find(&row(r"MSIX\broken")), None);
    }
}
