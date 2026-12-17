//! MODULE: src/ui/tray.rs
//! OWNS: Zero-dependency native Windows System Tray (`Shell_NotifyIconW`) + non-Windows no-op stub.
//! DEPENDS_ON: workers::WakeFn, std
//! INVARIANTS: Clean NIM_DELETE on Drop; non-Windows compiles a zero-overhead stub (`is_active() == false`).
//! TESTS: tests/arch_guards.rs

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum TrayEvent {
    ShowWindow,
    OpenFrontend,
    SoftUnload,
    StopAll,
    Quit,
    #[cfg(feature = "plus")]
    LanStandby,
    #[cfg(feature = "plus")]
    LanPeer,
    #[cfg(feature = "plus")]
    LanRpc,
}

#[cfg(windows)]
mod imp {
    use super::TrayEvent;
    use crate::workers::WakeFn;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::thread::{self, JoinHandle};

    const WM_TRAY_ICON: u32 = 0x0401;
    const WM_TRAY_EXIT: u32 = 0x0402;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONUP: u32 = 0x0205;
    const NIM_ADD: u32 = 0;
    const NIM_DELETE: u32 = 2;
    const NIF_FLAGS: u32 = 0x07; // NIF_MESSAGE | NIF_ICON | NIF_TIP
    const MF_STRING: u32 = 0;
    const MF_GRAYED: u32 = 1;
    const MF_SEPARATOR: u32 = 0x0800;
    const TPM_FLAGS: u32 = 0x0102; // TPM_RIGHTBUTTON | TPM_RETURNCMD
    const IMAGE_ICON: u32 = 1;
    const LR_DEFAULTSIZE: u32 = 0x0040;
    const IDI_APPLICATION: *const u16 = 32512usize as *const u16;
    const HWND_MESSAGE: *mut c_void = (-3isize) as *mut c_void;

    const CMD_SHOW: usize = 1001;
    const CMD_FRONTEND: usize = 1002;
    const CMD_SOFT_UNLOAD: usize = 1003;
    const CMD_STOP_ALL: usize = 1004;
    const CMD_QUIT: usize = 1005;
    #[cfg(feature = "plus")]
    const CMD_LAN_STANDBY: usize = 1010;
    #[cfg(feature = "plus")]
    const CMD_LAN_PEER: usize = 1011;
    #[cfg(feature = "plus")]
    const CMD_LAN_RPC: usize = 1012;

    #[allow(dead_code)]
    #[repr(C)]
    struct Point { x: i32, y: i32 }

    #[allow(dead_code)]
    #[repr(C)]
    struct Msg { hwnd: *mut c_void, message: u32, w_param: usize, l_param: isize, time: u32, pt: Point, l_priv: u32 }

    #[allow(dead_code)]
    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
        cb_cls: i32,
        cb_wnd: i32,
        h_inst: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        h_bg: *mut c_void,
        menu: *const u16,
        class_name: *const u16,
    }

    #[allow(dead_code)]
    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32, h_wnd: *mut c_void, u_id: u32, u_flags: u32, u_cb_msg: u32,
        h_icon: *mut c_void, sz_tip: [u16; 128], dw_state: u32, dw_mask: u32,
        sz_info: [u16; 256], u_ver: u32, sz_title: [u16; 64], dw_info: u32,
        guid: [u8; 16], h_balloon: *mut c_void,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetModuleHandleW(name: *const u16) -> *mut c_void; }
    #[link(name = "shell32")]
    unsafe extern "system" { fn Shell_NotifyIconW(msg: u32, data: *mut NotifyIconDataW) -> i32; }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(wc: *const WndClassW) -> u16;
        fn CreateWindowExW(ex: u32, cls: *const u16, name: *const u16, st: u32, x: i32, y: i32, w: i32, h: i32, p: *mut c_void, m: *mut c_void, i: *mut c_void, l: *mut c_void) -> *mut c_void;
        fn DestroyWindow(hwnd: *mut c_void) -> i32;
        fn DefWindowProcW(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostQuitMessage(code: i32);
        fn PostMessageW(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> i32;
        fn LoadImageW(i: *mut c_void, n: *const u16, k: u32, cx: i32, cy: i32, f: u32) -> *mut c_void;
        fn LoadIconW(i: *mut c_void, n: *const u16) -> *mut c_void;
        fn CreatePopupMenu() -> *mut c_void;
        fn AppendMenuW(m: *mut c_void, f: u32, id: usize, txt: *const u16) -> i32;
        fn TrackPopupMenu(m: *mut c_void, f: u32, x: i32, y: i32, r: i32, h: *mut c_void, rc: *const c_void) -> i32;
        fn DestroyMenu(m: *mut c_void) -> i32;
        fn GetCursorPos(pt: *mut Point) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    }

    #[allow(dead_code)]
    #[derive(Clone, Default)]
    struct SecondaryMenu { online: bool, label: String, rpc_locked: bool }

    struct CallbackCtx { tx: Sender<TrayEvent>, wake: Option<WakeFn>, sec: Arc<Mutex<SecondaryMenu>> }
    static CB_CTX: OnceLock<Mutex<Option<CallbackCtx>>> = OnceLock::new();

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

    fn emit_event(ev: TrayEvent) {
        if let Ok(g) = CB_CTX.get_or_init(|| Mutex::new(None)).lock()
            && let Some(ctx) = g.as_ref()
        {
            let _ = ctx.tx.send(ev);
            if let Some(cb) = &ctx.wake { cb(); }
        }
    }

    fn show_context_menu(hwnd: *mut c_void) {
        let sec = CB_CTX.get_or_init(|| Mutex::new(None)).lock().ok()
            .and_then(|g| g.as_ref().and_then(|c| c.sec.lock().ok().map(|s| s.clone())))
            .unwrap_or_default();
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() { return; }
            let add = |f: u32, id: usize, txt: &str| { let w = wide(txt); AppendMenuW(menu, f, id, w.as_ptr()); };
            add(MF_STRING, CMD_SHOW, "Show AI Control Center");
            add(MF_STRING, CMD_FRONTEND, "Open Frontend in Browser");
            add(MF_STRING, CMD_SOFT_UNLOAD, "Soft Unload VRAM (llama-swap)");
            #[cfg(feature = "plus")]
            if sec.online {
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                let lbl = if sec.label.trim().is_empty() { "Secondary" } else { sec.label.trim() };
                let f = if sec.rpc_locked { MF_STRING | MF_GRAYED } else { MF_STRING };
                add(f, CMD_LAN_STANDBY, &format!("{lbl}: Standby"));
                add(f, CMD_LAN_PEER, &format!("{lbl}: Peer Mode"));
                add(MF_STRING, CMD_LAN_RPC, &format!("{lbl}: RPC Mode"));
            }
            #[cfg(not(feature = "plus"))]
            let _ = (&sec, MF_GRAYED);
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            add(MF_STRING, CMD_STOP_ALL, "Stop All Services");
            add(MF_STRING, CMD_QUIT, "Quit AI Control Center");

            let mut pt = Point { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(menu, TPM_FLAGS, pt.x, pt.y, 0, hwnd, std::ptr::null()) as usize;
            PostMessageW(hwnd, 0, 0, 0);
            DestroyMenu(menu);

            match cmd {
                CMD_SHOW => emit_event(TrayEvent::ShowWindow),
                CMD_FRONTEND => emit_event(TrayEvent::OpenFrontend),
                CMD_SOFT_UNLOAD => emit_event(TrayEvent::SoftUnload),
                CMD_STOP_ALL => emit_event(TrayEvent::StopAll),
                CMD_QUIT => emit_event(TrayEvent::Quit),
                #[cfg(feature = "plus")]
                CMD_LAN_STANDBY => emit_event(TrayEvent::LanStandby),
                #[cfg(feature = "plus")]
                CMD_LAN_PEER => emit_event(TrayEvent::LanPeer),
                #[cfg(feature = "plus")]
                CMD_LAN_RPC => emit_event(TrayEvent::LanRpc),
                _ => {}
            }
        }
    }

    unsafe extern "system" fn wnd_proc(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> isize {
        if msg == WM_TRAY_EXIT { unsafe { PostQuitMessage(0); } return 0; }
        if msg == WM_TRAY_ICON {
            let ev = (l as u32) & 0xFFFF;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK { emit_event(TrayEvent::ShowWindow); return 0; }
            if ev == WM_RBUTTONUP { show_context_menu(hwnd); return 0; }
        }
        unsafe { DefWindowProcW(hwnd, msg, w, l) }
    }

    pub struct TrayController {
        rx: Receiver<TrayEvent>,
        hwnd: Arc<AtomicUsize>,
        active: Arc<AtomicBool>,
        #[allow(dead_code)]
        sec: Arc<Mutex<SecondaryMenu>>,
        handle: Option<JoinHandle<()>>,
    }

    impl TrayController {
        pub fn start(tooltip: &str, wake: Option<WakeFn>) -> Self {
            let (tx, rx) = mpsc::channel();
            let hwnd_cell = Arc::new(AtomicUsize::new(0));
            let active = Arc::new(AtomicBool::new(false));
            let sec = Arc::new(Mutex::new(SecondaryMenu::default()));
            if let Ok(mut g) = CB_CTX.get_or_init(|| Mutex::new(None)).lock() {
                *g = Some(CallbackCtx { tx, wake, sec: sec.clone() });
            }
            let (tip_s, hw_c, act_c) = (tooltip.to_string(), hwnd_cell.clone(), active.clone());
            let handle = thread::spawn(move || unsafe {
                let h_inst = GetModuleHandleW(std::ptr::null());
                let cls = wide("AiControlCenterTrayClass");
                let wc = WndClassW {
                    style: 0, lpfn_wnd_proc: wnd_proc, cb_cls: 0, cb_wnd: 0, h_inst,
                    h_icon: std::ptr::null_mut(), h_cursor: std::ptr::null_mut(),
                    h_bg: std::ptr::null_mut(), menu: std::ptr::null(), class_name: cls.as_ptr(),
                };
                let _ = RegisterClassW(&wc);
                let hwnd = CreateWindowExW(0, cls.as_ptr(), cls.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), h_inst, std::ptr::null_mut());
                if hwnd.is_null() { return; }
                hw_c.store(hwnd as usize, Ordering::SeqCst);

                let mut icon = LoadImageW(h_inst, std::ptr::without_provenance::<u16>(1), IMAGE_ICON, 0, 0, LR_DEFAULTSIZE);
                if icon.is_null() { icon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION); }

                let mut nid: NotifyIconDataW = std::mem::zeroed();
                nid.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
                nid.h_wnd = hwnd;
                nid.u_id = 1;
                nid.u_flags = NIF_FLAGS;
                nid.u_cb_msg = WM_TRAY_ICON;
                nid.h_icon = icon;
                for (dst, src) in nid.sz_tip.iter_mut().zip(tip_s.encode_utf16().take(127)) { *dst = src; }
                if Shell_NotifyIconW(NIM_ADD, &mut nid) != 0 { act_c.store(true, Ordering::SeqCst); }

                let mut msg: Msg = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let _ = Shell_NotifyIconW(NIM_DELETE, &mut nid);
                act_c.store(false, Ordering::SeqCst);
                let _ = DestroyWindow(hwnd);
            });
            Self { rx, hwnd: hwnd_cell, active, sec, handle: Some(handle) }
        }

        pub fn is_active(&self) -> bool { self.active.load(Ordering::SeqCst) }

        #[allow(dead_code)]
        pub fn set_secondary_state(&self, online: bool, label: &str, rpc_locked: bool) {
            if let Ok(mut s) = self.sec.lock() {
                s.online = online;
                if s.label != label { s.label = label.to_string(); }
                s.rpc_locked = rpc_locked;
            }
        }

        pub fn drain_events(&self) -> Vec<TrayEvent> {
            let mut out = Vec::new();
            while let Ok(ev) = self.rx.try_recv() { out.push(ev); }
            out
        }
    }

    impl Drop for TrayController {
        fn drop(&mut self) {
            let raw = self.hwnd.swap(0, Ordering::SeqCst);
            if raw != 0 { unsafe { PostMessageW(raw as *mut c_void, WM_TRAY_EXIT, 0, 0); } }
            if let Some(h) = self.handle.take() { let _ = h.join(); }
            if let Ok(mut g) = CB_CTX.get_or_init(|| Mutex::new(None)).lock() { *g = None; }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TrayEvent;
    use crate::workers::WakeFn;
    pub struct TrayController;
    impl TrayController {
        pub fn start(_tooltip: &str, _wake: Option<WakeFn>) -> Self { Self }
        pub fn is_active(&self) -> bool { false }
        #[allow(dead_code)]
        pub fn set_secondary_state(&self, _online: bool, _label: &str, _rpc_locked: bool) {}
        pub fn drain_events(&self) -> Vec<TrayEvent> { Vec::new() }
    }
}

pub use imp::TrayController;