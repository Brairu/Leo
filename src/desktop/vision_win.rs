//! Captura de tela GDI, OCR nativo do Windows (`Windows.Media.Ocr`) e seletor de pastas.

#![cfg(windows)]

use std::ffi::OsStr;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::ptr::null_mut;

use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW,
    MonitorFromWindow, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, MONITORINFO, MONITOR_DEFAULTTONEAREST, RGBQUAD, SRCCOPY,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Shell::{
    SHBrowseForFolderW, SHGetPathFromIDListW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    IsIconic, IsWindow, IsWindowVisible,
};

use crate::perception::redact_text;

/// Captura um quadrado `(x, y, size, size)` da tela em formato RGBA.
pub fn capture_screen_square(x: i32, y: i32, size: u32) -> Option<(Vec<u8>, u32, u32)> {
    let w = size.clamp(64, 640);
    let h = w;
    unsafe {
        let screen_dc = GetDC(null_mut());
        if screen_dc.is_null() {
            return None;
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_null() {
            ReleaseDC(null_mut(), screen_dc);
            return None;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [RGBQUAD {
                rgbBlue: 0,
                rgbGreen: 0,
                rgbRed: 0,
                rgbReserved: 0,
            }],
        };

        let mut bits: *mut std::ffi::c_void = null_mut();
        let hbmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if hbmp.is_null() || bits.is_null() {
            DeleteDC(mem_dc);
            ReleaseDC(null_mut(), screen_dc);
            return None;
        }

        let old = SelectObject(mem_dc, hbmp);
        let ok = BitBlt(mem_dc, 0, 0, w as i32, h as i32, screen_dc, x, y, SRCCOPY);

        let mut rgba = Vec::new();
        if ok != 0 {
            let count = (w as usize) * (h as usize);
            let bgra = std::slice::from_raw_parts(bits as *const u8, count * 4);
            rgba.resize(count * 4, 255);
            for i in 0..count {
                let o = i * 4;
                rgba[o] = bgra[o + 2];     // R
                rgba[o + 1] = bgra[o + 1]; // G
                rgba[o + 2] = bgra[o];     // B
                rgba[o + 3] = 255;         // A opaco para tela
            }
        }

        SelectObject(mem_dc, old);
        DeleteObject(hbmp);
        DeleteDC(mem_dc);
        ReleaseDC(null_mut(), screen_dc);

        if rgba.is_empty() {
            None
        } else {
            Some((rgba, w, h))
        }
    }
}

/// Executa OCR nativo do Windows (`Windows.Media.Ocr`) em um buffer RGBA e aplica `redact_text`.
pub fn run_windows_ocr(rgba: &[u8], width: u32, height: u32) -> Result<(String, usize), String> {
    if rgba.len() != (width as usize) * (height as usize) * 4 || width == 0 || height == 0 {
        return Err("Dimensões inválidas para OCR".to_string());
    }

    struct RoGuard(bool);
    impl Drop for RoGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { RoUninitialize() };
            }
        }
    }

    let ro_ok = unsafe { RoInitialize(RO_INIT_MULTITHREADED).is_ok() };
    let _guard = RoGuard(ro_ok);

    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| format!("Falha ao inicializar OcrEngine do Windows: {e}"))?;

    let writer = DataWriter::new().map_err(|e| format!("DataWriter erro: {e}"))?;
    writer
        .WriteBytes(rgba)
        .map_err(|e| format!("WriteBytes erro: {e}"))?;
    let buffer = writer
        .DetachBuffer()
        .map_err(|e| format!("DetachBuffer erro: {e}"))?;

    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Rgba8,
        width as i32,
        height as i32,
        BitmapAlphaMode::Premultiplied,
    )
    .map_err(|e| format!("SoftwareBitmap erro: {e}"))?;

    let async_op = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("RecognizeAsync erro: {e}"))?;
    let result = async_op
        .get()
        .map_err(|e| format!("OCR get() erro: {e}"))?;

    let raw_joined = result
        .Text()
        .map_err(|e| format!("OCR Text erro: {e}"))?
        .to_string_lossy();
    let sanitized = redact_text(raw_joined.trim());
    let redactions = sanitized.matches("[REDACTED]").count();
    Ok((sanitized, redactions))
}

pub type WindowRectInfo = (String, String, (i32, i32, i32, i32));
pub type WindowHwndRectInfo = (HWND, String, String, (i32, i32, i32, i32));

/// Retorna `(process_name, window_title, (left, top, right, bottom))` da janela em primeiro plano.
pub fn get_foreground_window_info(ignore_hwnds: &[HWND]) -> Option<WindowRectInfo> {
    get_foreground_window_hwnd_and_rect(ignore_hwnds)
        .map(|(_, proc_name, title, rect)| (proc_name, title, rect))
}

/// Retorna `(hwnd, process_name, window_title, rect)` da janela em primeiro plano.
pub fn get_foreground_window_hwnd_and_rect(ignore_hwnds: &[HWND]) -> Option<WindowHwndRectInfo> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || ignore_hwnds.contains(&fg) || IsWindowVisible(fg) == 0 {
            return None;
        }

        let mut cls_buf = [0u16; 128];
        let clen = GetClassNameW(fg, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        if clen > 0 {
            let cls = String::from_utf16_lossy(&cls_buf[..clen as usize]);
            if matches!(
                cls.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return None;
            }
        }

        let mut title_buf = [0u16; 256];
        let tlen = GetWindowTextW(fg, title_buf.as_mut_ptr(), title_buf.len() as i32);
        let title = if tlen > 0 {
            String::from_utf16_lossy(&title_buf[..tlen as usize])
        } else {
            String::new()
        };

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(fg, &mut pid);
        let mut proc_name = String::new();
        if pid != 0 {
            let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !hproc.is_null() {
                let mut pbuf = [0u16; 512];
                let mut plen = pbuf.len() as u32;
                if QueryFullProcessImageNameW(hproc, 0, pbuf.as_mut_ptr(), &mut plen) != 0
                    && plen > 0
                {
                    let full = std::ffi::OsString::from_wide(&pbuf[..plen as usize]);
                    if let Some(name) = std::path::Path::new(&full).file_name() {
                        proc_name = name.to_string_lossy().into_owned();
                    }
                }
                CloseHandle(hproc);
            }
        }

        let mut rc: RECT = std::mem::zeroed();
        if GetWindowRect(fg, &mut rc) == 0 {
            return None;
        }

        Some((fg, proc_name, title, (rc.left, rc.top, rc.right, rc.bottom)))
    }
}

/// Retorna `Some(rect)` se `hwnd_val` continuar válido, visível e não minimizado.
pub fn get_valid_window_rect(hwnd_val: isize) -> Option<(i32, i32, i32, i32)> {
    if hwnd_val == 0 {
        return None;
    }
    let hwnd = hwnd_val as HWND;
    unsafe {
        if IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return None;
        }
        let mut rc: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut rc) == 0 {
            return None;
        }
        Some((rc.left, rc.top, rc.right, rc.bottom))
    }
}

/// Detecta se a janela em primeiro plano está em modo tela cheia cobrindo o monitor inteiro.
/// Ignora a própria área de trabalho do Explorer (`Progman`, `WorkerW`, `Shell_TrayWnd`) e `ignore_hwnds`.
pub fn is_foreground_fullscreen(ignore_hwnds: &[HWND]) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || ignore_hwnds.contains(&fg) || IsWindowVisible(fg) == 0 {
            return false;
        }

        let mut cls_buf = [0u16; 128];
        let clen = GetClassNameW(fg, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        if clen > 0 {
            let cls = String::from_utf16_lossy(&cls_buf[..clen as usize]);
            if matches!(
                cls.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return false;
            }
        }

        let mut rc: RECT = std::mem::zeroed();
        if GetWindowRect(fg, &mut rc) == 0 {
            return false;
        }

        let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if hmon.is_null() {
            return false;
        }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut mi) == 0 {
            return false;
        }

        let mon = mi.rcMonitor;
        rc.left <= mon.left && rc.top <= mon.top && rc.right >= mon.right && rc.bottom >= mon.bottom
    }
}

/// Abre seletor nativo de pastas do Windows (`SHBrowseForFolderW`).
pub fn browse_for_folder(owner: HWND, title: &str) -> Option<String> {
    let wide_title: Vec<u16> = OsStr::new(title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let bi = BROWSEINFOW {
            hwndOwner: owner,
            pidlRoot: null_mut(),
            pszDisplayName: null_mut(),
            lpszTitle: wide_title.as_ptr(),
            ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
            lpfn: None,
            lParam: 0,
            iImage: 0,
        };
        let pidl = SHBrowseForFolderW(&bi);
        if pidl.is_null() {
            return None;
        }
        let mut path_buf = [0u16; 1024];
        let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr());
        CoTaskMemFree(pidl as *const _);
        if ok != 0 {
            let len = path_buf.iter().position(|&c| c == 0).unwrap_or(path_buf.len());
            let s = String::from_utf16_lossy(&path_buf[..len]);
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }
}
