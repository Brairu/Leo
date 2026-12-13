//! Host nativo Windows (Win32) para o Leo:
//! - Janela transparente UpdateLayeredWindow (60 FPS ativo / 15 FPS modo_casa)
//! - Balão de pensamento flutuante + Janela de Chat nativa
//! - Painel Monitor Neural (SNN 470 neurônios, IA Ollama/GGUF, Visão/OCR, Casa e Logs)
//! - Ícone na bandeja do sistema (System Tray) + Atalhos globais

#![cfg(windows)]

use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use rand::SeedableRng;
use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DeleteDC, DeleteObject,
    SelectObject, SetBkColor, SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HBRUSH, HDC, HFONT, HGDIOBJ,
    RGBQUAD,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_SHIFT, VK_RETURN,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallWindowProcW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetClientRect,
    GetCursorPos, GetMessageW, GetParent, GetWindowTextW, ICONINFO, KillTimer, LoadCursorW,
    MessageBoxW, MoveWindow, PostMessageW, PostQuitMessage, RegisterClassExW, SendMessageW,
    SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    TrackPopupMenuEx, TranslateMessage, UpdateLayeredWindow, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW,
    ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, GWLP_WNDPROC, HWND_TOPMOST,
    IDC_ARROW, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MF_SEPARATOR, MF_STRING,
    MSG, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, ULW_ALPHA, WM_APP, WM_CHAR, WM_CLOSE, WM_COMMAND,
    WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP, WM_SETFONT,
    WM_TIMER, WNDCLASSEXW, WNDPROC, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPED, WS_POPUP, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::autonomy::{
    execute_confirmed, generate_offline_artifact, list_home_files, parse_ai_artifact,
    validate_and_describe, write_sandboxed_file, AssistantProposal, ProducedFile, WorkspaceConfig,
};
use crate::avatar::{
    render_thought_bubble, LeoAvatar, AVATAR_FOOT_PADDING, AVATAR_HEIGHT, AVATAR_WIDTH,
};
use crate::brain::cfg::CfgSpeaker;
use crate::brain::{
    extract_facts_pt, generate_reply, list_ollama_models, CognitiveEngine, DoubleDqnAgent,
    FullCognitiveContext, InteractionKind, LlmBackendKind, LlmConfig, OperatingMode,
    UserStateObservation,
};
use crate::desktop::ball_win::BallWindow;
use crate::desktop::media_win::{query_media_info, send_media_command, MediaCommand, MediaInfo};
use crate::desktop::monitor_win::{drain_monitor_actions, MonitorAction, MonitorWindow};
use crate::desktop::vision_win::{
    capture_screen_square, get_foreground_window_hwnd_and_rect, get_foreground_window_info,
    get_valid_window_rect, is_foreground_fullscreen, run_windows_ocr,
};
use crate::logging::{AppLogger, LogCategory};
use crate::perception::{
    categorize_activity, compute_change_score, compute_interest_rect, compute_window_perch,
    detect_text_regions, detect_visual_anomaly, redact_text, PerchSurface, PrivacyGuard,
    VisionConfig, VisionSnapshot, VisualAttentionTracker,
};
use crate::storage::MemoryDb;

const TIMER_TICK_ID: usize = 1;
const WM_TRAY_ICON: u32 = WM_APP + 1;
const EM_SETSEL: u32 = 0x00B1;
const EM_SCROLLCARET: u32 = 0x00B7;
const HOTKEY_PRIVACY_ID: i32 = 1001;
const HOTKEY_EXIT_ID: i32 = 1002;

const CMD_MONITOR: usize = 2000;
const CMD_CHAT: usize = 2001;
const CMD_PET: usize = 2002;
const CMD_POKE: usize = 2003;
const CMD_TOGGLE_MODE: usize = 2004;
const CMD_TOGGLE_VISION: usize = 2005;
const CMD_MEMORIES: usize = 2006;
const CMD_CENTER: usize = 2007;
const CMD_QUIT: usize = 2008;
const CMD_TOGGLE_PERCH: usize = 2009;
const CMD_TOGGLE_BALL: usize = 2010;
const CMD_MEDIA_TOGGLE: usize = 2011;
const CMD_MEDIA_NEXT: usize = 2012;
const CMD_ASSISTANT_NOTEPAD: usize = 2013;
const IDYES: i32 = 6;

const CHAT_ID_HISTORY: i32 = 3001;
const CHAT_ID_INPUT: i32 = 3002;
const CHAT_ID_SEND: i32 = 3003;
const CHAT_ID_PET: i32 = 3004;
const CHAT_ID_POKE: i32 = 3005;
const CHAT_ID_GOOD: i32 = 3006;
const CHAT_ID_BAD: i32 = 3007;

enum WorkerResult {
    ChatReply {
        reply: String,
        source: String,
        elapsed_ms: u64,
        error: Option<String>,
    },
    VisionReady(VisionSnapshot),
    OllamaModels(Result<Vec<String>, String>),
    ProducedArtifact(Result<ProducedFile, String>, String),
    MediaUpdated(MediaInfo),
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn avatar_ground_y(wa: RECT) -> f32 {
    (wa.bottom - AVATAR_HEIGHT as i32 + AVATAR_FOOT_PADDING).max(wa.top) as f32
}

fn work_area() -> RECT {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 720,
    };
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut rc as *mut RECT as *mut _,
            0,
        );
    }
    rc
}

struct LayeredSurface {
    hdc: HDC,
    hbmp: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
    width: u32,
    height: u32,
}

impl LayeredSurface {
    fn new(width: u32, height: u32) -> Option<Self> {
        unsafe {
            let hdc = CreateCompatibleDC(null_mut());
            if hdc.is_null() {
                return None;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32),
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
            if hbmp.is_null() || bits.is_null() {
                DeleteDC(hdc);
                return None;
            }
            let old_obj = SelectObject(hdc, hbmp);
            Some(Self {
                hdc,
                hbmp,
                old_obj,
                bits: bits as *mut u8,
                width,
                height,
            })
        }
    }

    fn blit_pixmap(&mut self, pixmap: &Pixmap) {
        let count = (self.width as usize) * (self.height as usize);
        let src = pixmap.data();
        unsafe {
            let dst = std::slice::from_raw_parts_mut(self.bits, count * 4);
            for i in 0..count {
                let o = i * 4;
                dst[o] = src[o + 2];
                dst[o + 1] = src[o + 1];
                dst[o + 2] = src[o];
                dst[o + 3] = src[o + 3];
            }
        }
    }
}

impl Drop for LayeredSurface {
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

fn push_layered(hwnd: HWND, surface: &LayeredSurface, x: i32, y: i32, alpha: u8) {
    let pt_dst = POINT { x, y };
    let size = SIZE {
        cx: surface.width as i32,
        cy: surface.height as i32,
    };
    let pt_src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: alpha,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    unsafe {
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &pt_dst,
            &size,
            surface.hdc,
            &pt_src,
            0,
            &blend,
            ULW_ALPHA,
        );
    }
}

struct AppState {
    engine: CognitiveEngine,
    privacy: PrivacyGuard,
    db: Option<MemoryDb>,
    logger: AppLogger,
    llm_config: LlmConfig,
    vision_config: VisionConfig,
    workspace_config: WorkspaceConfig,

    avatar: LeoAvatar,
    pixmap: Pixmap,
    avatar_surface: Option<LayeredSurface>,
    avatar_hwnd: HWND,

    bubble_hwnd: HWND,
    bubble_surface: Option<LayeredSurface>,
    bubble_hide_at: Option<Instant>,

    chat_hwnd: HWND,
    chat_history_hwnd: HWND,
    chat_input_hwnd: HWND,
    chat_log: String,
    recent_chat: Vec<(String, String)>,
    dark_bg_brush: HBRUSH,
    dark_card_brush: HBRUSH,
    ui_font: HFONT,

    monitor: MonitorWindow,
    ball: BallWindow,
    worker_tx: Sender<WorkerResult>,
    worker_rx: Receiver<WorkerResult>,

    vision_busy: bool,
    vision_tick_counter: u32,
    vision_slot_index: usize,
    last_vision: Option<VisionSnapshot>,
    last_crop_rgba: Vec<u8>,
    attention_tracker: VisualAttentionTracker,
    last_anomaly_comment: Instant,

    chat_busy: bool,
    production_busy: bool,
    last_production_at: Instant,
    production_seq: u64,
    last_produced: Option<ProducedFile>,

    tray_icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
    timer_ms: u32,
    monitor_frame_div: u32,
    hidden_by_fullscreen: bool,
    fullscreen_check_div: u32,

    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    on_ground: bool,
    ground_y: f32,
    dragging: bool,
    drag_start_cursor: POINT,
    drag_start_win: (f32, f32),
    drag_moved: bool,

    patrol_dir: f32,
    patrol_timer: f32,
    perch_enabled: bool,
    perched_hwnd: isize,
    perch_surface: Option<PerchSurface>,
    media_info: MediaInfo,
    media_poll_busy: bool,
    last_media_poll: Instant,
    last_tick: Instant,
    last_save: Instant,
    last_window_category: String,
    sleep_consolidated: bool,
    last_rl_eval: Instant,
    pending_organize_dir: Option<String>,
}

thread_local! {
    static APP_STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
    static CHAT_CARD_BRUSH: Cell<HBRUSH> = const { Cell::new(null_mut()) };
    static CHAT_INPUT_ORIG_PROC: Cell<isize> = const { Cell::new(0) };
}

impl AppState {
    fn build_full_context(&self) -> FullCognitiveContext {
        self.build_full_context_for_query(None)
    }

    fn build_full_context_for_query(&self, query: Option<&str>) -> FullCognitiveContext {
        let pad = self.engine.pad.snapshot();
        let mut memories: Vec<String> = self
            .db
            .as_ref()
            .and_then(|d| d.list_memories(4, None).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|m| m.summary)
            .collect();
        if let Some(q) = query {
            if let Some(ref d) = self.db {
                if let Ok(hits) = d.search_memories_hybrid(q, 3) {
                    for h in hits {
                        if !memories.contains(&h.summary) {
                            memories.push(h.summary);
                        }
                    }
                }
            }
        }
        let known_facts = self
            .db
            .as_ref()
            .and_then(|d| d.list_consistent_facts(8).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|f| f.format_human())
            .collect();
        let home_files = if !self.workspace_config.home_dir.trim().is_empty() {
            list_home_files(Path::new(self.workspace_config.home_dir.trim()))
        } else {
            Vec::new()
        };

        let (window_category, ocr_text, vision_focus) = match &self.last_vision {
            Some(v) => (
                v.app_category.clone(),
                v.ocr_text.clone(),
                v.focus_label.clone(),
            ),
            None => ("idle".to_string(), String::new(), "nenhum".to_string()),
        };

        FullCognitiveContext {
            emotion: pad.label.as_str().to_string(),
            pad,
            snn_dominant: self.engine.snn.dominant_output_state().to_string(),
            energia: self.engine.energia,
            estimulo: self.engine.estimulo,
            social: self.engine.social,
            seguranca: self.engine.seguranca,
            genome: self.engine.genome.clone(),
            mode: self.engine.mode.as_str().to_string(),
            goap_goal: self.engine.current_goal.map(str::to_string),
            goap_action: self.engine.current_action.map(str::to_string),
            window_category,
            ocr_text,
            vision_focus,
            recent_chat: self.recent_chat.clone(),
            recent_memories: memories,
            known_facts,
            home_files,
        }
    }

    fn clamp_to_work_area(&mut self) {
        let wa = work_area();
        let max_x = (wa.right - AVATAR_WIDTH as i32).max(wa.left) as f32;
        let max_y = avatar_ground_y(wa);
        self.x = self.x.clamp(wa.left as f32, max_x);
        self.y = self.y.clamp(wa.top as f32, max_y);
        self.ground_y = max_y;
    }

    fn move_to_corner(&mut self) {
        let wa = work_area();
        self.perched_hwnd = 0;
        self.perch_surface = None;
        self.x = (wa.right - AVATAR_WIDTH as i32 - 20).max(wa.left) as f32;
        self.ground_y = avatar_ground_y(wa);
        self.y = self.ground_y;
        self.vx = 0.0;
        self.vy = 0.0;
        self.on_ground = true;
    }

    fn show_bubble(&mut self, text: &str, duration_s: u64) {
        if self.engine.mode == OperatingMode::ModoCasa || text.trim().is_empty() {
            unsafe {
                ShowWindow(self.bubble_hwnd, SW_HIDE);
            }
            self.bubble_hide_at = None;
            return;
        }
        let pix = render_thought_bubble(text);
        let bw = pix.width();
        let bh = pix.height();
        let mut surf = LayeredSurface::new(bw, bh);
        if let Some(ref mut s) = surf {
            s.blit_pixmap(&pix);
            let wa = work_area();
            let bx = (self.x as i32 + (AVATAR_WIDTH as i32 - bw as i32) / 2)
                .clamp(wa.left + 8, (wa.right - bw as i32 - 8).max(wa.left + 8));
            let by = (self.y as i32 - bh as i32 + 12).max(wa.top + 8);
            push_layered(self.bubble_hwnd, s, bx, by, 255);
            unsafe {
                ShowWindow(self.bubble_hwnd, SW_SHOWNOACTIVATE);
                SetWindowPos(
                    self.bubble_hwnd,
                    HWND_TOPMOST,
                    bx,
                    by,
                    bw as i32,
                    bh as i32,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
        self.bubble_surface = surf;
        self.bubble_hide_at = Some(Instant::now() + Duration::from_secs(duration_s));
    }

    fn update_timer_cadence(&mut self) {
        let desired = if self.engine.mode == OperatingMode::Active {
            16
        } else {
            66
        };
        if desired != self.timer_ms && !self.avatar_hwnd.is_null() {
            self.timer_ms = desired;
            unsafe {
                KillTimer(self.avatar_hwnd, TIMER_TICK_ID);
                SetTimer(self.avatar_hwnd, TIMER_TICK_ID, desired, None);
            }
        }
    }

    fn record_interaction(&mut self, kind: InteractionKind, payload: Option<&str>) {
        if kind == InteractionKind::Poke {
            self.avatar.poke();
        } else if kind == InteractionKind::Pet {
            self.avatar.emit_hearts();
        }
        let outcome = self.engine.interact(kind, payload);
        if let Some(ref db) = self.db {
            let _ = db.add_memory("episodic", &outcome.memory_summary, outcome.pad);
        }

        if kind == InteractionKind::Text {
            if let Some(user_txt) = payload {
                let extracted = extract_facts_pt(user_txt);
                if !extracted.is_empty() {
                    for fact in &extracted {
                        if let Some(ref db) = self.db {
                            let _ = db.upsert_fact(fact);
                        }
                        self.logger.log(
                            LogCategory::Sistema,
                            format!("Fato aprendido: {}", fact.format_human()),
                        );
                    }
                }
                self.recent_chat.push(("Você".to_string(), user_txt.to_string()));
                if self.recent_chat.len() > 12 {
                    self.recent_chat.remove(0);
                }
                if self.llm_config.backend != LlmBackendKind::OfflineCfg && !self.chat_busy {
                    self.dispatch_chat_ai(user_txt.to_string(), outcome.reply.clone());
                    self.update_tray_tooltip();
                    return;
                }
            }
        }

        self.append_chat("Leo", &outcome.reply);
        self.show_bubble(&outcome.reply, 6);
        self.update_tray_tooltip();
    }

    fn dispatch_chat_ai(&mut self, user_message: String, fallback_reply: String) {
        self.chat_busy = true;
        self.monitor.set_ia_status("Status IA: Gerando resposta...");
        let ctx = self.build_full_context_for_query(Some(&user_message));
        let prompt = ctx.build_chat_prompt(&user_message);
        let cfg = self.llm_config.clone();
        let tx = self.worker_tx.clone();
        let logger = self.logger.clone();

        std::thread::spawn(move || {
            let res = match generate_reply(&cfg, &prompt) {
                Ok(r) => {
                    logger.log(
                        LogCategory::Ia,
                        format!("Resposta via {} em {}ms", r.source, r.elapsed_ms),
                    );
                    WorkerResult::ChatReply {
                        reply: r.text,
                        source: r.source,
                        elapsed_ms: r.elapsed_ms,
                        error: None,
                    }
                }
                Err(err) => {
                    logger.log(
                        LogCategory::Ia,
                        format!("Fallback CFG após erro da IA: {err}"),
                    );
                    WorkerResult::ChatReply {
                        reply: fallback_reply,
                        source: "Offline (CFG fallback)".to_string(),
                        elapsed_ms: 0,
                        error: Some(err),
                    }
                }
            };
            let _ = tx.send(res);
        });
    }

    fn dispatch_vision_capture(&mut self, manual_focus: bool) {
        if self.vision_busy || self.privacy.vision_paused || !self.vision_config.enabled {
            return;
        }
        self.vision_busy = true;
        let wa = work_area();
        let screen_rect = (wa.left, wa.top, wa.right, wa.bottom);
        let mut cur_pt = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut cur_pt);
        }
        let fg_info = get_foreground_window_info(&[self.avatar_hwnd, self.chat_hwnd, self.monitor.hwnd]);
        let (proc_name, title, win_rect) = match fg_info {
            Some((p, t, r)) => (p, t, Some(r)),
            None => (String::new(), String::new(), None),
        };
        let blocked = self.privacy.is_blocked(&proc_name, &title);
        let category = categorize_activity(&proc_name, &title).to_string();

        if blocked {
            self.vision_busy = false;
            let snap = VisionSnapshot {
                focus_label: "Protegido".to_string(),
                app_category: category,
                blocked_by_privacy: true,
                ..Default::default()
            };
            self.last_vision = Some(snap);
            self.logger
                .log(LogCategory::Visao, "Captura bloqueada pelo PrivacyGuard");
            return;
        }

        let ((rx, ry, rw, rh), focus_label) = compute_interest_rect(
            self.vision_config.focus_mode,
            self.vision_slot_index,
            self.vision_config.square_size,
            (cur_pt.x, cur_pt.y),
            win_rect,
            screen_rect,
        );

        let target_cx = (rx + rw as i32 / 2) as f32;
        let target_cy = (ry + rh as i32 / 2) as f32;
        self.avatar.glance_at(
            target_cx,
            target_cy,
            if manual_focus { 1.8 } else { 1.2 },
            manual_focus,
        );

        let prev_rgba = self.last_crop_rgba.clone();
        let tx = self.worker_tx.clone();
        let logger = self.logger.clone();

        std::thread::spawn(move || {
            let start = Instant::now();
            if let Some((rgba, cw, ch)) = capture_screen_square(rx, ry, rw) {
                let change_score = compute_change_score(&prev_rgba, &rgba);
                let (ocr_text, redactions) = match run_windows_ocr(&rgba, cw, ch) {
                    Ok(res) => res,
                    Err(e) => {
                        logger.log(LogCategory::Visao, format!("Erro OCR: {e}"));
                        (String::new(), 0)
                    }
                };
                let latency_ms = start.elapsed().as_millis() as u64;
                let regions = detect_text_regions(&rgba, cw, ch);
                let anomaly = detect_visual_anomaly(&ocr_text);
                let preview_ocr: String = ocr_text.chars().take(80).collect();
                logger.log(
                    LogCategory::Visao,
                    format!(
                        "OCR [{focus_label}] ({cw}x{ch}, {latency_ms}ms, SoM={}, mudança {:.0}%): \"{}\"",
                        regions.len(),
                        change_score * 100.0,
                        preview_ocr.replace('\n', " ")
                    ),
                );
                let _ = tx.send(WorkerResult::VisionReady(VisionSnapshot {
                    crop_rgba: rgba,
                    crop_w: cw,
                    crop_h: ch,
                    screen_rect: (rx, ry, cw, ch),
                    focus_label: focus_label.to_string(),
                    change_score,
                    ocr_text,
                    redactions,
                    ocr_engine: "Windows.Media.Ocr".to_string(),
                    latency_ms,
                    app_category: category,
                    blocked_by_privacy: false,
                    regions,
                    prediction_error: 0.0,
                    anomaly,
                }));
            } else {
                let _ = tx.send(WorkerResult::VisionReady(VisionSnapshot {
                    focus_label: focus_label.to_string(),
                    app_category: category,
                    ..Default::default()
                }));
            }
        });
    }

    fn dispatch_produce_artifact(&mut self, manual: bool) {
        if self.production_busy {
            return;
        }
        let dir_str = self.workspace_config.home_dir.trim().to_string();
        if dir_str.is_empty() || !Path::new(&dir_str).is_dir() {
            if manual {
                self.logger.log(
                    LogCategory::Casa,
                    "Defina uma pasta Casa válida antes de produzir arquivos.",
                );
                self.show_bubble("Escolha minha pasta Casa no Monitor primeiro!", 5);
            }
            return;
        }

        self.production_busy = true;
        self.production_seq += 1;
        let seq = self.production_seq;
        let ctx = self.build_full_context();
        let cfg = self.llm_config.clone();
        let tx = self.worker_tx.clone();
        let logger = self.logger.clone();

        std::thread::spawn(move || {
            let (raw_name, raw_body, used_source) = if cfg.backend != LlmBackendKind::OfflineCfg {
                let prompt = ctx.build_autonomous_work_prompt();
                match generate_reply(&cfg, &prompt) {
                    Ok(resp) => {
                        let (n, b) = parse_ai_artifact(&resp.text, &format!("obra_leo_{seq}"));
                        (n, b, resp.source)
                    }
                    Err(e) => {
                        logger.log(
                            LogCategory::Casa,
                            format!("IA indisponível na Casa ({e}); usando gerador offline"),
                        );
                        let (n, b) = generate_offline_artifact(&ctx, seq);
                        (n, b, "Offline criativo".to_string())
                    }
                }
            } else {
                let (n, b) = generate_offline_artifact(&ctx, seq);
                (n, b, "Offline criativo".to_string())
            };

            let res = write_sandboxed_file(Path::new(&dir_str), &raw_name, &raw_body);
            let _ = tx.send(WorkerResult::ProducedArtifact(res, used_source));
        });
    }

    fn process_worker_results(&mut self) {
        while let Ok(item) = self.worker_rx.try_recv() {
            match item {
                WorkerResult::ChatReply {
                    reply,
                    source,
                    elapsed_ms,
                    error,
                } => {
                    self.chat_busy = false;
                    let status_msg = if error.is_some() {
                        format!("Status IA: {source}")
                    } else {
                        format!("Status IA: {source} ({elapsed_ms}ms)")
                    };
                    self.monitor.set_ia_status(&status_msg);
                    self.append_chat("Leo", &reply);
                    self.show_bubble(&reply, 7);
                    if let Some(ref db) = self.db {
                        let _ = db.add_memory("episodic", &format!("Leo respondeu: {reply}"), self.engine.pad.snapshot());
                    }
                }
                WorkerResult::VisionReady(mut snap) => {
                    self.vision_busy = false;
                    if !snap.crop_rgba.is_empty() {
                        self.last_crop_rgba = snap.crop_rgba.clone();
                    }
                    let (scored, pred_err) = self.attention_tracker.evaluate(
                        std::mem::take(&mut snap.regions),
                        snap.change_score,
                        &snap.app_category,
                    );
                    snap.regions = scored;
                    snap.prediction_error = pred_err;
                    if pred_err > 0.02 {
                        self.engine.snn.inject(&[17, 18, 19, 20], (pred_err * 2.5).min(1.2));
                        self.engine.estimulo = (self.engine.estimulo + pred_err * 0.25).clamp(0.0, 1.0);
                    }
                    if let Some(ref anom) = snap.anomaly {
                        let now = Instant::now();
                        if now.duration_since(self.last_anomaly_comment) >= Duration::from_secs(45) {
                            self.last_anomaly_comment = now;
                            self.logger
                                .log(LogCategory::Visao, format!("Anomalia visual: {anom}"));
                            if self.engine.mode != OperatingMode::ModoCasa
                                && self.engine.last_availability.should_speak_spontaneously()
                            {
                                self.show_bubble(&format!("Ei, vi um erro na tela: {anom}"), 6);
                            }
                        }
                    }
                    if snap.app_category != self.last_window_category {
                        if let Some(ref db) = self.db {
                            let _ = db.record_world_transition(
                                &self.last_window_category,
                                "switch_window",
                                &snap.app_category,
                            );
                        }
                        self.last_window_category = snap.app_category.clone();
                    }
                    self.last_vision = Some(snap);
                }
                WorkerResult::MediaUpdated(info) => {
                    self.media_poll_busy = false;
                    self.avatar.music_playing = info.is_playing;
                    self.media_info = info;
                }
                WorkerResult::OllamaModels(res) => match res {
                    Ok(models) => {
                        self.logger.log(
                            LogCategory::Ia,
                            format!("{} modelo(s) Ollama encontrados", models.len()),
                        );
                        self.monitor.set_ollama_models(models);
                        self.monitor.set_ia_status("Status IA: Modelos Ollama atualizados");
                    }
                    Err(e) => {
                        self.logger.log(LogCategory::Ia, format!("Ollama offline: {e}"));
                        self.monitor.set_ia_status("Status IA: Ollama não respondeu");
                    }
                },
                WorkerResult::ProducedArtifact(res, src) => {
                    self.production_busy = false;
                    self.last_production_at = Instant::now();
                    match res {
                        Ok(pf) => {
                            self.engine.mark_produced();
                            let msg = format!(
                                "Criei {} ({} bytes) via {src}",
                                pf.filename, pf.bytes
                            );
                            self.logger.log(LogCategory::Casa, &msg);
                            if let Some(ref db) = self.db {
                                let _ = db.add_memory(
                                    "episodic",
                                    &format!("Leo criou {} na Casa", pf.filename),
                                    self.engine.pad.snapshot(),
                                );
                            }
                            self.show_bubble(&format!("Criei {} na minha casa!", pf.filename), 6);
                            self.last_produced = Some(pf);
                            self.monitor.update_home_list(
                                &self.workspace_config.home_dir,
                                self.last_produced.as_ref(),
                            );
                        }
                        Err(e) => {
                            self.logger.log(LogCategory::Casa, format!("Falha ao produzir: {e}"));
                        }
                    }
                }
            }
        }
    }

    fn process_monitor_actions(&mut self) {
        for act in drain_monitor_actions() {
            match act {
                MonitorAction::Impulse(imp) => {
                    let out = self.engine.inject_manual_impulse(imp);
                    self.logger.log(LogCategory::Snn, &out.memory_summary);
                    if let Some(ref db) = self.db {
                        let _ = db.add_memory("episodic", &out.memory_summary, out.pad);
                    }
                    self.show_bubble(&out.reply, 5);
                    self.update_tray_tooltip();
                }
                MonitorAction::SaveLlmConfig(cfg) => {
                    self.llm_config = cfg.clone();
                    if let Some(ref db) = self.db {
                        if let Ok(json) = serde_json::to_string(&cfg) {
                            let _ = db.set_meta("llm_config", &json);
                        }
                    }
                    let status = format!("Status IA: {}", cfg.backend.label());
                    self.monitor.set_ia_status(&status);
                    self.logger.log(LogCategory::Ia, format!("Configuração salva: {}", cfg.backend.label()));
                }
                MonitorAction::FetchOllamaModels(url) => {
                    let tx = self.worker_tx.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(WorkerResult::OllamaModels(list_ollama_models(&url)));
                    });
                }
                MonitorAction::SaveVisionConfig(vcfg) => {
                    self.vision_config = vcfg.clone();
                    self.privacy.vision_paused = !vcfg.enabled;
                    if let Some(ref db) = self.db {
                        if let Ok(json) = serde_json::to_string(&vcfg) {
                            let _ = db.set_meta("vision_config", &json);
                        }
                    }
                    self.logger.log(
                        LogCategory::Visao,
                        format!(
                            "Visão {}: quadrado={}px, troca={} ticks",
                            if vcfg.enabled { "ATIVA" } else { "PAUSADA" },
                            vcfg.square_size,
                            vcfg.interest_switch_ticks
                        ),
                    );
                }
                MonitorAction::ForceOcrNow => {
                    self.vision_config.enabled = true;
                    self.privacy.vision_paused = false;
                    self.vision_slot_index = self.vision_slot_index.wrapping_add(1);
                    self.dispatch_vision_capture(true);
                }
                MonitorAction::SaveWorkspaceConfig(wcfg) => {
                    self.workspace_config = wcfg.clone();
                    if let Some(ref db) = self.db {
                        if let Ok(json) = serde_json::to_string(&wcfg) {
                            let _ = db.set_meta("workspace_config", &json);
                        }
                    }
                    self.monitor.update_home_list(&wcfg.home_dir, self.last_produced.as_ref());
                    self.logger.log(
                        LogCategory::Casa,
                        format!("Pasta Casa configurada: {}", wcfg.home_dir),
                    );
                }
                MonitorAction::ProduceNow => {
                    self.dispatch_produce_artifact(true);
                }
                MonitorAction::AssistantSummarizeLatest => {
                    let dir_str = self.workspace_config.home_dir.trim().to_string();
                    let latest = if !dir_str.is_empty() && Path::new(&dir_str).is_dir() {
                        list_home_files(Path::new(&dir_str))
                            .into_iter()
                            .next()
                            .map(|name| Path::new(&dir_str).join(name))
                    } else {
                        None
                    };
                    if let Some(path) = latest {
                        let prop = AssistantProposal::SummarizeFile { path };
                        if let Ok(summary) = execute_confirmed(&prop) {
                            self.logger.log(LogCategory::Casa, &summary);
                            self.show_bubble(&summary, 7);
                        }
                    } else {
                        self.show_bubble("Nenhum arquivo na Casa para resumir.", 4);
                    }
                }
                MonitorAction::AssistantOrganizeHome => {
                    let dir_str = self.workspace_config.home_dir.trim().to_string();
                    if dir_str.is_empty() || !Path::new(&dir_str).is_dir() {
                        self.show_bubble("Configure uma pasta Casa válida primeiro!", 4);
                    } else {
                        self.pending_organize_dir = Some(dir_str);
                    }
                }
                MonitorAction::ClearLogs => {
                    self.logger.clear();
                }
            }
        }
    }

    fn append_chat(&mut self, speaker: &str, text: &str) {
        let safe = redact_text(text);
        self.recent_chat.push((speaker.to_string(), safe.clone()));
        if self.recent_chat.len() > 12 {
            self.recent_chat.remove(0);
        }
        if !self.chat_log.is_empty() {
            self.chat_log.push_str("\r\n");
        }
        self.chat_log.push_str(&format!("{speaker}: {safe}"));
        if !self.chat_history_hwnd.is_null() {
            let wide = to_wide(&self.chat_log);
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::SetWindowTextW(
                    self.chat_history_hwnd,
                    wide.as_ptr(),
                );
                let len = self.chat_log.encode_utf16().count() as isize;
                SendMessageW(self.chat_history_hwnd, EM_SETSEL, len as usize, len);
                SendMessageW(self.chat_history_hwnd, EM_SCROLLCARET, 0, 0);
            }
        }
    }

    fn update_tray_tooltip(&self) {
        let tip = format!(
            "Leo — {} ({})",
            self.engine.current_emotion().as_str(),
            self.engine.mode.as_str()
        );
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.avatar_hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_TIP;
        let wide = to_wide(&tip);
        let max = nid.szTip.len().min(wide.len());
        nid.szTip[..max].copy_from_slice(&wide[..max]);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn format_telemetry_text(&self) -> String {
        let pad = self.engine.pad.snapshot();
        let cat = self
            .last_vision
            .as_ref()
            .map(|v| v.app_category.as_str())
            .unwrap_or("idle");
        let facts_summary = self
            .db
            .as_ref()
            .and_then(|d| d.list_facts(4).ok())
            .map(|list| {
                if list.is_empty() {
                    "(nenhum)".to_string()
                } else {
                    list.iter()
                        .map(|f| f.format_human())
                        .collect::<Vec<_>>()
                        .join("; ")
                }
            })
            .unwrap_or_else(|| "(nenhum)".to_string());
        let media_line = if self.media_info.has_session {
            let state = if self.media_info.is_playing {
                "Tocando"
            } else {
                "Pausado"
            };
            let title = if self.media_info.title.is_empty() {
                "Faixa sem título"
            } else {
                &self.media_info.title
            };
            if self.media_info.artist.is_empty() {
                format!("{state} — {title}")
            } else {
                format!("{state} — {} - {title}", self.media_info.artist)
            }
        } else {
            "Nenhuma sessão ativa".to_string()
        };
        format!(
            "Estado: {} (SNN: {}) | Modo: {}\r\n\
PAD: P={:.2}  A={:.2}  D={:.2}\r\n\
Energia: {:.0}% | Estímulo: {:.0}%\r\n\
Social:  {:.0}% | Segurança: {:.0}%\r\n\
----------------------------------------\r\n\
Genoma (Geração #{}):\r\n\
  Curiosidade: {:.2} | Travessura: {:.2}\r\n\
  Empatia:     {:.2} | Resiliência: {:.2}\r\n\
----------------------------------------\r\n\
GOAP Objetivo: {} | Ação: {}\r\n\
RL Ação: {} (updates: {}) | Bayes: Foco {:.0}% / Disp {:.0}% / Frust {:.0}%\r\n\
Categoria Janela: {}\r\n\
Mídia: {}\r\n\
Fatos: {}\r\n\
Casa: {}",
            pad.label.as_str(),
            self.engine.snn.dominant_output_state(),
            self.engine.mode.as_str(),
            pad.pleasure,
            pad.arousal,
            pad.dominance,
            self.engine.energia * 100.0,
            self.engine.estimulo * 100.0,
            self.engine.social * 100.0,
            self.engine.seguranca * 100.0,
            self.engine.genome.generation,
            self.engine.genome.curiosity,
            self.engine.genome.mischief,
            self.engine.genome.empathy,
            self.engine.genome.resilience,
            self.engine.current_goal.unwrap_or("nenhum"),
            self.engine.current_action.unwrap_or("livre"),
            self.engine.last_rl_action.as_str(),
            self.engine.rl.updates,
            self.engine.last_availability.p_focused * 100.0,
            self.engine.last_availability.p_available * 100.0,
            self.engine.last_availability.p_frustrated * 100.0,
            cat,
            media_line,
            facts_summary,
            if self.workspace_config.home_dir.is_empty() {
                "(não configurada)"
            } else {
                &self.workspace_config.home_dir
            },
        )
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().clamp(0.001, 0.05);
        self.last_tick = now;

        self.process_worker_results();
        self.process_monitor_actions();

        self.engine.tick(dt);
        self.update_timer_cadence();

        // Consolidação de memórias ao entrar em ciclo de sono
        if self.engine.mode == OperatingMode::Sleeping {
            if !self.sleep_consolidated {
                self.sleep_consolidated = true;
                if let Some(ref db) = self.db {
                    if let Ok(Some(summary)) = db.consolidate_sleep() {
                        self.logger.log(LogCategory::Sistema, summary);
                    }
                    let _ = db.purge_old_records(300);
                }
            }
        } else {
            self.sleep_consolidated = false;
        }

        // Polling assíncrono de mídia do Windows (SMTC) a cada 2.5s
        if !self.media_poll_busy
            && now.duration_since(self.last_media_poll) >= Duration::from_millis(2500)
        {
            self.media_poll_busy = true;
            self.last_media_poll = now;
            let tx = self.worker_tx.clone();
            std::thread::spawn(move || {
                let info = query_media_info();
                let _ = tx.send(WorkerResult::MediaUpdated(info));
            });
        }

        // Ocultação automática quando há app em tela cheia
        self.fullscreen_check_div = (self.fullscreen_check_div + 1) % 15;
        if self.fullscreen_check_div == 0 {
            let fs = is_foreground_fullscreen(&[self.avatar_hwnd, self.bubble_hwnd, self.chat_hwnd, self.monitor.hwnd]);
            if fs != self.hidden_by_fullscreen {
                self.hidden_by_fullscreen = fs;
                unsafe {
                    if fs {
                        ShowWindow(self.avatar_hwnd, SW_HIDE);
                        ShowWindow(self.bubble_hwnd, SW_HIDE);
                    } else {
                        ShowWindow(self.avatar_hwnd, SW_SHOWNOACTIVATE);
                    }
                }
            }
        }

        // Troca de interesse da visão por ticks configuráveis
        if self.vision_config.enabled && !self.privacy.vision_paused {
            self.vision_tick_counter += 1;
            if self.vision_tick_counter >= self.vision_config.interest_switch_ticks {
                self.vision_tick_counter = 0;
                self.vision_slot_index = self.vision_slot_index.wrapping_add(1);
                self.dispatch_vision_capture(false);
            }
        }

        // Produção autônoma na Casa quando entediado
        if self.workspace_config.auto_produce_when_bored
            && !self.workspace_config.home_dir.trim().is_empty()
            && self.engine.is_bored(self.workspace_config.boredom_threshold)
            && now.duration_since(self.last_production_at)
                >= Duration::from_secs(self.workspace_config.cooldown_secs)
        {
            self.dispatch_produce_artifact(false);
        }

        // Expirar balão
        if let Some(hide_at) = self.bubble_hide_at {
            if now >= hide_at {
                unsafe {
                    ShowWindow(self.bubble_hwnd, SW_HIDE);
                }
                self.bubble_hide_at = None;
            }
        }

        // Decisão RL + Rede Bayesiana a cada 3s
        if now.duration_since(self.last_rl_eval) >= Duration::from_secs(3) {
            self.last_rl_eval = now;
            let cat = self.last_window_category.as_str();
            let obs = UserStateObservation {
                coding_or_writing: matches!(cat, "coding" | "terminal" | "docs"),
                entertainment: matches!(cat, "media" | "gaming"),
                idle_secs: 0.0,
                window_switches_per_min: 2.0,
                recent_ocr_errors: u32::from(
                    self.last_vision.as_ref().is_some_and(|v| v.anomaly.is_some()),
                ),
                music_playing: self.media_info.is_playing,
            };
            let _ = self.engine.decide_autonomous_step(&obs);
        }

        // Salvar genoma, RL e pesos SNN periodicamente
        if now.duration_since(self.last_save) >= Duration::from_secs(30) {
            self.last_save = now;
            if let Some(ref db) = self.db {
                let _ = db.save_genome(&self.engine.genome);
                let _ = db.save_snn_weights(&self.engine.snn.export_weights_bytes());
                if let Ok(json) = serde_json::to_string(&self.engine.rl) {
                    let _ = db.set_meta("rl_policy", &json);
                }
            }
        }

        let prev_x = self.x;
        let wa = work_area();
        let wa_tuple = (wa.left, wa.top, wa.right, wa.bottom);
        self.ground_y = avatar_ground_y(wa);

        // Validar pouso ativo na barra de título da janela
        if !self.perch_enabled || self.engine.mode != OperatingMode::Active {
            if self.perched_hwnd != 0 {
                self.perched_hwnd = 0;
                self.perch_surface = None;
                self.on_ground = false;
            }
        } else if self.perched_hwnd != 0 && !self.dragging {
            let valid_surface = get_valid_window_rect(self.perched_hwnd).and_then(|wrect| {
                compute_window_perch(wrect, wa_tuple, AVATAR_WIDTH as i32, AVATAR_HEIGHT as i32)
            });
            if let Some(surface) = valid_surface {
                self.perch_surface = Some(surface);
                self.y = surface.y;
                self.x = self.x.clamp(surface.min_x, surface.max_x);
                self.on_ground = true;
            } else {
                self.perched_hwnd = 0;
                self.perch_surface = None;
                self.on_ground = false;
            }
        }

        if !self.dragging {
            if !self.on_ground {
                self.vy += 980.0 * dt;
                self.y += self.vy * dt;
                self.x += self.vx * dt;
                self.vx *= 0.96;

                if self.y >= self.ground_y {
                    self.y = self.ground_y;
                    if self.vy > 60.0 {
                        self.avatar.on_land(self.vy);
                        self.vy = -self.vy * 0.42;
                    } else {
                        self.vy = 0.0;
                        self.on_ground = true;
                    }
                }
            } else if self.engine.mode == OperatingMode::ModoCasa {
                let target_x = (wa.right - AVATAR_WIDTH as i32 - 20).max(wa.left) as f32;
                let diff = target_x - self.x;
                if diff.abs() > 2.0 {
                    self.x += diff.signum() * (diff.abs().min(80.0 * dt));
                }
            } else if self.engine.mode == OperatingMode::Active {
                self.patrol_timer -= dt;
                if self.patrol_timer <= 0.0 {
                    self.patrol_dir = if self.patrol_dir == 0.0 {
                        if self.x > (wa.left + wa.right) as f32 * 0.5 {
                            -1.0
                        } else {
                            1.0
                        }
                    } else {
                        0.0
                    };
                    self.patrol_timer = if self.patrol_dir == 0.0 { 4.5 } else { 2.5 };
                }
                if self.patrol_dir != 0.0 {
                    self.x += self.patrol_dir * 38.0 * dt;
                    let (min_x, max_x) = if let Some(surface) = self.perch_surface {
                        (surface.min_x, surface.max_x)
                    } else {
                        (
                            (wa.left + 12) as f32,
                            (wa.right - AVATAR_WIDTH as i32 - 12).max(wa.left + 12) as f32,
                        )
                    };
                    if self.x <= min_x || self.x >= max_x {
                        self.x = self.x.clamp(min_x, max_x);
                        self.patrol_dir = -self.patrol_dir;
                    }
                }
            }
        }

        self.clamp_to_work_area();
        if self.ball.active {
            self.ball.step(dt, wa_tuple);
            if self.ball.physics.check_kick(
                self.x,
                self.y,
                AVATAR_WIDTH as f32,
                AVATAR_HEIGHT as f32,
            ) {
                self.avatar.emit_sparks();
                self.engine.estimulo = (self.engine.estimulo + 0.08).clamp(0.0, 1.0);
                self.engine.pad.impulse(0.06, 0.08, 0.03);
            }
        }
        let moved_px = self.x - prev_x;

        let mut cur_pt = POINT { x: 0, y: 0 };
        let cursor = unsafe {
            if GetCursorPos(&mut cur_pt) != 0 {
                Some((cur_pt.x as f32, cur_pt.y as f32))
            } else {
                None
            }
        };

        let emotion_str = self.engine.current_emotion().as_str();
        let behavior_str = self.engine.mode.behavior_str();
        let energy = self.engine.energy_percent();

        self.avatar.step(
            dt,
            emotion_str,
            behavior_str,
            moved_px,
            cursor,
            (self.x, self.y),
            self.dragging,
            energy,
        );
        self.avatar.paint(&mut self.pixmap);

        if let Some(ref mut surf) = self.avatar_surface {
            surf.blit_pixmap(&self.pixmap);
            push_layered(self.avatar_hwnd, surf, self.x as i32, self.y as i32, 255);
        }

        // Atualizar Monitor Neural a ~15 FPS (1 a cada 4 ticks de 16ms)
        self.monitor_frame_div = (self.monitor_frame_div + 1) % 4;
        if self.monitor_frame_div == 0 && self.monitor.is_visible() {
            let tele = self.format_telemetry_text();
            self.monitor.refresh(
                self.engine.snn.v_inputs(),
                self.engine.snn.spikes_inputs(),
                self.engine.snn.v_inters(),
                self.engine.snn.spikes_inters(),
                self.engine.snn.v_outputs(),
                self.engine.snn.spikes_outputs(),
                &tele,
                self.last_vision.as_ref(),
                &self.logger,
            );
        }
    }
}

fn create_tray_icon(pixmap: &Pixmap) -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    let w = 32usize;
    let h = 32usize;
    let mut bgra = vec![0u8; w * h * 4];
    let src = pixmap.data();
    let sw = pixmap.width() as usize;
    let sh = pixmap.height() as usize;
    for y in 0..h {
        let sy = (y * sh) / h;
        for x in 0..w {
            let sx = (x * sw) / w;
            let si = (sy * sw + sx) * 4;
            let di = (y * w + x) * 4;
            bgra[di] = src[si + 2];
            bgra[di + 1] = src[si + 1];
            bgra[di + 2] = src[si];
            bgra[di + 3] = src[si + 3];
        }
    }
    unsafe {
        let hdc = CreateCompatibleDC(null_mut());
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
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
        let hbm_color = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !hbm_color.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
        }
        let hbm_mask =
            windows_sys::Win32::Graphics::Gdi::CreateBitmap(w as i32, h as i32, 1, 1, null());
        let ii = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let icon = CreateIconIndirect(&ii);
        if !hbm_color.is_null() {
            DeleteObject(hbm_color);
        }
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        DeleteDC(hdc);
        icon
    }
}

fn show_context_menu(hwnd: HWND) {
    let (is_casa, is_paused, perch_on, ball_on) = APP_STATE.with(|cell| {
        let borrow = cell.borrow();
        let st = borrow.as_ref().expect("AppState ativo");
        (
            st.engine.mode == OperatingMode::ModoCasa,
            st.privacy.vision_paused,
            st.perch_enabled,
            st.ball.active,
        )
    });

    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let add = |id: usize, label: &str| {
            let w = to_wide(label);
            AppendMenuW(menu, MF_STRING, id, w.as_ptr());
        };
        add(CMD_MONITOR, "Abrir Monitor Neural (SNN / IA / Visão / Casa)");
        add(CMD_CHAT, "Conversar (Chat)");
        add(CMD_PET, "Dar Carinho");
        add(CMD_POKE, "Cutucar");
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(
            CMD_TOGGLE_MODE,
            if is_casa { "Ativar Modo Ativo" } else { "Ativar Modo Casa" },
        );
        add(
            CMD_TOGGLE_VISION,
            if is_paused { "Retomar Visão (Opt-in)" } else { "Pausar Visão" },
        );
        add(
            CMD_TOGGLE_PERCH,
            if perch_on {
                "Pousar em Janelas: Ativado"
            } else {
                "Pousar em Janelas: Desativado"
            },
        );
        add(
            CMD_TOGGLE_BALL,
            if ball_on {
                "Bolinha Física: Ligada"
            } else {
                "Bolinha Física: Desligada"
            },
        );
        add(CMD_MEDIA_TOGGLE, "Mídia: Play/Pause");
        add(CMD_MEDIA_NEXT, "Mídia: Próxima Faixa");
        add(
            CMD_ASSISTANT_NOTEPAD,
            "Assistente: Abrir Bloco de Notas (Confirmar)",
        );
        add(CMD_MEMORIES, "Ver Status e Memórias");
        add(CMD_CENTER, "Trazer para o Canto");
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(CMD_QUIT, "Sair (Salvar)");

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenuEx(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, hwnd, null());
        DestroyMenu(menu);
    }
}

fn handle_command(cmd: usize) {
    match cmd {
        CMD_MONITOR => {
            APP_STATE.with(|cell| {
                if let Some(ref st) = *cell.borrow() {
                    st.monitor.show();
                    st.monitor.update_home_list(
                        &st.workspace_config.home_dir,
                        st.last_produced.as_ref(),
                    );
                    unsafe {
                        SetForegroundWindow(st.monitor.hwnd);
                    }
                }
            });
        }
        CMD_CHAT => {
            APP_STATE.with(|cell| {
                if let Some(ref st) = *cell.borrow() {
                    unsafe {
                        ShowWindow(st.chat_hwnd, SW_SHOW);
                        SetForegroundWindow(st.chat_hwnd);
                    }
                }
            });
        }
        CMD_PET => {
            APP_STATE.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.record_interaction(InteractionKind::Pet, None);
                }
            });
        }
        CMD_POKE => {
            APP_STATE.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.record_interaction(InteractionKind::Poke, None);
                }
            });
        }
        CMD_TOGGLE_MODE => {
            APP_STATE.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    let next = if st.engine.mode == OperatingMode::ModoCasa {
                        OperatingMode::Active
                    } else {
                        OperatingMode::ModoCasa
                    };
                    st.engine.set_mode(next);
                    if next == OperatingMode::ModoCasa {
                        st.show_bubble("", 0);
                    } else {
                        st.show_bubble("Modo Ativo ligado!", 4);
                    }
                    st.logger
                        .log(LogCategory::Sistema, format!("Modo alterado para {}", next.as_str()));
                    st.update_tray_tooltip();
                }
            });
        }
        CMD_TOGGLE_VISION => {
            APP_STATE.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    let paused = st.privacy.toggle_vision();
                    st.vision_config.enabled = !paused;
                    let msg = if paused {
                        "Visão pausada (privacidade)"
                    } else {
                        "Visão retomada"
                    };
                    st.logger.log(LogCategory::Visao, msg);
                    st.show_bubble(msg, 4);
                }
            });
        }
        CMD_MEMORIES => {
            let info = APP_STATE.with(|cell| {
                let borrow = cell.borrow();
                let st = borrow.as_ref()?;
                let pad = st.engine.pad.snapshot();
                let mut text = format!(
                    "Modo: {}\nEmoção: {} (P={:.2}, A={:.2}, D={:.2})\nEnergia: {:.0}%\nVisão pausada: {}\nGenoma: geração {}\n\nMemórias recentes:\n",
                    st.engine.mode.as_str(),
                    pad.label.as_str(),
                    pad.pleasure,
                    pad.arousal,
                    pad.dominance,
                    st.engine.energy_percent(),
                    st.privacy.vision_paused,
                    st.engine.genome.generation,
                );
                if let Some(ref db) = st.db {
                    if let Ok(items) = db.list_memories(5, None) {
                        if items.is_empty() {
                            text.push_str("- Nenhuma memória gravada ainda.");
                        } else {
                            for item in items {
                                text.push_str(&format!("• [{}] {}\n", item.timestamp, item.summary));
                            }
                        }
                    }
                }
                Some((st.avatar_hwnd, text))
            });
            if let Some((hwnd, text)) = info {
                let title = to_wide("Leo — Status e Memórias");
                let body = to_wide(&text);
                unsafe {
                    MessageBoxW(hwnd, body.as_ptr(), title.as_ptr(), MB_OK | MB_ICONINFORMATION);
                }
            }
        }
        CMD_CENTER => {
            APP_STATE.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.move_to_corner();
                }
            });
        }
        CMD_TOGGLE_PERCH => {
            APP_STATE.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.perch_enabled = !st.perch_enabled;
                    if !st.perch_enabled {
                        st.perched_hwnd = 0;
                        st.perch_surface = None;
                        st.on_ground = false;
                    }
                    let msg = if st.perch_enabled {
                        "Pouso em janelas ativado"
                    } else {
                        "Pouso em janelas desativado"
                    };
                    st.logger.log(LogCategory::Sistema, msg);
                    st.show_bubble(msg, 3);
                }
            });
        }
        CMD_TOGGLE_BALL => {
            APP_STATE.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    let next = !st.ball.active;
                    let sx = (st.x - 80.0).max(20.0);
                    let sy = (st.y - 120.0).max(20.0);
                    st.ball.set_active(next, sx, sy);
                    let msg = if next {
                        "Bolinha física ativada!"
                    } else {
                        "Bolinha física guardada."
                    };
                    st.logger.log(LogCategory::Sistema, msg);
                }
            });
        }
        CMD_MEDIA_TOGGLE | CMD_MEDIA_NEXT => {
            let cmd_kind = if cmd == CMD_MEDIA_TOGGLE {
                MediaCommand::TogglePlayPause
            } else {
                MediaCommand::Next
            };
            let tx_logger = APP_STATE.with(|cell| {
                cell.borrow()
                    .as_ref()
                    .map(|st| (st.worker_tx.clone(), st.logger.clone()))
            });
            if let Some((tx, logger)) = tx_logger {
                std::thread::spawn(move || {
                    match send_media_command(cmd_kind) {
                        Ok(()) => logger.log(LogCategory::Sistema, "Comando de mídia SMTC enviado."),
                        Err(e) => logger.log(LogCategory::Sistema, format!("Mídia SMTC: {e}")),
                    }
                    let _ = tx.send(WorkerResult::MediaUpdated(query_media_info()));
                });
            }
        }
        CMD_ASSISTANT_NOTEPAD => {
            let prop = AssistantProposal::OpenApp {
                app_id: "notepad".to_string(),
            };
            if let Ok(desc) = validate_and_describe(&prop) {
                let info = APP_STATE.with(|cell| {
                    cell.borrow()
                        .as_ref()
                        .map(|st| (st.avatar_hwnd, st.logger.clone()))
                });
                if let Some((hwnd, logger)) = info {
                    let title = to_wide("Leo — Confirmação de Assistente Seguro");
                    let body = to_wide(&format!("{desc}\n\nDeseja confirmar?"));
                    let ans = unsafe {
                        MessageBoxW(hwnd, body.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONQUESTION)
                    };
                    if ans == IDYES {
                        if let Ok(res) = execute_confirmed(&prop) {
                            if let Some(exe) = res.strip_prefix("EXEC:") {
                                let _ = std::process::Command::new(exe).spawn();
                                logger.log(
                                    LogCategory::Sistema,
                                    format!("CONFIRMADO: Assistente abriu {exe}"),
                                );
                            }
                        }
                    } else {
                        logger.log(
                            LogCategory::Sistema,
                            "CANCELADO pelo usuário: abrir Bloco de Notas.",
                        );
                    }
                }
            }
        }
        CMD_QUIT => {
            APP_STATE.with(|cell| {
                if let Some(ref st) = *cell.borrow() {
                    if let Some(ref db) = st.db {
                        let _ = db.save_genome(&st.engine.genome);
                        let _ = db.save_snn_weights(&st.engine.snn.export_weights_bytes());
                        if let Ok(json) = serde_json::to_string(&st.engine.rl) {
                            let _ = db.set_meta("rl_policy", &json);
                        }
                    }
                    unsafe {
                        PostMessageW(st.avatar_hwnd, WM_CLOSE, 0, 0);
                    }
                }
            });
        }
        _ => {}
    }
}

unsafe extern "system" fn avatar_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER => {
            if wparam == TIMER_TICK_ID {
                let pending_org = APP_STATE.with(|cell| {
                    if let Some(ref mut st) = *cell.borrow_mut() {
                        st.tick();
                        st.pending_organize_dir
                            .take()
                            .map(|dir| (st.monitor.hwnd, dir))
                    } else {
                        None
                    }
                });
                if let Some((owner, dir_str)) = pending_org {
                    let prop = AssistantProposal::OrganizeFolder {
                        dir: Path::new(&dir_str).to_path_buf(),
                    };
                    if let Ok(desc) = validate_and_describe(&prop) {
                        let title = to_wide("Leo — Confirmação de Assistente Seguro");
                        let body = to_wide(&format!("{desc}\n\nDeseja confirmar?"));
                        let ans = MessageBoxW(
                            owner,
                            body.as_ptr(),
                            title.as_ptr(),
                            MB_YESNO | MB_ICONQUESTION,
                        );
                        APP_STATE.with(|cell| {
                            if let Some(ref mut st) = *cell.borrow_mut() {
                                if ans == IDYES {
                                    match execute_confirmed(&prop) {
                                        Ok(msg) => {
                                            st.logger.log(LogCategory::Casa, format!("CONFIRMADO: {msg}"));
                                            st.monitor.update_home_list(&dir_str, st.last_produced.as_ref());
                                            st.show_bubble(&msg, 5);
                                        }
                                        Err(e) => st.logger.log(LogCategory::Casa, format!("Erro assistente: {e}")),
                                    }
                                } else {
                                    st.logger.log(LogCategory::Casa, "CANCELADO pelo usuário: organizar Casa.");
                                }
                            }
                        });
                    }
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            APP_STATE.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.dragging = true;
                    st.drag_moved = false;
                    st.perched_hwnd = 0;
                    st.perch_surface = None;
                    st.drag_start_cursor = pt;
                    st.drag_start_win = (st.x, st.y);
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
                }
            });
            0
        }
        WM_MOUSEMOVE => {
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            APP_STATE.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    if st.dragging {
                        let dx = pt.x - st.drag_start_cursor.x;
                        let dy = pt.y - st.drag_start_cursor.y;
                        if dx.abs() > 3 || dy.abs() > 3 {
                            st.drag_moved = true;
                        }
                        st.x = st.drag_start_win.0 + dx as f32;
                        st.y = st.drag_start_win.1 + dy as f32;
                        st.clamp_to_work_area();
                    }
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let was_click = APP_STATE.with(|cell| {
                let mut borrow = cell.borrow_mut();
                let Some(ref mut st) = *borrow else {
                    return false;
                };
                if !st.dragging {
                    return false;
                }
                st.dragging = false;
                windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                if st.drag_moved {
                    let mut landed_on_window = false;
                    if st.perch_enabled && st.engine.mode == OperatingMode::Active {
                        let wa = work_area();
                        let wa_tuple = (wa.left, wa.top, wa.right, wa.bottom);
                        let ignore = [st.avatar_hwnd, st.bubble_hwnd, st.chat_hwnd, st.monitor.hwnd];
                        if let Some((fg_hwnd, proc_name, title, wrect)) =
                            get_foreground_window_hwnd_and_rect(&ignore)
                        {
                            if !st.privacy.is_blocked(&proc_name, &title) {
                                if let Some(surface) = compute_window_perch(
                                    wrect,
                                    wa_tuple,
                                    AVATAR_WIDTH as i32,
                                    AVATAR_HEIGHT as i32,
                                ) {
                                    if (st.y - surface.y).abs() <= 48.0
                                        && st.x >= surface.min_x - 24.0
                                        && st.x <= surface.max_x + 24.0
                                    {
                                        st.perched_hwnd = fg_hwnd as isize;
                                        st.perch_surface = Some(surface);
                                        st.y = surface.y;
                                        st.x = st.x.clamp(surface.min_x, surface.max_x);
                                        st.on_ground = true;
                                        st.vy = 0.0;
                                        landed_on_window = true;
                                    }
                                }
                            }
                        }
                    }
                    if !landed_on_window {
                        st.on_ground = st.y >= st.ground_y - 1.0;
                        st.vy = 0.0;
                    }
                    false
                } else {
                    true
                }
            });
            if was_click {
                APP_STATE.with(|cell| {
                    if let Some(ref mut st) = *cell.borrow_mut() {
                        st.record_interaction(InteractionKind::Poke, None);
                    }
                });
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            handle_command(CMD_CHAT);
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) as i16) as f32 / 120.0;
            APP_STATE.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.avatar.spin(delta * 160.0);
                    st.engine.estimulo = (st.engine.estimulo + 0.03).clamp(0.0, 1.0);
                    st.engine.pad.impulse(0.03, 0.08, 0.02);
                }
            });
            0
        }
        WM_RBUTTONUP => {
            show_context_menu(hwnd);
            0
        }
        WM_TRAY_ICON => {
            let event = (lparam & 0xFFFF) as u32;
            if event == WM_RBUTTONUP {
                show_context_menu(hwnd);
            } else if event == WM_LBUTTONDBLCLK {
                handle_command(CMD_MONITOR);
            } else if event == WM_LBUTTONUP {
                handle_command(CMD_CENTER);
            }
            0
        }
        WM_COMMAND => {
            handle_command(wparam & 0xFFFF);
            0
        }
        WM_HOTKEY => {
            if wparam as i32 == HOTKEY_PRIVACY_ID {
                handle_command(CMD_TOGGLE_VISION);
            } else if wparam as i32 == HOTKEY_EXIT_ID {
                handle_command(CMD_QUIT);
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_TICK_ID);
            UnregisterHotKey(hwnd, HOTKEY_PRIVACY_ID);
            UnregisterHotKey(hwnd, HOTKEY_EXIT_ID);
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &nid);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn bubble_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_LBUTTONDOWN {
        ShowWindow(hwnd, SW_HIDE);
        APP_STATE.with(|cell| {
            if let Some(ref mut st) = *cell.borrow_mut() {
                st.bubble_hide_at = None;
            }
        });
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn chat_input_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_KEYDOWN && wparam == VK_RETURN as usize {
        let parent = GetParent(hwnd);
        if !parent.is_null() {
            PostMessageW(parent, WM_COMMAND, CHAT_ID_SEND as usize, 0);
        }
        return 0;
    }
    if msg == WM_CHAR && wparam == 13 {
        return 0;
    }
    let orig = CHAT_INPUT_ORIG_PROC.with(|c| c.get());
    if orig != 0 {
        let proc_fn: WNDPROC = std::mem::transmute(orig);
        CallWindowProcW(proc_fn, hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn chat_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, 0x00F9F5F1);
            SetBkColor(hdc, 0x00221B17);
            let brush = CHAT_CARD_BRUSH.with(|b| b.get());
            brush as LRESULT
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            if id == CHAT_ID_SEND {
                let text = APP_STATE.with(|cell| {
                    let borrow = cell.borrow();
                    let st = borrow.as_ref()?;
                    let mut buf = [0u16; 2048];
                    let len = GetWindowTextW(st.chat_input_hwnd, buf.as_mut_ptr(), buf.len() as i32);
                    if len <= 0 {
                        return None;
                    }
                    let msg_txt = String::from_utf16_lossy(&buf[..len as usize]);
                    let empty = to_wide("");
                    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowTextW(
                        st.chat_input_hwnd,
                        empty.as_ptr(),
                    );
                    Some(msg_txt)
                });
                if let Some(t) = text {
                    let trimmed = t.trim().to_string();
                    if !trimmed.is_empty() {
                        APP_STATE.with(|cell| {
                            if let Some(ref mut st) = *cell.borrow_mut() {
                                st.append_chat("Você", &trimmed);
                                st.record_interaction(InteractionKind::Text, Some(&trimmed));
                            }
                        });
                    }
                }
            } else if id == CHAT_ID_PET {
                APP_STATE.with(|cell| {
                    if let Some(ref mut st) = *cell.borrow_mut() {
                        st.append_chat("Você", "[Carinho]");
                        st.record_interaction(InteractionKind::Pet, None);
                    }
                });
            } else if id == CHAT_ID_POKE {
                APP_STATE.with(|cell| {
                    if let Some(ref mut st) = *cell.borrow_mut() {
                        st.append_chat("Você", "[Cutucar]");
                        st.record_interaction(InteractionKind::Poke, None);
                    }
                });
            } else if id == CHAT_ID_GOOD || id == CHAT_ID_BAD {
                let positive = id == CHAT_ID_GOOD;
                APP_STATE.with(|cell| {
                    if let Some(ref mut st) = *cell.borrow_mut() {
                        let out = st.engine.apply_feedback(positive);
                        st.logger.log(LogCategory::Snn, &out.memory_summary);
                        if let Some(ref db) = st.db {
                            let _ = db.add_memory("episodic", &out.memory_summary, out.pad);
                        }
                        st.append_chat("Você", if positive { "[Bom (+)]" } else { "[Ruim (-)]" });
                        st.append_chat("Leo", &out.reply);
                        st.show_bubble(&out.reply, 5);
                        st.update_tray_tooltip();
                    }
                });
            }
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Ponto de entrada do app desktop 100% local no Windows.
pub fn run_app() -> i32 {
    unsafe {
        let hinstance = GetModuleHandleW(null());

        let avatar_cls = to_wide("LeoAvatarWindowClass");
        let bubble_cls = to_wide("LeoBubbleWindowClass");
        let chat_cls = to_wide("LeoChatWindowClass");

        let arrow = LoadCursorW(null_mut(), IDC_ARROW);
        let dark_bg_brush = CreateSolidBrush(0x0014100E as COLORREF);
        let dark_card_brush = CreateSolidBrush(0x00221B17 as COLORREF);
        CHAT_CARD_BRUSH.with(|b| b.set(dark_card_brush));

        let mut wc_avatar: WNDCLASSEXW = std::mem::zeroed();
        wc_avatar.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc_avatar.style = CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS;
        wc_avatar.lpfnWndProc = Some(avatar_wnd_proc);
        wc_avatar.hInstance = hinstance;
        wc_avatar.hCursor = arrow;
        wc_avatar.lpszClassName = avatar_cls.as_ptr();
        RegisterClassExW(&wc_avatar);

        let mut wc_bubble: WNDCLASSEXW = std::mem::zeroed();
        wc_bubble.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc_bubble.style = CS_HREDRAW | CS_VREDRAW;
        wc_bubble.lpfnWndProc = Some(bubble_wnd_proc);
        wc_bubble.hInstance = hinstance;
        wc_bubble.hCursor = arrow;
        wc_bubble.lpszClassName = bubble_cls.as_ptr();
        RegisterClassExW(&wc_bubble);

        let mut wc_chat: WNDCLASSEXW = std::mem::zeroed();
        wc_chat.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc_chat.style = CS_HREDRAW | CS_VREDRAW;
        wc_chat.lpfnWndProc = Some(chat_wnd_proc);
        wc_chat.hInstance = hinstance;
        wc_chat.hCursor = arrow;
        wc_chat.hbrBackground = dark_bg_brush;
        wc_chat.lpszClassName = chat_cls.as_ptr();
        RegisterClassExW(&wc_chat);

        let wa = work_area();
        let init_x = (wa.right - AVATAR_WIDTH as i32 - 20).max(wa.left);
        let init_y = avatar_ground_y(wa) as i32;

        let title_avatar = to_wide("Leo");
        let avatar_hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            avatar_cls.as_ptr(),
            title_avatar.as_ptr(),
            WS_POPUP,
            init_x,
            init_y,
            AVATAR_WIDTH as i32,
            AVATAR_HEIGHT as i32,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );

        let title_bubble = to_wide("LeoBalao");
        let bubble_hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            bubble_cls.as_ptr(),
            title_bubble.as_ptr(),
            WS_POPUP,
            init_x,
            init_y - 60,
            260,
            70,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );

        let title_chat = to_wide("Leo — Chat");
        let chat_hwnd = CreateWindowExW(
            WS_EX_TOPMOST,
            chat_cls.as_ptr(),
            title_chat.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN,
            (wa.right - 400).max(wa.left + 20),
            (wa.bottom - 440).max(wa.top + 20),
            380,
            420,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );

        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(chat_hwnd, &mut rc);
        let cw = rc.right - rc.left;
        let ch = rc.bottom - rc.top;

        let font_name = to_wide("Segoe UI");
        let ui_font = CreateFontW(
            18, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0, font_name.as_ptr(),
        );

        let edit_cls = to_wide("EDIT");
        let btn_cls = to_wide("BUTTON");

        let chat_history_hwnd = CreateWindowExW(
            0,
            edit_cls.as_ptr(),
            null(),
            WS_CHILD
                | WS_VISIBLE
                | WS_VSCROLL
                | (ES_MULTILINE as u32)
                | (ES_READONLY as u32)
                | (ES_AUTOVSCROLL as u32),
            12,
            12,
            cw - 24,
            ch - 100,
            chat_hwnd,
            CHAT_ID_HISTORY as _,
            hinstance,
            null(),
        );

        let pet_lbl = to_wide("Carinho");
        let pet_btn = CreateWindowExW(
            0,
            btn_cls.as_ptr(),
            pet_lbl.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            12,
            ch - 80,
            78,
            28,
            chat_hwnd,
            CHAT_ID_PET as _,
            hinstance,
            null(),
        );

        let poke_lbl = to_wide("Cutucar");
        let poke_btn = CreateWindowExW(
            0,
            btn_cls.as_ptr(),
            poke_lbl.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            96,
            ch - 80,
            78,
            28,
            chat_hwnd,
            CHAT_ID_POKE as _,
            hinstance,
            null(),
        );

        let good_lbl = to_wide("Bom (+)");
        let good_btn = CreateWindowExW(
            0,
            btn_cls.as_ptr(),
            good_lbl.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            180,
            ch - 80,
            78,
            28,
            chat_hwnd,
            CHAT_ID_GOOD as _,
            hinstance,
            null(),
        );

        let bad_lbl = to_wide("Ruim (-)");
        let bad_btn = CreateWindowExW(
            0,
            btn_cls.as_ptr(),
            bad_lbl.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            264,
            ch - 80,
            78,
            28,
            chat_hwnd,
            CHAT_ID_BAD as _,
            hinstance,
            null(),
        );

        let chat_input_hwnd = CreateWindowExW(
            0,
            edit_cls.as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | (ES_AUTOHSCROLL as u32),
            12,
            ch - 42,
            cw - 108,
            30,
            chat_hwnd,
            CHAT_ID_INPUT as _,
            hinstance,
            null(),
        );
        let orig_input_proc = SetWindowLongPtrW(
            chat_input_hwnd,
            GWLP_WNDPROC,
            chat_input_subclass_proc as *const () as isize,
        );
        CHAT_INPUT_ORIG_PROC.with(|c| c.set(orig_input_proc));

        let send_lbl = to_wide("Enviar");
        let send_btn = CreateWindowExW(
            0,
            btn_cls.as_ptr(),
            send_lbl.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            cw - 88,
            ch - 42,
            76,
            30,
            chat_hwnd,
            CHAT_ID_SEND as _,
            hinstance,
            null(),
        );

        for h in [
            chat_history_hwnd,
            pet_btn,
            poke_btn,
            good_btn,
            bad_btn,
            chat_input_hwnd,
            send_btn,
        ] {
            SendMessageW(h, WM_SETFONT, ui_font as usize, 1);
        }

        let db = MemoryDb::open_default().ok();
        let mut engine = CognitiveEngine::default();
        let mut llm_config = LlmConfig::default();
        let mut vision_config = VisionConfig::default();
        let mut workspace_config = WorkspaceConfig::default();

        if let Some(ref d) = db {
            if let Ok(g) = d.load_genome() {
                engine.genome = g;
            }
            if let Ok(Some(s)) = d.get_meta("llm_config") {
                if let Ok(parsed) = serde_json::from_str::<LlmConfig>(&s) {
                    llm_config = parsed;
                }
            }
            if let Ok(Some(s)) = d.get_meta("vision_config") {
                if let Ok(parsed) = serde_json::from_str::<VisionConfig>(&s) {
                    vision_config = parsed.normalized();
                }
            }
            if let Ok(Some(s)) = d.get_meta("workspace_config") {
                if let Ok(parsed) = serde_json::from_str::<WorkspaceConfig>(&s) {
                    workspace_config = parsed;
                }
            }
            if let Ok(Some(s)) = d.get_meta("rl_policy") {
                if let Ok(parsed) = serde_json::from_str::<DoubleDqnAgent>(&s) {
                    engine.rl = parsed;
                }
            }
        }

        let logger = AppLogger::new_default();
        logger.log(LogCategory::Sistema, "Leo Rust nativo iniciado.");

        if let Some(ref d) = db {
            if let Ok(Some(blob)) = d.load_snn_weights() {
                if engine.snn.import_weights_bytes(&blob).is_ok() {
                    logger.log(
                        LogCategory::Snn,
                        "Pesos sinápticos SNN restaurados do SQLite.",
                    );
                }
            }
        }

        let monitor = MonitorWindow::create(&llm_config, &vision_config, &workspace_config);
        monitor.set_ia_status(&format!("Status IA: {}", llm_config.backend.label()));
        monitor.update_home_list(&workspace_config.home_dir, None);
        let ball = BallWindow::create((init_x - 90) as f32, (init_y - 100) as f32);

        let (worker_tx, worker_rx) = mpsc::channel();

        let mut avatar = LeoAvatar::default();
        let mut pixmap = Pixmap::new(AVATAR_WIDTH, AVATAR_HEIGHT).expect("pixmap avatar válido");
        avatar.paint(&mut pixmap);

        let tray_icon = create_tray_icon(&pixmap);

        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = avatar_hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_ICON;
        nid.hIcon = tray_icon;
        let tip = to_wide("Leo — Neutro (active)");
        let max = nid.szTip.len().min(tip.len());
        nid.szTip[..max].copy_from_slice(&tip[..max]);
        Shell_NotifyIconW(NIM_ADD, &nid);

        RegisterHotKey(
            avatar_hwnd,
            HOTKEY_PRIVACY_ID,
            MOD_CONTROL | MOD_ALT | MOD_SHIFT,
            b'P' as u32,
        );
        RegisterHotKey(
            avatar_hwnd,
            HOTKEY_EXIT_ID,
            MOD_CONTROL | MOD_ALT | MOD_SHIFT,
            b'B' as u32,
        );

        let privacy = PrivacyGuard::new(!vision_config.enabled);
        let surface = LayeredSurface::new(AVATAR_WIDTH, AVATAR_HEIGHT);
        let _rng = rand::rngs::StdRng::seed_from_u64(42);
        let _cfg_ref = CfgSpeaker;

        APP_STATE.with(|cell| {
            let mut st = AppState {
                engine,
                privacy,
                db,
                logger,
                llm_config,
                vision_config,
                workspace_config,
                avatar,
                pixmap,
                avatar_surface: surface,
                avatar_hwnd,
                bubble_hwnd,
                bubble_surface: None,
                bubble_hide_at: None,
                chat_hwnd,
                chat_history_hwnd,
                chat_input_hwnd,
                chat_log: "Leo: Olá! Clique duas vezes para conversar ou com o direito para abrir o Monitor.".to_string(),
                recent_chat: Vec::new(),
                dark_bg_brush,
                dark_card_brush,
                ui_font,
                monitor,
                ball,
                worker_tx,
                worker_rx,
                vision_busy: false,
                vision_tick_counter: 0,
                vision_slot_index: 0,
                last_vision: None,
                last_crop_rgba: Vec::new(),
                attention_tracker: VisualAttentionTracker::default(),
                last_anomaly_comment: Instant::now() - Duration::from_secs(60),
                chat_busy: false,
                production_busy: false,
                last_production_at: Instant::now() - Duration::from_secs(300),
                production_seq: 0,
                last_produced: None,
                tray_icon,
                timer_ms: 16,
                monitor_frame_div: 0,
                hidden_by_fullscreen: false,
                fullscreen_check_div: 0,
                x: init_x as f32,
                y: init_y as f32,
                vx: 0.0,
                vy: 0.0,
                on_ground: true,
                ground_y: avatar_ground_y(wa),
                dragging: false,
                drag_start_cursor: POINT { x: 0, y: 0 },
                drag_start_win: (init_x as f32, init_y as f32),
                drag_moved: false,
                patrol_dir: 0.0,
                patrol_timer: 2.0,
                perch_enabled: true,
                perched_hwnd: 0,
                perch_surface: None,
                media_info: MediaInfo::default(),
                media_poll_busy: false,
                last_media_poll: Instant::now() - Duration::from_secs(5),
                last_tick: Instant::now(),
                last_save: Instant::now(),
                last_window_category: "idle".to_string(),
                sleep_consolidated: false,
                last_rl_eval: Instant::now(),
                pending_organize_dir: None,
            };
            st.tick();
            st.show_bubble("Oi! Estou por aqui.", 4);
            *cell.borrow_mut() = Some(st);
        });

        ShowWindow(avatar_hwnd, SW_SHOWNOACTIVATE);
        SetTimer(avatar_hwnd, TIMER_TICK_ID, 16, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        APP_STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().take() {
                if !st.tray_icon.is_null() {
                    DestroyIcon(st.tray_icon);
                }
                if !st.ui_font.is_null() {
                    DeleteObject(st.ui_font);
                }
                if !st.dark_bg_brush.is_null() {
                    DeleteObject(st.dark_bg_brush);
                }
                if !st.dark_card_brush.is_null() {
                    DeleteObject(st.dark_card_brush);
                }
            }
        });
        let _ = MoveWindow;
        0
    }
}
