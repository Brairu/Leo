//! Janela transparente Win32 da Bolinha Física interativa do Leo (`LeoBolinhaWindowClass`).

#![cfg(windows)]

use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC,
    HGDIOBJ, RGBQUAD,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, LoadCursorW, RegisterClassExW, ShowWindow,
    UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, IDC_ARROW, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::avatar::{render_ball_pixmap, BallPhysics, BALL_SIZE};

#[derive(Default)]
struct BallDragState {
    dragging: bool,
    start_cursor: (i32, i32),
    start_pos: (f32, f32),
    last_cursor: (i32, i32),
    throw_vx: f32,
    throw_vy: f32,
    pos: (f32, f32),
    released: Option<(f32, f32, f32, f32)>,
}

thread_local! {
    static BALL_DRAG: RefCell<BallDragState> = RefCell::new(BallDragState::default());
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub struct BallWindow {
    pub hwnd: HWND,
    pub active: bool,
    pub physics: BallPhysics,
    hdc: HDC,
    hbmp: HBITMAP,
    old_obj: HGDIOBJ,
}

impl BallWindow {
    pub fn create(init_x: f32, init_y: f32) -> Self {
        unsafe {
            let hinst = GetModuleHandleW(null());
            let cls_name = to_wide("LeoBolinhaWindowClass");
            let arrow = LoadCursorW(null_mut(), IDC_ARROW);

            let mut wc: WNDCLASSEXW = std::mem::zeroed();
            wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
            wc.style = CS_HREDRAW | CS_VREDRAW;
            wc.lpfnWndProc = Some(ball_wnd_proc);
            wc.hInstance = hinst;
            wc.hCursor = arrow;
            wc.lpszClassName = cls_name.as_ptr();
            RegisterClassExW(&wc);

            let title = to_wide("Leo Bolinha");
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                cls_name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                init_x as i32,
                init_y as i32,
                BALL_SIZE as i32,
                BALL_SIZE as i32,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );

            let hdc = CreateCompatibleDC(null_mut());
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: BALL_SIZE as i32,
                    biHeight: -(BALL_SIZE as i32),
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
            let hbmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old_obj = SelectObject(hdc, hbmp);
            let pix = render_ball_pixmap();
            if !bits.is_null() {
                let count = (BALL_SIZE * BALL_SIZE) as usize;
                let src = pix.data();
                let dst = std::slice::from_raw_parts_mut(bits as *mut u8, count * 4);
                for i in 0..count {
                    let o = i * 4;
                    dst[o] = src[o + 2];
                    dst[o + 1] = src[o + 1];
                    dst[o + 2] = src[o];
                    dst[o + 3] = src[o + 3];
                }
            }

            Self {
                hwnd,
                active: false,
                physics: BallPhysics::new(init_x, init_y),
                hdc,
                hbmp,
                old_obj,
            }
        }
    }

    pub fn set_active(&mut self, active: bool, spawn_x: f32, spawn_y: f32) {
        self.active = active;
        unsafe {
            if active {
                self.physics = BallPhysics::new(spawn_x, spawn_y);
                BALL_DRAG.with(|d| {
                    let mut st = d.borrow_mut();
                    st.dragging = false;
                    st.pos = (spawn_x, spawn_y);
                    st.released = None;
                });
                self.present();
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            } else {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn step(&mut self, dt: f32, work_area: (i32, i32, i32, i32)) {
        if !self.active {
            return;
        }
        let drag_snapshot = BALL_DRAG.with(|d| {
            let mut st = d.borrow_mut();
            if let Some((x, y, vx, vy)) = st.released.take() {
                (false, Some((x, y, vx, vy)), None)
            } else if st.dragging {
                (true, None, Some(st.pos))
            } else {
                st.pos = (self.physics.x, self.physics.y);
                (false, None, None)
            }
        });

        if let Some((x, y, vx, vy)) = drag_snapshot.1 {
            self.physics.x = x;
            self.physics.y = y;
            self.physics.vx = vx;
            self.physics.vy = vy;
        } else if let Some((dx, dy)) = drag_snapshot.2 {
            self.physics.x = dx;
            self.physics.y = dy;
        } else {
            self.physics.step(dt, work_area);
        }
        self.present();
    }

    fn present(&self) {
        let pt_dst = POINT {
            x: self.physics.x as i32,
            y: self.physics.y as i32,
        };
        let size = SIZE {
            cx: BALL_SIZE as i32,
            cy: BALL_SIZE as i32,
        };
        let pt_src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                null_mut(),
                &pt_dst,
                &size,
                self.hdc,
                &pt_src,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
}

impl Drop for BallWindow {
    fn drop(&mut self) {
        unsafe {
            if !self.old_obj.is_null() {
                SelectObject(self.hdc, self.old_obj);
            }
            if !self.hbmp.is_null() {
                DeleteObject(self.hbmp);
            }
            if !self.hdc.is_null() {
                DeleteDC(self.hdc);
            }
        }
    }
}

unsafe extern "system" fn ball_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            BALL_DRAG.with(|d| {
                let mut st = d.borrow_mut();
                st.dragging = true;
                st.start_cursor = (pt.x, pt.y);
                st.last_cursor = (pt.x, pt.y);
                st.start_pos = st.pos;
                st.throw_vx = 0.0;
                st.throw_vy = 0.0;
            });
            SetCapture(hwnd);
            0
        }
        WM_MOUSEMOVE => {
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            BALL_DRAG.with(|d| {
                let mut st = d.borrow_mut();
                if st.dragging {
                    let dx = pt.x - st.start_cursor.0;
                    let dy = pt.y - st.start_cursor.1;
                    st.throw_vx = ((pt.x - st.last_cursor.0) as f32 * 45.0).clamp(-700.0, 700.0);
                    st.throw_vy = ((pt.y - st.last_cursor.1) as f32 * 45.0).clamp(-700.0, 700.0);
                    st.last_cursor = (pt.x, pt.y);
                    st.pos = (st.start_pos.0 + dx as f32, st.start_pos.1 + dy as f32);
                }
            });
            0
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            BALL_DRAG.with(|d| {
                let mut st = d.borrow_mut();
                if st.dragging {
                    st.dragging = false;
                    st.released = Some((st.pos.0, st.pos.1, st.throw_vx, st.throw_vy));
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
