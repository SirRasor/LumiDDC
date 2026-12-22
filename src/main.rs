#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

type Handle = *mut c_void;
type Hwnd = Handle;
type Hdc = Handle;
type Hmonitor = Handle;
type Hmenu = Handle;
type Bool = i32;
type Lparam = isize;

#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Clone)]
struct PhysicalMonitor {
    handle: Handle,
    description: [u16; 128],
}

impl Default for PhysicalMonitor {
    fn default() -> Self {
        Self {
            handle: null_mut(),
            description: [0; 128],
        }
    }
}

// --------------------------------------------------
// Windows API
// --------------------------------------------------

#[link(name = "user32")]
extern "system" {
    fn GetCursorPos(point: *mut Point) -> Bool;

    fn CreatePopupMenu() -> Hmenu;

    fn AppendMenuW(
        menu: Hmenu,
        flags: u32,
        id: usize,
        text: *const u16,
    ) -> Bool;

    fn CheckMenuItem(
        menu: Hmenu,
        id: u32,
        flags: u32,
    ) -> u32;

    fn TrackPopupMenu(
        menu: Hmenu,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: Hwnd,
        rect: *const Rect,
    ) -> u32;

    fn DestroyMenu(menu: Hmenu) -> Bool;

    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Hwnd,
        menu: Hmenu,
        instance: Handle,
        param: *const c_void,
    ) -> Hwnd;

    fn DestroyWindow(hwnd: Hwnd) -> Bool;

    fn SetForegroundWindow(hwnd: Hwnd) -> Bool;

    fn ShowWindow(hwnd: Hwnd, command: i32) -> Bool;

    fn MessageBoxW(
        hwnd: Hwnd,
        text: *const u16,
        caption: *const u16,
        flags: u32,
    ) -> i32;

    fn EnumDisplayMonitors(
        hdc: Hdc,
        rect: *const Rect,
        callback: Option<
            unsafe extern "system" fn(
                Hmonitor,
                Hdc,
                *mut Rect,
                Lparam,
            ) -> Bool,
        >,
        data: Lparam,
    ) -> Bool;
}

#[link(name = "dxva2")]
extern "system" {
    fn GetNumberOfPhysicalMonitorsFromHMONITOR(
        monitor: Hmonitor,
        count: *mut u32,
    ) -> Bool;

    fn GetPhysicalMonitorsFromHMONITOR(
        monitor: Hmonitor,
        count: u32,
        monitors: *mut PhysicalMonitor,
    ) -> Bool;

    fn DestroyPhysicalMonitors(
        count: u32,
        monitors: *const PhysicalMonitor,
    ) -> Bool;

    fn SetMonitorBrightness(
        monitor: Handle,
        value: u32,
    ) -> Bool;

    fn SetMonitorContrast(
        monitor: Handle,
        value: u32,
    ) -> Bool;
}

const MF_STRING: u32 = 0;
const MF_BYCOMMAND: u32 = 0;
const MF_CHECKED: u32 = 0x0008;

const TPM_RETURNCMD: u32 = 0x0100;
const TPM_NONOTIFY: u32 = 0x0080;
const TPM_RIGHTBUTTON: u32 = 0x0002;

const WS_POPUP: u32 = 0x80000000;
const WS_EX_TOOLWINDOW: u32 = 0x00000080;
const SW_SHOW: i32 = 5;

// --------------------------------------------------
// Konfiguráció
// --------------------------------------------------

const DEFAULT_INI: &str = "\
[Menu]
70%;70;70
60%;60;60
50%;50;50
40%;40;40
35%;35;35
30%;30;30
25%;25;25
20%;20;20
15%;15;20
10%;10;20
MIN;0;20

[Settings]
LastSelected=3
";

#[derive(Clone)]
struct MenuItem {
    name: String,
    brightness: u32,
    contrast: u32,
}

struct Config {
    items: Vec<MenuItem>,
    last_selected: usize,
}

// --------------------------------------------------
// Segédfüggvények
// --------------------------------------------------

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .collect()
}

fn show_error(text: &str) {
    let message = wide(text);
    let title = wide("LumiDDC");

    unsafe {
        MessageBoxW(
            null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            0x10,
        );
    }
}

fn ini_path() -> Result<PathBuf, String> {
    let exe = env::current_exe()
        .map_err(|e| e.to_string())?;

    let directory = exe.parent()
        .ok_or("Nem található a program könyvtára.")?;

    Ok(directory.join("LumiDDC.ini"))
}

// --------------------------------------------------
// INI beolvasása
// --------------------------------------------------

fn load_config(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        fs::write(path, DEFAULT_INI)
            .map_err(|e| format!(
                "Nem sikerült létrehozni az INI-fájlt: {e}"
            ))?;
    }

    let content = fs::read_to_string(path)
        .map_err(|e| format!(
            "INI beolvasási hiba: {e}"
        ))?;

    let mut items = Vec::new();
    let mut last_selected = 0usize;

    let mut section = String::new();

    for (line_number, line) in content.lines().enumerate() {
        let line = line.trim();

        if line.is_empty()
            || line.starts_with(';')
            || line.starts_with('#')
        {
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1]
                .trim()
                .to_ascii_lowercase();

            continue;
        }

        match section.as_str() {
            "menu" => {
                let parts: Vec<&str> =
                    line.split(';').map(str::trim).collect();

                if parts.len() != 3 || parts[0].is_empty() {
                    return Err(format!(
                        "Hibás menüpont a(z) {}. sorban.",
                        line_number + 1
                    ));
                }

                let brightness: u32 = parts[1]
                    .parse()
                    .map_err(|_| format!(
                        "Hibás fényerő a(z) {}. sorban.",
                        line_number + 1
                    ))?;

                let contrast: u32 = parts[2]
                    .parse()
                    .map_err(|_| format!(
                        "Hibás kontraszt a(z) {}. sorban.",
                        line_number + 1
                    ))?;

                if brightness > 100 || contrast > 100 {
                    return Err(format!(
                        "Az értékeknek 0 és 100 között kell \
                         lenniük. Sor: {}",
                        line_number + 1
                    ));
                }

                items.push(MenuItem {
                    name: parts[0].to_string(),
                    brightness,
                    contrast,
                });
            }

            "settings" => {
                if let Some((key, value)) = line.split_once('=') {
                    if key.trim().eq_ignore_ascii_case(
                        "LastSelected"
                    ) {
                        last_selected = value
                            .trim()
                            .parse()
                            .map_err(|_| {
                                "Hibás LastSelected érték."
                                    .to_string()
                            })?;
                    }
                }
            }

            _ => {}
        }
    }

    if items.is_empty() {
        return Err(
            "Az INI-fájl nem tartalmaz menüpontokat.".into()
        );
    }

    // A menüazonosítókat u32-ben tároljuk.
    if items.len() > u32::MAX as usize {
        return Err("Túl sok menüpont.".into());
    }

    // 0 = nincs korábbi kiválasztás.
    if last_selected > items.len() {
        last_selected = 0;
    }

    Ok(Config {
        items,
        last_selected,
    })
}

// --------------------------------------------------
// Utolsó választás mentése
// --------------------------------------------------

fn save_last_selected(
    path: &Path,
    selected: usize,
) -> Result<(), String> {
    let content = fs::read_to_string(path)
        .map_err(|e| e.to_string())?;

    let mut output = String::new();
    let mut section = String::new();
    let mut found = false;
    let mut has_settings = false;

    for line in content.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with('[')
            && trimmed.ends_with(']')
        {
            if section == "settings" && !found {
                output.push_str(&format!(
                    "LastSelected={selected}\n"
                ));
                found = true;
            }

            section = trimmed[1..trimmed.len() - 1]
                .trim()
                .to_ascii_lowercase();

            if section == "settings" {
                has_settings = true;
            }
        }

        if section == "settings" {
            if let Some((key, _)) = trimmed.split_once('=') {
                if key.trim().eq_ignore_ascii_case(
                    "LastSelected"
                ) {
                    if !found {
                        output.push_str(&format!(
                            "LastSelected={selected}\n"
                        ));
                        found = true;
                    }

                    continue;
                }
            }
        }

        output.push_str(line);
        output.push('\n');
    }

    if !has_settings {
        output.push_str("\n[Settings]\n");
    }

    if !found {
        output.push_str(&format!(
            "LastSelected={selected}\n"
        ));
    }

    fs::write(path, output)
        .map_err(|e| format!(
            "Nem sikerült menteni a választást: {e}"
        ))
}

// --------------------------------------------------
// DDC/CI monitorvezérlés
// --------------------------------------------------

struct Settings {
    brightness: u32,
    contrast: u32,
    success: u32,
    errors: u32,
}

unsafe extern "system" fn monitor_callback(
    monitor: Hmonitor,
    _hdc: Hdc,
    _rect: *mut Rect,
    data: Lparam,
) -> Bool {
    let settings = &mut *(data as *mut Settings);

    let mut count = 0u32;

    if GetNumberOfPhysicalMonitorsFromHMONITOR(
        monitor,
        &mut count,
    ) == 0
    {
        settings.errors += 1;
        return 1;
    }

    if count == 0 {
        return 1;
    }

    let mut monitors =
        vec![PhysicalMonitor::default(); count as usize];

    if GetPhysicalMonitorsFromHMONITOR(
        monitor,
        count,
        monitors.as_mut_ptr(),
    ) == 0
    {
        settings.errors += 1;
        return 1;
    }

    for physical in &monitors {
        let brightness_ok = SetMonitorBrightness(
            physical.handle,
            settings.brightness,
        ) != 0;

        let contrast_ok = SetMonitorContrast(
            physical.handle,
            settings.contrast,
        ) != 0;

        if brightness_ok && contrast_ok {
            settings.success += 1;
        } else {
            settings.errors += 1;
        }
    }

    DestroyPhysicalMonitors(
        count,
        monitors.as_ptr(),
    );

    1
}

fn set_monitor(
    brightness: u32,
    contrast: u32,
) -> Result<(), String> {
    let mut settings = Settings {
        brightness,
        contrast,
        success: 0,
        errors: 0,
    };

    unsafe {
        if EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(monitor_callback),
            &mut settings as *mut _ as isize,
        ) == 0
        {
            return Err(
                "Nem sikerült felsorolni a monitorokat.".into()
            );
        }
    }

    if settings.errors > 0 || settings.success == 0 {
        return Err(format!(
            "DDC/CI beállítás sikertelen.\n\
             Sikeres monitorok: {}\n\
             Hibák: {}",
            settings.success,
            settings.errors
        ));
    }

    Ok(())
}

// --------------------------------------------------
// Natív Windows helyi menü
// --------------------------------------------------

fn show_menu(config: &Config) -> Option<usize> {
    unsafe {
        let mut point = Point::default();

        if GetCursorPos(&mut point) == 0 {
            return None;
        }

        let class_name = wide("STATIC");
        let window_name = wide("LumiDDC");

        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            window_name.as_ptr(),
            WS_POPUP,
            point.x,
            point.y,
            1,
            1,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );

        if hwnd.is_null() {
            return None;
        }

        let menu = CreatePopupMenu();

        if menu.is_null() {
            DestroyWindow(hwnd);
            return None;
        }

        // Menüpontok létrehozása az INI sorrendjében.
        // Azonosítók: 1, 2, 3, ...
        for (index, item) in config.items.iter().enumerate() {
            let id = index + 1;
            let label = wide(&item.name);

            if AppendMenuW(
                menu,
                MF_STRING,
                id,
                label.as_ptr(),
            ) == 0
            {
                DestroyMenu(menu);
                DestroyWindow(hwnd);
                return None;
            }
        }

        // Utoljára kiválasztott menüpont kipipálása.
        if config.last_selected > 0 {
            CheckMenuItem(
                menu,
                config.last_selected as u32,
                MF_BYCOMMAND | MF_CHECKED,
            );
        }

        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);

        let selected = TrackPopupMenu(
            menu,
            TPM_RETURNCMD
                | TPM_NONOTIFY
                | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            hwnd,
            null(),
        );

        DestroyMenu(menu);
        DestroyWindow(hwnd);

        let selected = selected as usize;

        if selected >= 1 && selected <= config.items.len() {
            Some(selected)
        } else {
            None
        }
    }
}

// --------------------------------------------------
// Main
// --------------------------------------------------

fn run() -> Result<(), String> {
    let path = ini_path()?;
    let config = load_config(&path)?;

    let args: Vec<String> = env::args().collect();

    // Közvetlen parancssori beállítás.
    // A korábbi működés megmarad:
    // --brightness 55 -> fényerő 55, kontraszt 55.
    if args.len() == 3 && args[1] == "--brightness" {
        let value: u32 = args[2]
            .parse()
            .map_err(|_| "Hibás fényerőérték.")?;

        if value > 100 {
            return Err(
                "A fényerő 0 és 100 között lehet.".into()
            );
        }

        return set_monitor(value, value);
    }

    if args.len() != 1 {
        return Err(
            "Használat:\n\
             LumiDDC.exe\n\
             LumiDDC.exe --brightness 55"
                .into()
        );
    }

    // Menü megjelenítése.
    let selected = match show_menu(&config) {
        Some(index) => index,
        None => return Ok(()),
    };

    let item = &config.items[selected - 1];

    // Külön fényerő- és kontrasztérték.
    set_monitor(item.brightness, item.contrast)?;

    // Csak sikeres beállítás után mentünk.
    save_last_selected(&path, selected)?;

    Ok(())
}

fn main() {
    if let Err(error) = run() {
        show_error(&error);
        std::process::exit(1);
    }
}