// One native window. Graphics are repainted only on input or status changes.
// The worker owns staging and process lifetime. Its only channel back here is
// an enum, polled while a wizard is running; no paths or PIDs cross into UI.
use crate::{
    PACKAGES,
    raster::Renderer,
    stage::{self, Fault, State},
    ui::{H, Hit, ResultAction, View, W},
};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, TryRecvError},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
            Gdi::*,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem},
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const POLL: usize = 7;
const MOUSE_LEAVE: u32 = 0x02a3;
const STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
const TITLE: *const u16 = w!("Orbit Installer 1.2.0");
const CLASS: *const u16 = w!("OrbitPackagePicker120");
struct App {
    view: View,
    renderer: Renderer,
    pressed: Option<Hit>,
    worker: Option<Receiver<State>>,
    dirty: bool,
}
impl App {
    fn new() -> Self {
        Self {
            view: View::new(PACKAGES),
            renderer: Renderer::new(),
            pressed: None,
            worker: None,
            dirty: true,
        }
    }
    fn check(&mut self) -> (bool, bool) {
        let Some(rx) = &self.worker else {
            return (false, true);
        };
        let mut changed = false;
        loop {
            let state = match rx.try_recv() {
                Ok(state) => state,
                Err(TryRecvError::Empty) => return (changed, false),
                Err(TryRecvError::Disconnected) => State::Error(Fault::Worker),
            };
            self.view.change_status(state);
            self.dirty = true;
            changed = true;
            if !state.busy() {
                self.worker = None;
                return (true, true);
            }
        }
    }
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
// Mutations do not borrow across calls into Windows, which can reenter wndproc.
fn app<T>(func: impl FnOnce(&mut App) -> T) -> T {
    APP.with_borrow_mut(|a| func(a.as_mut().expect("message loop lifetime")))
}
fn redraw(hwnd: HWND) {
    app(|a| a.dirty = true);
    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }
}
fn schedule(hwnd: HWND, idx: usize) {
    let (tx, rx) = mpsc::channel();
    if unsafe { SetTimer(hwnd, POLL, 120, None) } == 0 {
        app(|a| a.view.change_status(State::Error(Fault::Worker)));
        return;
    }
    let started = std::thread::Builder::new()
        .name("orbit-stage".into())
        .spawn(move || {
            let result = std::panic::catch_unwind(|| {
                stage::run(&PACKAGES[idx], |s| {
                    let _ = tx.send(s);
                })
            });
            let state = match result {
                Ok(Ok(())) => State::Closed,
                Ok(Err(f)) => State::Error(f),
                Err(_) => State::Error(Fault::Worker),
            };
            let _ = tx.send(state);
        });
    if started.is_ok() {
        app(|a| a.worker = Some(rx));
    } else {
        unsafe {
            KillTimer(hwnd, POLL);
        }
        app(|a| a.view.change_status(State::Error(Fault::Worker)));
    }
}
fn apply(hwnd: HWND, action: ResultAction) {
    match action {
        ResultAction::Open(i) => schedule(hwnd, i),
        ResultAction::Close => {
            unsafe {
                DestroyWindow(hwnd);
            }
            return;
        }
        ResultAction::None => (),
    }
    redraw(hwnd);
}
fn target(hwnd: HWND, l: LPARAM) -> Option<Hit> {
    let mut r = RECT::default();
    if unsafe { GetClientRect(hwnd, &mut r) } == 0 || r.right <= 0 || r.bottom <= 0 {
        return None;
    }
    let x = (l as i16) as f32 * W as f32 / r.right as f32;
    let y = ((l >> 16) as i16) as f32 * H as f32 / r.bottom as f32;
    app(|a| a.view.hit(egui::pos2(x, y)))
}
fn hover(hwnd: HWND, hit: Option<Hit>) {
    let changed = app(|a| {
        if a.view.hover == hit {
            return false;
        }
        a.view.hover = hit;
        true
    });
    if changed {
        redraw(hwnd)
    }
}
fn key(hwnd: HWND, k: u16) {
    let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
    let action = app(|a| {
        // Do not let a keyboard selection between mouse-down and
        // mouse-up redirect an in-flight click to a different package.
        a.pressed = None;
        let v = &mut a.view;
        match k {
            VK_TAB => v.tab(shift),
            VK_UP | VK_LEFT => v.choose(v.selected.saturating_sub(1)),
            VK_DOWN | VK_RIGHT => v.choose(v.selected + 1),
            VK_PRIOR => return v.activate(Some(Hit::Previous)),
            VK_NEXT => return v.activate(Some(Hit::Next)),
            VK_HOME => v.choose(0),
            VK_END => v.choose(v.packages.len() - 1),
            VK_RETURN | VK_SPACE => return v.activate(v.focus),
            VK_ESCAPE => return v.escape(),
            _ => (),
        }
        ResultAction::None
    });
    apply(hwnd, action);
}

fn paint(hwnd: HWND) {
    // GDI expects BGRA rows, top down. The CPU framebuffer is preallocated
    // and retained until GetMessageW exits. GDI consumes it synchronously.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        if !dc.is_null() && r.right > 0 && r.bottom > 0 {
            let bits = app(|a| {
                if a.dirty {
                    a.renderer.render(&a.view);
                    a.dirty = false;
                }
                a.renderer.pixels.as_ptr()
            });
            let bitmap = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: W as i32,
                    biHeight: -(H as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            SetStretchBltMode(dc, HALFTONE);
            SetBrushOrgEx(dc, 0, 0, null_mut());
            StretchDIBits(
                dc,
                0,
                0,
                r.right,
                r.bottom,
                0,
                0,
                W as i32,
                H as i32,
                bits.cast(),
                &bitmap,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
        EndPaint(hwnd, &ps);
    }
}
fn dimensions(work: RECT, dpi: u32) -> (i32, i32) {
    let mut frame = RECT::default();
    unsafe {
        AdjustWindowRectExForDpi(&mut frame, STYLE, 0, 0, dpi);
    }
    let border_x = frame.right - frame.left;
    let border_y = frame.bottom - frame.top;
    let max_w = work.right - work.left - border_x - 24;
    let max_h = work.bottom - work.top - border_y - 24;
    let scale = (dpi as f32 / 96.)
        .min(max_w as f32 / W as f32)
        .min(max_h as f32 / H as f32)
        .max(0.1);
    (
        (W as f32 * scale).round() as i32 + border_x,
        (H as f32 * scale).round() as i32 + border_y,
    )
}
fn work_area() -> RECT {
    let mut work = RECT::default();
    if unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) } == 0 {
        work.right = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        work.bottom = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    }
    work
}
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // All pointer-bearing messages used below are the standard Win32 messages.
    unsafe {
        match msg {
            WM_PAINT => paint(hwnd),
            WM_ERASEBKGND => return 1,
            WM_MOUSEMOVE => {
                let hit = target(hwnd, l);
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                SetCursor(LoadCursorW(
                    null_mut(),
                    if hit.is_some() { IDC_HAND } else { IDC_ARROW },
                ));
                hover(hwnd, hit);
            }
            MOUSE_LEAVE => hover(hwnd, None),
            WM_LBUTTONDOWN => {
                let hit = target(hwnd, l);
                app(|a| a.pressed = hit);
                if hit.is_some() {
                    SetCapture(hwnd);
                }
            }
            WM_LBUTTONUP => {
                let hit = target(hwnd, l);
                let pressed = app(|a| a.pressed.take());
                if pressed.is_some() {
                    ReleaseCapture();
                    if hit == pressed {
                        let action = app(|a| a.view.activate(hit));
                        apply(hwnd, action);
                    }
                }
            }
            WM_MOUSEWHEEL => {
                let delta = (w >> 16) as i16;
                if delta != 0 && app(|a| a.pressed.is_none() && a.view.wheel(delta)) {
                    redraw(hwnd);
                }
            }
            WM_CAPTURECHANGED => app(|a| a.pressed = None),
            WM_KEYDOWN => {
                if l & (1 << 30) == 0 {
                    key(hwnd, w as u16);
                }
            }
            WM_TIMER if w == POLL => {
                let (changed, done) = app(App::check);
                if done {
                    KillTimer(hwnd, POLL);
                }
                if changed {
                    redraw(hwnd);
                }
            }
            WM_DPICHANGED if l != 0 => {
                let rc = *(l as *const RECT);
                let mut mi = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let monitor = MonitorFromRect(&rc, MONITOR_DEFAULTTONEAREST);
                let work = if GetMonitorInfoW(monitor, &mut mi) != 0 {
                    mi.rcWork
                } else {
                    work_area()
                };
                let (width, height) = dimensions(work, (w as u32 & 0xffff).max(1));
                let x = rc.left.min(work.right - width).max(work.left);
                let y = rc.top.min(work.bottom - height).max(work.top);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    x,
                    y,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                redraw(hwnd);
            }
            WM_CLOSE => apply(hwnd, app(|a| a.view.escape())),
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
        0
    }
}
// Do not inherit an elevated shell token. Embedded user installers should never
// run with more rights than they requested, even after "Run as administrator".
fn standard_user() -> bool {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut info = TOKEN_ELEVATION::default();
        let mut returned = 0;
        let size = size_of::<TOKEN_ELEVATION>() as u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&raw mut info).cast(),
            size,
            &mut returned,
        );
        CloseHandle(token);
        ok != 0 && returned == size && info.TokenIsElevated == 0
    }
}
pub fn open() {
    if !standard_user() {
        unsafe {
            MessageBoxW(
                null_mut(),
                w!("Запустите Orbit Installer обычным двойным щелчком, без прав администратора."),
                TITLE,
                MB_OK | MB_ICONWARNING,
            );
        }
        return;
    }
    APP.with_borrow_mut(|a| *a = Some(App::new()));
    // All window handles belong to this UI thread. The loader owns class resources.
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            hInstance: instance,
            lpszClassName: CLASS,
            lpfnWndProc: Some(wndproc),
            hIcon: LoadIconW(instance, 1usize as *const u16),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        let work = work_area();
        let (width, height) = dimensions(work, GetDpiForSystem());
        let x = work.left + (work.right - work.left - width) / 2;
        let y = work.top + (work.bottom - work.top - height) / 2;
        let hwnd = if RegisterClassW(&class) == 0 {
            null_mut()
        } else {
            CreateWindowExW(
                0,
                CLASS,
                TITLE,
                STYLE,
                x,
                y,
                width,
                height,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        if hwnd.is_null() {
            MessageBoxW(
                null_mut(),
                w!("Не удалось открыть Orbit Installer."),
                TITLE,
                MB_OK | MB_ICONERROR,
            );
        } else {
            for (field, val) in [
                (DWMWA_USE_IMMERSIVE_DARK_MODE, 1u32),
                (DWMWA_CAPTION_COLOR, 0x001b1412),
            ] {
                DwmSetWindowAttribute(hwnd, field as u32, (&raw const val).cast(), 4);
            }
            ShowWindow(hwnd, SW_SHOWNORMAL);
            UpdateWindow(hwnd);
            let mut message = MSG::default();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        UnregisterClassW(CLASS, instance);
    }
    APP.with_borrow_mut(|a| *a = None);
}
