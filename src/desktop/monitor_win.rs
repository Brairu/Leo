//! Painel Monitor Neural, IA (Ollama/GGUF), Visão/OCR, Casa (Produção) e Logs.

#![cfg(windows)]

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use tiny_skia::{
    Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform,
};
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, EndPaint, InvalidateRect, SetBkColor,
    SetDIBitsToDevice, SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    HBRUSH, HDC, HFONT, PAINTSTRUCT, RGBQUAD,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetWindowTextW, RegisterClassExW, SendMessageW,
    SetWindowTextW, ShowWindow, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CBS_DROPDOWNLIST,
    CBS_HASSTRINGS, CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CS_HREDRAW,
    CS_VREDRAW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE,
    ES_READONLY, SW_HIDE, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX,
    WM_CTLCOLORSTATIC, WM_PAINT, WM_SETFONT, WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_CLIPCHILDREN, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::autonomy::{list_home_files, ProducedFile, WorkspaceConfig};
use crate::avatar::renderer::{draw_glyph_char, load_system_font};
use crate::brain::{
    scan_gguf_models, LlmBackendKind, LlmConfig, ManualImpulse,
};
use crate::desktop::vision_win::browse_for_folder;
use crate::logging::{AppLogger, LogCategory};
use crate::perception::{VisionConfig, VisionFocusMode, VisionSnapshot};

const SNN_CANVAS_W: u32 = 500;
const EM_SETSEL: u32 = 0x00B1;
const EM_SCROLLCARET: u32 = 0x00B7;
const SNN_CANVAS_H: u32 = 430;
const VISION_PREVIEW_W: u32 = 260;
const VISION_PREVIEW_H: u32 = 165;

const ID_IMP_PET: i32 = 4001;
const ID_IMP_SCARE: i32 = 4002;
const ID_IMP_FEED: i32 = 4003;
const ID_IMP_BORED: i32 = 4004;
const ID_IMP_SCOLD: i32 = 4005;

const ID_TAB_IA: i32 = 4010;
const ID_TAB_VISION: i32 = 4011;
const ID_TAB_CASA: i32 = 4012;
const ID_TAB_LOGS: i32 = 4013;

// Aba IA
const ID_IA_BACKEND: i32 = 4101;
const ID_IA_OLLAMA_URL: i32 = 4102;
const ID_IA_FETCH_OLLAMA: i32 = 4103;
const ID_IA_GGUF_DIR: i32 = 4104;
const ID_IA_BROWSE_GGUF: i32 = 4105;
const ID_IA_SCAN_GGUF: i32 = 4106;
const ID_IA_MODEL_COMBO: i32 = 4107;
const ID_IA_MODEL_MANUAL: i32 = 4108;
const ID_IA_LLAMA_CLI: i32 = 4109;
const ID_IA_SAVE: i32 = 4110;
const ID_IA_TELEMETRY: i32 = 4112;

// Aba Visão
const ID_VIS_ENABLE: i32 = 4201;
const ID_VIS_SQUARE: i32 = 4202;
const ID_VIS_TICKS: i32 = 4203;
const ID_VIS_FOCUS: i32 = 4204;
const ID_VIS_APPLY: i32 = 4205;
const ID_VIS_FORCE: i32 = 4206;
const ID_VIS_OCR: i32 = 4208;

// Aba Casa
const ID_CASA_DIR: i32 = 4301;
const ID_CASA_BROWSE: i32 = 4302;
const ID_CASA_OPEN: i32 = 4303;
const ID_CASA_AUTO: i32 = 4304;
const ID_CASA_COOLDOWN: i32 = 4305;
const ID_CASA_SAVE: i32 = 4306;
const ID_CASA_PRODUCE_NOW: i32 = 4307;
const ID_CASA_LIST: i32 = 4308;
const ID_CASA_SUMMARIZE: i32 = 4309;
const ID_CASA_ORGANIZE: i32 = 4310;

// Aba Logs
const ID_LOG_FILTER: i32 = 4401;
const ID_LOG_CLEAR: i32 = 4402;
const ID_LOG_OPEN_FILE: i32 = 4403;
const ID_LOG_TEXT: i32 = 4404;

const BST_CHECKED: usize = 1;
const BST_UNCHECKED: usize = 0;

#[derive(Debug, Clone)]
pub enum MonitorAction {
    Impulse(ManualImpulse),
    SaveLlmConfig(LlmConfig),
    FetchOllamaModels(String),
    SaveVisionConfig(VisionConfig),
    ForceOcrNow,
    SaveWorkspaceConfig(WorkspaceConfig),
    ProduceNow,
    AssistantSummarizeLatest,
    AssistantOrganizeHome,
    ClearLogs,
}

thread_local! {
    static PENDING_ACTIONS: RefCell<VecDeque<MonitorAction>> = const { RefCell::new(VecDeque::new()) };
    static MONITOR_HANDLE: RefCell<Option<MonitorStateRef>> = const { RefCell::new(None) };
    static MONITOR_CARD_BRUSH: Cell<HBRUSH> = const { Cell::new(null_mut()) };
}

struct MonitorStateRef {
    hwnd: HWND,
    active_tab: usize,
    snn_bgra: Vec<u8>,
    vision_bgra: Vec<u8>,

    tab_ia_ctrls: Vec<HWND>,
    tab_vis_ctrls: Vec<HWND>,
    tab_casa_ctrls: Vec<HWND>,
    tab_log_ctrls: Vec<HWND>,

    // Controles IA
    ia_backend: HWND,
    ia_ollama_url: HWND,
    ia_gguf_dir: HWND,
    ia_model_combo: HWND,
    ia_model_manual: HWND,
    ia_llama_cli: HWND,
    ia_status: HWND,
    ia_telemetry: HWND,
    ollama_models_cache: Vec<String>,
    gguf_models_cache: Vec<String>,

    // Controles Visão
    vis_enable: HWND,
    vis_square: HWND,
    vis_ticks: HWND,
    vis_focus: HWND,
    vis_metrics: HWND,
    vis_ocr: HWND,

    // Controles Casa
    casa_dir: HWND,
    casa_auto: HWND,
    casa_cooldown: HWND,
    casa_list: HWND,

    // Controles Logs
    log_filter: HWND,
    log_text: HWND,
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn get_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 1024];
    unsafe {
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len <= 0 {
            String::new()
        } else {
            String::from_utf16_lossy(&buf[..len as usize])
        }
    }
}

fn set_text(hwnd: HWND, text: &str) {
    let w = to_wide(text);
    unsafe {
        SetWindowTextW(hwnd, w.as_ptr());
    }
}

fn push_action(act: MonitorAction) {
    PENDING_ACTIONS.with(|q| q.borrow_mut().push_back(act));
}

pub fn drain_monitor_actions() -> Vec<MonitorAction> {
    PENDING_ACTIONS.with(|q| q.borrow_mut().drain(..).collect())
}

pub struct MonitorWindow {
    pub hwnd: HWND,
    snn_pixmap: Pixmap,
    vision_pixmap: Pixmap,
    ui_font: HFONT,
    mono_font: HFONT,
    last_telemetry: String,
    last_ocr_text: String,
    last_log_count: usize,
    last_log_filter: usize,
}

impl MonitorWindow {
    pub fn create(
        llm: &LlmConfig,
        vision: &VisionConfig,
        workspace: &WorkspaceConfig,
    ) -> Self {
        unsafe {
            let hinst = GetModuleHandleW(null());
            let cls_name = to_wide("LeoMonitorWindowClass");
            let dark_bg = CreateSolidBrush(0x0014100E as COLORREF);
            let dark_card = CreateSolidBrush(0x00221B17 as COLORREF);
            MONITOR_CARD_BRUSH.with(|b| b.set(dark_card));

            let mut wc: WNDCLASSEXW = std::mem::zeroed();
            wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
            wc.style = CS_HREDRAW | CS_VREDRAW;
            wc.lpfnWndProc = Some(monitor_wnd_proc);
            wc.hInstance = hinst;
            wc.hbrBackground = dark_bg;
            wc.lpszClassName = cls_name.as_ptr();
            RegisterClassExW(&wc);

            let title = to_wide("Leo — Monitor Neural, IA, Visão & Casa");
            let hwnd = CreateWindowExW(
                0,
                cls_name.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN,
                60,
                40,
                980,
                680,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );

            let ui_font_name = to_wide("Segoe UI");
            let ui_font = CreateFontW(
                16, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0, ui_font_name.as_ptr(),
            );
            let mono_name = to_wide("Consolas");
            let mono_font = CreateFontW(
                15, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0, mono_name.as_ptr(),
            );

            let static_cls = to_wide("STATIC");
            let btn_cls = to_wide("BUTTON");
            let edit_cls = to_wide("EDIT");
            let combo_cls = to_wide("COMBOBOX");

            let mk_lbl = |x: i32, y: i32, w: i32, h: i32, txt: &str| -> HWND {
                let wt = to_wide(txt);
                let c = CreateWindowExW(
                    0,
                    static_cls.as_ptr(),
                    wt.as_ptr(),
                    WS_CHILD | WS_VISIBLE,
                    x,
                    y,
                    w,
                    h,
                    hwnd,
                    null_mut(),
                    hinst,
                    null(),
                );
                SendMessageW(c, WM_SETFONT, ui_font as usize, 1);
                c
            };

            let mk_btn = |x: i32, y: i32, w: i32, h: i32, id: i32, txt: &str| -> HWND {
                let wt = to_wide(txt);
                let c = CreateWindowExW(
                    0,
                    btn_cls.as_ptr(),
                    wt.as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                    x,
                    y,
                    w,
                    h,
                    hwnd,
                    id as _,
                    hinst,
                    null(),
                );
                SendMessageW(c, WM_SETFONT, ui_font as usize, 1);
                c
            };

            let mk_chk = |x: i32, y: i32, w: i32, h: i32, id: i32, txt: &str| -> HWND {
                let wt = to_wide(txt);
                let c = CreateWindowExW(
                    0,
                    btn_cls.as_ptr(),
                    wt.as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | (BS_AUTOCHECKBOX as u32),
                    x,
                    y,
                    w,
                    h,
                    hwnd,
                    id as _,
                    hinst,
                    null(),
                );
                SendMessageW(c, WM_SETFONT, ui_font as usize, 1);
                c
            };

            let mk_edit = |x: i32, y: i32, w: i32, h: i32, id: i32, txt: &str, multi: bool, ro: bool| -> HWND {
                let wt = to_wide(txt);
                let mut style = WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP;
                if multi {
                    style |= WS_VSCROLL | (ES_MULTILINE as u32) | (ES_AUTOVSCROLL as u32);
                } else {
                    style |= ES_AUTOHSCROLL as u32;
                }
                if ro {
                    style |= ES_READONLY as u32;
                }
                let c = CreateWindowExW(
                    0,
                    edit_cls.as_ptr(),
                    wt.as_ptr(),
                    style,
                    x,
                    y,
                    w,
                    h,
                    hwnd,
                    id as _,
                    hinst,
                    null(),
                );
                SendMessageW(c, WM_SETFONT, if multi { mono_font } else { ui_font } as usize, 1);
                c
            };

            let mk_combo = |x: i32, y: i32, w: i32, h: i32, id: i32| -> HWND {
                let c = CreateWindowExW(
                    0,
                    combo_cls.as_ptr(),
                    null(),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_TABSTOP
                        | WS_VSCROLL
                        | (CBS_DROPDOWNLIST as u32)
                        | (CBS_HASSTRINGS as u32),
                    x,
                    y,
                    w,
                    h,
                    hwnd,
                    id as _,
                    hinst,
                    null(),
                );
                SendMessageW(c, WM_SETFONT, ui_font as usize, 1);
                c
            };

            // Lado esquerdo: título SNN + Injetor de Impulsos abaixo do canvas (500x430 em x=12, y=32)
            mk_lbl(12, 10, 500, 18, "REDE NEURAL PULSADA (SNN 470 NEURÔNIOS)");
            mk_lbl(12, 472, 500, 18, "INJETOR MANUAL DE IMPULSOS");
            mk_btn(12, 496, 160, 32, ID_IMP_PET, "Fazer Carinho");
            mk_btn(180, 496, 160, 32, ID_IMP_SCARE, "Assustar");
            mk_btn(348, 496, 164, 32, ID_IMP_FEED, "Alimentar");
            mk_btn(12, 536, 244, 32, ID_IMP_BORED, "Forçar Tédio");
            mk_btn(268, 536, 244, 32, ID_IMP_SCOLD, "Repreender");

            // Abas lado direito (x=526)
            mk_btn(526, 10, 108, 28, ID_TAB_IA, "Telemetria & IA");
            mk_btn(638, 10, 100, 28, ID_TAB_VISION, "Visão & OCR");
            mk_btn(742, 10, 118, 28, ID_TAB_CASA, "Casa & Produção");
            mk_btn(864, 10, 92, 28, ID_TAB_LOGS, "Logs");

            // --- ABA 0: Telemetria & IA ---
            let mut tab_ia = Vec::new();
            tab_ia.push(mk_lbl(526, 48, 110, 20, "Backend IA:"));
            let ia_backend = mk_combo(640, 45, 316, 120, ID_IA_BACKEND);
            for opt in ["Offline (CFG)", "Ollama (HTTP local)", "Pasta GGUF local"] {
                let w = to_wide(opt);
                SendMessageW(ia_backend, CB_ADDSTRING, 0, w.as_ptr() as isize);
            }
            let b_idx = match llm.backend {
                LlmBackendKind::OfflineCfg => 0,
                LlmBackendKind::Ollama => 1,
                LlmBackendKind::GgufFolder => 2,
            };
            SendMessageW(ia_backend, CB_SETCURSEL, b_idx, 0);
            tab_ia.push(ia_backend);

            tab_ia.push(mk_lbl(526, 78, 110, 20, "URL Ollama:"));
            let ia_ollama_url = mk_edit(640, 75, 200, 24, ID_IA_OLLAMA_URL, &llm.ollama_url, false, false);
            tab_ia.push(ia_ollama_url);
            tab_ia.push(mk_btn(846, 75, 110, 24, ID_IA_FETCH_OLLAMA, "Buscar Modelos"));

            tab_ia.push(mk_lbl(526, 108, 110, 20, "Pasta GGUF:"));
            let ia_gguf_dir = mk_edit(640, 105, 170, 24, ID_IA_GGUF_DIR, &llm.gguf_dir, false, false);
            tab_ia.push(ia_gguf_dir);
            tab_ia.push(mk_btn(814, 105, 68, 24, ID_IA_BROWSE_GGUF, "Pasta..."));
            tab_ia.push(mk_btn(886, 105, 70, 24, ID_IA_SCAN_GGUF, "Escanear"));

            tab_ia.push(mk_lbl(526, 138, 110, 20, "Modelos:"));
            let ia_model_combo = mk_combo(640, 135, 316, 160, ID_IA_MODEL_COMBO);
            tab_ia.push(ia_model_combo);

            tab_ia.push(mk_lbl(526, 168, 110, 20, "Modelo Manual:"));
            let manual_init = if llm.backend == LlmBackendKind::GgufFolder {
                &llm.gguf_file
            } else {
                &llm.ollama_model
            };
            let ia_model_manual = mk_edit(640, 165, 316, 24, ID_IA_MODEL_MANUAL, manual_init, false, false);
            tab_ia.push(ia_model_manual);

            tab_ia.push(mk_lbl(526, 198, 110, 20, "llama-cli.exe:"));
            let ia_llama_cli = mk_edit(640, 195, 200, 24, ID_IA_LLAMA_CLI, &llm.llama_cli_path, false, false);
            tab_ia.push(ia_llama_cli);
            tab_ia.push(mk_btn(846, 195, 110, 24, ID_IA_SAVE, "Salvar Config IA"));

            let ia_status = mk_lbl(526, 228, 430, 20, "Status IA: Offline (CFG)");
            tab_ia.push(ia_status);

            tab_ia.push(mk_lbl(526, 254, 430, 18, "TELEMETRIA PAD, SNN, NECESSIDADES & GENOMA:"));
            let ia_telemetry = mk_edit(526, 276, 430, 354, ID_IA_TELEMETRY, "", true, true);
            tab_ia.push(ia_telemetry);

            // --- ABA 1: Visão & OCR ---
            let mut tab_vis = Vec::new();
            let vis_enable = mk_chk(526, 48, 250, 22, ID_VIS_ENABLE, "Ativar Visão + OCR (Opt-in)");
            SendMessageW(
                vis_enable,
                BM_SETCHECK,
                if vision.enabled { BST_CHECKED } else { BST_UNCHECKED },
                0,
            );
            tab_vis.push(vis_enable);
            tab_vis.push(mk_btn(836, 46, 120, 24, ID_VIS_FORCE, "Forçar OCR Agora"));

            tab_vis.push(mk_lbl(526, 78, 115, 20, "Quadrado (px):"));
            let vis_square = mk_edit(644, 75, 65, 24, ID_VIS_SQUARE, &vision.square_size.to_string(), false, false);
            tab_vis.push(vis_square);

            tab_vis.push(mk_lbl(720, 78, 100, 20, "Troca (ticks):"));
            let vis_ticks = mk_edit(822, 75, 60, 24, ID_VIS_TICKS, &vision.interest_switch_ticks.to_string(), false, false);
            tab_vis.push(vis_ticks);
            tab_vis.push(mk_btn(888, 75, 68, 24, ID_VIS_APPLY, "Aplicar"));

            tab_vis.push(mk_lbl(526, 108, 115, 20, "Modo de Foco:"));
            let vis_focus = mk_combo(644, 105, 312, 120, ID_VIS_FOCUS);
            for opt in [
                "Automático (alterna por ticks)",
                "Seguir Cursor",
                "Centro da Janela Ativa",
            ] {
                let w = to_wide(opt);
                SendMessageW(vis_focus, CB_ADDSTRING, 0, w.as_ptr() as isize);
            }
            let f_idx = match vision.focus_mode {
                VisionFocusMode::AutoSwitch => 0,
                VisionFocusMode::FollowCursor => 1,
                VisionFocusMode::WindowCenter => 2,
            };
            SendMessageW(vis_focus, CB_SETCURSEL, f_idx, 0);
            tab_vis.push(vis_focus);

            // Preview fica em (526, 140) com 260x165; métricas à direita do preview
            let vis_metrics = mk_lbl(794, 140, 162, 165, "Aguardando captura...");
            tab_vis.push(vis_metrics);

            tab_vis.push(mk_lbl(526, 314, 430, 18, "TEXTO LIDO PELO OCR (SANITIZADO):"));
            let vis_ocr = mk_edit(526, 336, 430, 294, ID_VIS_OCR, "", true, true);
            tab_vis.push(vis_ocr);

            // --- ABA 2: Casa & Produção ---
            let mut tab_casa = Vec::new();
            tab_casa.push(mk_lbl(526, 48, 430, 20, "Pasta Casa do Leo (onde ele cria .txt, .md, .py quando entediado):"));
            let casa_dir = mk_edit(526, 72, 260, 24, ID_CASA_DIR, &workspace.home_dir, false, false);
            tab_casa.push(casa_dir);
            tab_casa.push(mk_btn(792, 72, 78, 24, ID_CASA_BROWSE, "Pasta..."));
            tab_casa.push(mk_btn(874, 72, 82, 24, ID_CASA_OPEN, "Abrir Pasta"));

            let casa_auto = mk_chk(526, 106, 250, 22, ID_CASA_AUTO, "Produzir automaticamente no tédio");
            SendMessageW(
                casa_auto,
                BM_SETCHECK,
                if workspace.auto_produce_when_bored { BST_CHECKED } else { BST_UNCHECKED },
                0,
            );
            tab_casa.push(casa_auto);

            tab_casa.push(mk_lbl(782, 106, 86, 20, "Cooldown (s):"));
            let casa_cooldown = mk_edit(870, 104, 86, 24, ID_CASA_COOLDOWN, &workspace.cooldown_secs.to_string(), false, false);
            tab_casa.push(casa_cooldown);

            tab_casa.push(mk_btn(526, 138, 160, 28, ID_CASA_SAVE, "Salvar Config Casa"));
            tab_casa.push(mk_btn(696, 138, 260, 28, ID_CASA_PRODUCE_NOW, "Produzir Arquivo Agora"));

            tab_casa.push(mk_btn(526, 172, 210, 26, ID_CASA_SUMMARIZE, "Resumir Último Arquivo"));
            tab_casa.push(mk_btn(744, 172, 212, 26, ID_CASA_ORGANIZE, "Organizar Casa (Confirmar)"));

            tab_casa.push(mk_lbl(526, 206, 430, 18, "ARQUIVOS NA CASA & ÚLTIMA PRODUÇÃO:"));
            let casa_list = mk_edit(526, 228, 430, 402, ID_CASA_LIST, "", true, true);
            tab_casa.push(casa_list);

            // --- ABA 3: Logs ---
            let mut tab_logs = Vec::new();
            tab_logs.push(mk_lbl(526, 48, 60, 20, "Filtro:"));
            let log_filter = mk_combo(590, 45, 160, 140, ID_LOG_FILTER);
            for opt in ["Todos", "IA", "Visão/OCR", "SNN/PAD", "Casa", "Sistema"] {
                let w = to_wide(opt);
                SendMessageW(log_filter, CB_ADDSTRING, 0, w.as_ptr() as isize);
            }
            SendMessageW(log_filter, CB_SETCURSEL, 0, 0);
            tab_logs.push(log_filter);
            tab_logs.push(mk_btn(758, 45, 86, 24, ID_LOG_CLEAR, "Limpar"));
            tab_logs.push(mk_btn(850, 45, 106, 24, ID_LOG_OPEN_FILE, "Abrir leo.log"));

            let log_text = mk_edit(526, 78, 430, 552, ID_LOG_TEXT, "", true, true);
            tab_logs.push(log_text);

            let gguf_init = if !llm.gguf_dir.trim().is_empty() {
                scan_gguf_models(Path::new(llm.gguf_dir.trim()))
                    .into_iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect()
            } else {
                Vec::new()
            };

            let state_ref = MonitorStateRef {
                hwnd,
                active_tab: 0,
                snn_bgra: vec![0; (SNN_CANVAS_W * SNN_CANVAS_H * 4) as usize],
                vision_bgra: vec![0; (VISION_PREVIEW_W * VISION_PREVIEW_H * 4) as usize],
                tab_ia_ctrls: tab_ia,
                tab_vis_ctrls: tab_vis,
                tab_casa_ctrls: tab_casa,
                tab_log_ctrls: tab_logs,
                ia_backend,
                ia_ollama_url,
                ia_gguf_dir,
                ia_model_combo,
                ia_model_manual,
                ia_llama_cli,
                ia_status,
                ia_telemetry,
                ollama_models_cache: Vec::new(),
                gguf_models_cache: gguf_init,
                vis_enable,
                vis_square,
                vis_ticks,
                vis_focus,
                vis_metrics,
                vis_ocr,
                casa_dir,
                casa_auto,
                casa_cooldown,
                casa_list,
                log_filter,
                log_text,
            };

            MONITOR_HANDLE.with(|cell| *cell.borrow_mut() = Some(state_ref));
            switch_tab(0);
            refresh_model_combo();

            Self {
                hwnd,
                snn_pixmap: Pixmap::new(SNN_CANVAS_W, SNN_CANVAS_H).unwrap(),
                vision_pixmap: Pixmap::new(VISION_PREVIEW_W, VISION_PREVIEW_H).unwrap(),
                ui_font,
                mono_font,
                last_telemetry: String::new(),
                last_ocr_text: String::new(),
                last_log_count: usize::MAX,
                last_log_filter: 0,
            }
        }
    }

    pub fn show(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_SHOW);
        }
    }

    pub fn is_visible(&self) -> bool {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(self.hwnd) != 0 }
    }

    pub fn set_ollama_models(&self, models: Vec<String>) {
        MONITOR_HANDLE.with(|cell| {
            if let Some(ref mut st) = *cell.borrow_mut() {
                st.ollama_models_cache = models;
            }
        });
        refresh_model_combo();
    }

    pub fn set_ia_status(&self, status: &str) {
        MONITOR_HANDLE.with(|cell| {
            if let Some(ref st) = *cell.borrow() {
                set_text(st.ia_status, status);
            }
        });
    }

    pub fn update_home_list(&self, home_dir: &str, last_file: Option<&ProducedFile>) {
        let mut lines = Vec::new();
        if let Some(pf) = last_file {
            lines.push(format!(
                "Última criação ({} - {} bytes): {}",
                pf.created_at, pf.bytes, pf.filename
            ));
            lines.push(format!("Prévia:\r\n{}\r\n", pf.preview.replace('\n', "\r\n")));
            lines.push("----------------------------------------".to_string());
        }
        let path = Path::new(home_dir.trim());
        if path.is_dir() {
            let files = list_home_files(path);
            if files.is_empty() {
                lines.push("Pasta Casa vazia (nenhum arquivo ainda).".to_string());
            } else {
                lines.push(format!("Arquivos em {}:", path.display()));
                for f in files {
                    lines.push(format!("  • {f}"));
                }
            }
        } else {
            lines.push("Escolha uma pasta Casa acima para o Leo criar arquivos.".to_string());
        }

        let joined = lines.join("\r\n");
        MONITOR_HANDLE.with(|cell| {
            if let Some(ref st) = *cell.borrow() {
                set_text(st.casa_list, &joined);
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn refresh(
        &mut self,
        v_in: &[f32],
        sp_in: &[bool],
        v_mid: &[f32],
        sp_mid: &[bool],
        v_out: &[f32],
        sp_out: &[bool],
        telemetry_text: &str,
        vision_snap: Option<&VisionSnapshot>,
        logger: &AppLogger,
    ) {
        if !self.is_visible() {
            return;
        }

        // 1. Renderizar Canvas SNN
        render_snn_canvas(
            &mut self.snn_pixmap,
            v_in,
            sp_in,
            v_mid,
            sp_mid,
            v_out,
            sp_out,
        );

        // 2. Renderizar Preview Visão (se na aba 1)
        let active_tab = MONITOR_HANDLE.with(|cell| cell.borrow().as_ref().map(|s| s.active_tab).unwrap_or(0));
        if active_tab == 1 {
            render_vision_preview(&mut self.vision_pixmap, vision_snap);
            if let Some(vs) = vision_snap {
                let anom_txt = vs.anomaly.as_deref().unwrap_or("Nenhuma");
                let metrics = format!(
                    "Foco: {}\nRect: {}x{} | SoM: {}\nLat: {}ms | Δ: {:.1}%\nErro Pred: {:.2}\nApp: {} ({})\nAnomalia: {}",
                    vs.focus_label,
                    vs.crop_w,
                    vs.crop_h,
                    vs.regions.len(),
                    vs.latency_ms,
                    vs.change_score * 100.0,
                    vs.prediction_error,
                    vs.app_category,
                    if vs.blocked_by_privacy { "BLOQ" } else { "OK" },
                    anom_txt
                );
                let ocr_disp = if vs.blocked_by_privacy {
                    "[Bloqueado pelo PrivacyGuard]".to_string()
                } else if vs.ocr_text.is_empty() {
                    "[Sem texto detectado neste recorte]".to_string()
                } else {
                    vs.ocr_text.replace('\n', "\r\n")
                };
                MONITOR_HANDLE.with(|cell| {
                    if let Some(ref st) = *cell.borrow() {
                        set_text(st.vis_metrics, &metrics);
                        if ocr_disp != self.last_ocr_text {
                            set_text(st.vis_ocr, &ocr_disp);
                            self.last_ocr_text = ocr_disp;
                        }
                    }
                });
            }
        }

        // 3. Atualizar telemetria se mudou
        if telemetry_text != self.last_telemetry {
            self.last_telemetry = telemetry_text.to_string();
            MONITOR_HANDLE.with(|cell| {
                if let Some(ref st) = *cell.borrow() {
                    set_text(st.ia_telemetry, telemetry_text);
                }
            });
        }

        // 4. Atualizar Logs se na aba 3
        if active_tab == 3 {
            let filter_idx = MONITOR_HANDLE.with(|cell| {
                cell.borrow()
                    .as_ref()
                    .map(|s| unsafe { SendMessageW(s.log_filter, CB_GETCURSEL, 0, 0) as usize })
                    .unwrap_or(0)
            });
            let cat = match filter_idx {
                1 => Some(LogCategory::Ia),
                2 => Some(LogCategory::Visao),
                3 => Some(LogCategory::Snn),
                4 => Some(LogCategory::Casa),
                5 => Some(LogCategory::Sistema),
                _ => None,
            };
            let entries = logger.entries(cat);
            if entries.len() != self.last_log_count || filter_idx != self.last_log_filter {
                self.last_log_count = entries.len();
                self.last_log_filter = filter_idx;
                let text = entries
                    .iter()
                    .map(|e| e.format_line())
                    .collect::<Vec<_>>()
                    .join("\r\n");
                MONITOR_HANDLE.with(|cell| {
                    if let Some(ref st) = *cell.borrow() {
                        set_text(st.log_text, &text);
                        let len = text.encode_utf16().count() as isize;
                        unsafe {
                            SendMessageW(st.log_text, EM_SETSEL, len as usize, len);
                            SendMessageW(st.log_text, EM_SCROLLCARET, 0, 0);
                        }
                    }
                });
            }
        }

        // Copiar buffers BGRA e invalidar áreas dos canvas
        MONITOR_HANDLE.with(|cell| {
            if let Some(ref mut st) = *cell.borrow_mut() {
                rgba_to_bgra(self.snn_pixmap.data(), &mut st.snn_bgra);
                if active_tab == 1 {
                    rgba_to_bgra(self.vision_pixmap.data(), &mut st.vision_bgra);
                }
            }
        });

        unsafe {
            let rc_snn = RECT {
                left: 12,
                top: 32,
                right: 12 + SNN_CANVAS_W as i32,
                bottom: 32 + SNN_CANVAS_H as i32,
            };
            InvalidateRect(self.hwnd, &rc_snn, 0);
            if active_tab == 1 {
                let rc_vis = RECT {
                    left: 526,
                    top: 140,
                    right: 526 + VISION_PREVIEW_W as i32,
                    bottom: 140 + VISION_PREVIEW_H as i32,
                };
                InvalidateRect(self.hwnd, &rc_vis, 0);
            }
        }
    }
}

impl Drop for MonitorWindow {
    fn drop(&mut self) {
        unsafe {
            if !self.ui_font.is_null() {
                DeleteObject(self.ui_font);
            }
            if !self.mono_font.is_null() {
                DeleteObject(self.mono_font);
            }
        }
    }
}

fn rgba_to_bgra(src: &[u8], dst: &mut [u8]) {
    let count = (src.len() / 4).min(dst.len() / 4);
    for i in 0..count {
        let o = i * 4;
        dst[o] = src[o + 2];
        dst[o + 1] = src[o + 1];
        dst[o + 2] = src[o];
        dst[o + 3] = src[o + 3];
    }
}

fn switch_tab(tab: usize) {
    let mut show_ops: Vec<(HWND, i32)> = Vec::new();
    let mut target_hwnd: HWND = null_mut();
    MONITOR_HANDLE.with(|cell| {
        if let Some(ref mut st) = *cell.borrow_mut() {
            st.active_tab = tab;
            target_hwnd = st.hwnd;
            let groups = [
                (0usize, &st.tab_ia_ctrls),
                (1usize, &st.tab_vis_ctrls),
                (2usize, &st.tab_casa_ctrls),
                (3usize, &st.tab_log_ctrls),
            ];
            for (idx, ctrls) in groups {
                let cmd = if idx == tab { SW_SHOW } else { SW_HIDE };
                for &h in ctrls {
                    show_ops.push((h, cmd));
                }
            }
        }
    });
    // Chama ShowWindow/InvalidateRect fora do borrow_mut para evitar reentrância Win32
    for (h, cmd) in show_ops {
        unsafe {
            ShowWindow(h, cmd);
        }
    }
    if !target_hwnd.is_null() {
        unsafe {
            InvalidateRect(target_hwnd, null(), 1);
        }
    }
}

fn refresh_model_combo() {
    MONITOR_HANDLE.with(|cell| {
        let borrow = cell.borrow();
        let Some(ref st) = *borrow else {
            return;
        };
        let backend_sel = unsafe { SendMessageW(st.ia_backend, CB_GETCURSEL, 0, 0) };
        unsafe {
            SendMessageW(st.ia_model_combo, CB_RESETCONTENT, 0, 0);
        }
        let items: &[String] = if backend_sel == 2 {
            &st.gguf_models_cache
        } else {
            &st.ollama_models_cache
        };
        for item in items {
            let w = to_wide(item);
            unsafe {
                SendMessageW(st.ia_model_combo, CB_ADDSTRING, 0, w.as_ptr() as isize);
            }
        }
        if !items.is_empty() {
            unsafe {
                SendMessageW(st.ia_model_combo, CB_SETCURSEL, 0, 0);
            }
        }
    });
}

fn render_snn_canvas(
    pixmap: &mut Pixmap,
    v_in: &[f32],
    sp_in: &[bool],
    v_mid: &[f32],
    sp_mid: &[bool],
    v_out: &[f32],
    sp_out: &[bool],
) {
    pixmap.fill(Color::from_rgba8(0x09, 0x09, 0x0A, 255));
    let w = pixmap.width() as f32;
    let h = pixmap.height() as f32;
    let col_w = w / 3.0;
    let font = load_system_font();

    type SnnLayerSpec<'a> = (&'a str, &'a [f32], &'a [bool], f32, [u8; 3]);
    let layers: [SnnLayerSpec<'_>; 3] = [
        ("Entradas (120)", v_in, sp_in, 0.0, [0x00, 0xF5, 0xFF]),
        ("Interneurônios (250)", v_mid, sp_mid, col_w, [0xFF, 0xD7, 0x00]),
        ("Saídas (100)", v_out, sp_out, col_w * 2.0, [0xFF, 0x00, 0x7F]),
    ];

    for (title, v_arr, sp_arr, x_off, base_rgb) in layers {
        if let Some(ref f) = font {
            let mut cx = x_off + 10.0;
            for ch in title.chars() {
                draw_glyph_char(pixmap, f, ch, 12.5, cx, 18.0, [0x94, 0xA3, 0xB8, 255], Transform::identity());
                cx += 7.0;
            }
        }

        let total = v_arr.len();
        let cols = 10usize;
        let rows = total.div_ceil(cols).max(1);
        let cell_w = (col_w - 20.0) / cols as f32;
        let cell_h = (h - 42.0) / rows as f32;
        let r = (cell_w.min(cell_h) * 0.42).max(2.0);

        for (idx, &raw_val) in v_arr.iter().enumerate() {
            let val = raw_val.clamp(0.0, 1.0);
            let spiked = sp_arr.get(idx).copied().unwrap_or(false);
            let row = idx / cols;
            let col = idx % cols;
            let cx = x_off + 10.0 + col as f32 * cell_w + cell_w * 0.5;
            let cy = 32.0 + row as f32 * cell_h + cell_h * 0.5;

            let mut pb = PathBuilder::new();
            pb.push_circle(cx, cy, r);
            if let Some(circle) = pb.finish() {
                let mut paint = Paint {
                    anti_alias: true,
                    ..Default::default()
                };
                if spiked {
                    paint.set_color_rgba8(255, 255, 255, 255);
                } else {
                    let alpha = (val * 255.0).round().clamp(42.0, 255.0) as u8;
                    paint.set_color_rgba8(base_rgb[0], base_rgb[1], base_rgb[2], alpha);
                }
                pixmap.fill_path(&circle, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }
    }
}

fn render_vision_preview(pixmap: &mut Pixmap, snap: Option<&VisionSnapshot>) {
    pixmap.fill(Color::from_rgba8(0x09, 0x09, 0x0A, 255));
    let pw = pixmap.width();
    let ph = pixmap.height();

    if let Some(vs) = snap {
        if !vs.crop_rgba.is_empty() && vs.crop_w > 0 && vs.crop_h > 0 && !vs.blocked_by_privacy {
            let dst = pixmap.data_mut();
            for y in 0..ph {
                let sy = ((y as u64 * vs.crop_h as u64) / ph as u64) as usize;
                for x in 0..pw {
                    let sx = ((x as u64 * vs.crop_w as u64) / pw as u64) as usize;
                    let si = (sy * vs.crop_w as usize + sx) * 4;
                    let di = ((y * pw + x) * 4) as usize;
                    if si + 3 < vs.crop_rgba.len() {
                        dst[di] = vs.crop_rgba[si];
                        dst[di + 1] = vs.crop_rgba[si + 1];
                        dst[di + 2] = vs.crop_rgba[si + 2];
                        dst[di + 3] = 255;
                    }
                }
            }

            // Desenhar caixas Set-of-Mark (#1..#6) sobre o preview
            let sx_scale = pw as f32 / vs.crop_w as f32;
            let sy_scale = ph as f32 / vs.crop_h as f32;
            let font = load_system_font();
            for reg in &vs.regions {
                let rx = (reg.x as f32 * sx_scale).clamp(1.0, pw as f32 - 4.0);
                let ry = (reg.y as f32 * sy_scale).clamp(1.0, ph as f32 - 4.0);
                let rw = (reg.w as f32 * sx_scale).max(4.0).min(pw as f32 - rx - 1.0);
                let rh = (reg.h as f32 * sy_scale).max(4.0).min(ph as f32 - ry - 1.0);
                if let Some(box_rect) = Rect::from_xywh(rx, ry, rw, rh) {
                    let path = PathBuilder::from_rect(box_rect);
                    let mut p = Paint::default();
                    p.set_color_rgba8(0xFB, 0xBF, 0x24, 220);
                    pixmap.stroke_path(
                        &path,
                        &p,
                        &Stroke {
                            width: 1.5,
                            ..Stroke::default()
                        },
                        Transform::identity(),
                        None,
                    );
                }
                if let Some(ref f) = font {
                    let tag = format!("#{}", reg.id);
                    let mut tx = rx + 2.0;
                    for ch in tag.chars() {
                        draw_glyph_char(
                            pixmap,
                            f,
                            ch,
                            11.0,
                            tx,
                            (ry + 11.0).min(ph as f32 - 2.0),
                            [0xFB, 0xBF, 0x24, 255],
                            Transform::identity(),
                        );
                        tx += 6.5;
                    }
                }
            }
        }
    }

    if let Some(rect) = Rect::from_xywh(1.0, 1.0, pw as f32 - 2.0, ph as f32 - 2.0) {
        let path = PathBuilder::from_rect(rect);
        let mut paint = Paint::default();
        paint.set_color_rgba8(0x38, 0xBD, 0xF8, 255);
        pixmap.stroke_path(
            &path,
            &paint,
            &Stroke {
                width: 2.0,
                ..Stroke::default()
            },
            Transform::identity(),
            None,
        );
    }
}

fn blit_bgra(hdc: HDC, x: i32, y: i32, w: u32, h: u32, bgra: &[u8]) {
    if bgra.len() < (w as usize * h as usize * 4) {
        return;
    }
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
    unsafe {
        SetDIBitsToDevice(
            hdc,
            x,
            y,
            w,
            h,
            0,
            0,
            0,
            h,
            bgra.as_ptr() as *const _,
            &bmi,
            DIB_RGB_COLORS,
        );
    }
}

unsafe extern "system" fn monitor_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, 0x00F9F5F1);
            SetBkColor(hdc, 0x00221B17);
            let brush = MONITOR_CARD_BRUSH.with(|b| b.get());
            brush as LRESULT
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            MONITOR_HANDLE.with(|cell| {
                if let Ok(borrow) = cell.try_borrow() {
                    if let Some(ref st) = *borrow {
                        blit_bgra(hdc, 12, 32, SNN_CANVAS_W, SNN_CANVAS_H, &st.snn_bgra);
                        if st.active_tab == 1 {
                            blit_bgra(hdc, 526, 140, VISION_PREVIEW_W, VISION_PREVIEW_H, &st.vision_bgra);
                        }
                    }
                }
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            match id {
                ID_IMP_PET => push_action(MonitorAction::Impulse(ManualImpulse::Carinho)),
                ID_IMP_SCARE => push_action(MonitorAction::Impulse(ManualImpulse::Assustar)),
                ID_IMP_FEED => push_action(MonitorAction::Impulse(ManualImpulse::Alimentar)),
                ID_IMP_BORED => push_action(MonitorAction::Impulse(ManualImpulse::Tedio)),
                ID_IMP_SCOLD => push_action(MonitorAction::Impulse(ManualImpulse::Repreender)),
                ID_TAB_IA => switch_tab(0),
                ID_TAB_VISION => switch_tab(1),
                ID_TAB_CASA => switch_tab(2),
                ID_TAB_LOGS => switch_tab(3),
                ID_IA_BACKEND => {
                    let notif = ((wparam >> 16) & 0xFFFF) as u32;
                    if notif == 1 {
                        refresh_model_combo();
                    }
                }
                ID_IA_MODEL_COMBO => {
                    let notif = ((wparam >> 16) & 0xFFFF) as u32;
                    if notif == 1 {
                        MONITOR_HANDLE.with(|cell| {
                            if let Some(ref st) = *cell.borrow() {
                                let backend_sel = SendMessageW(st.ia_backend, CB_GETCURSEL, 0, 0);
                                let idx = SendMessageW(st.ia_model_combo, CB_GETCURSEL, 0, 0) as usize;
                                let list = if backend_sel == 2 {
                                    &st.gguf_models_cache
                                } else {
                                    &st.ollama_models_cache
                                };
                                if let Some(val) = list.get(idx) {
                                    set_text(st.ia_model_manual, val);
                                }
                            }
                        });
                    }
                }
                ID_IA_FETCH_OLLAMA => {
                    let url = MONITOR_HANDLE.with(|cell| {
                        cell.borrow()
                            .as_ref()
                            .map(|s| get_text(s.ia_ollama_url))
                            .unwrap_or_default()
                    });
                    push_action(MonitorAction::FetchOllamaModels(url));
                }
                ID_IA_BROWSE_GGUF => {
                    if let Some(folder) = browse_for_folder(hwnd, "Escolha a pasta com modelos .gguf") {
                        let found: Vec<String> = scan_gguf_models(Path::new(&folder))
                            .into_iter()
                            .map(|p| p.to_string_lossy().into_owned())
                            .collect();
                        let first = found.first().cloned();
                        let ctrls = MONITOR_HANDLE.with(|cell| {
                            if let Some(ref mut st) = *cell.borrow_mut() {
                                st.gguf_models_cache = found;
                                Some((st.ia_gguf_dir, st.ia_model_manual))
                            } else {
                                None
                            }
                        });
                        if let Some((dir_hwnd, man_hwnd)) = ctrls {
                            set_text(dir_hwnd, &folder);
                            if let Some(f) = first {
                                set_text(man_hwnd, &f);
                            }
                        }
                        refresh_model_combo();
                    }
                }
                ID_IA_SCAN_GGUF => {
                    let dir = MONITOR_HANDLE.with(|cell| {
                        cell.borrow()
                            .as_ref()
                            .map(|s| get_text(s.ia_gguf_dir))
                            .unwrap_or_default()
                    });
                    let found: Vec<String> = scan_gguf_models(Path::new(dir.trim()))
                        .into_iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect();
                    let first = found.first().cloned();
                    let man_hwnd = MONITOR_HANDLE.with(|cell| {
                        if let Some(ref mut st) = *cell.borrow_mut() {
                            st.gguf_models_cache = found;
                            Some(st.ia_model_manual)
                        } else {
                            None
                        }
                    });
                    if let (Some(h), Some(f)) = (man_hwnd, first) {
                        set_text(h, &f);
                    }
                    refresh_model_combo();
                }
                ID_IA_SAVE => {
                    let cfg = MONITOR_HANDLE.with(|cell| {
                        let borrow = cell.borrow();
                        let st = borrow.as_ref()?;
                        let b_sel = SendMessageW(st.ia_backend, CB_GETCURSEL, 0, 0);
                        let backend = match b_sel {
                            1 => LlmBackendKind::Ollama,
                            2 => LlmBackendKind::GgufFolder,
                            _ => LlmBackendKind::OfflineCfg,
                        };
                        let manual = get_text(st.ia_model_manual).trim().to_string();
                        Some(LlmConfig {
                            backend,
                            ollama_url: get_text(st.ia_ollama_url).trim().to_string(),
                            ollama_model: if backend == LlmBackendKind::Ollama {
                                manual.clone()
                            } else {
                                String::new()
                            },
                            gguf_dir: get_text(st.ia_gguf_dir).trim().to_string(),
                            gguf_file: if backend == LlmBackendKind::GgufFolder {
                                manual
                            } else {
                                String::new()
                            },
                            llama_cli_path: get_text(st.ia_llama_cli).trim().to_string(),
                            timeout_secs: 90,
                        })
                    });
                    if let Some(c) = cfg {
                        push_action(MonitorAction::SaveLlmConfig(c));
                    }
                }
                ID_VIS_ENABLE | ID_VIS_APPLY => {
                    let vcfg = MONITOR_HANDLE.with(|cell| {
                        let borrow = cell.borrow();
                        let st = borrow.as_ref()?;
                        let enabled = SendMessageW(st.vis_enable, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                        let square_size = get_text(st.vis_square).trim().parse::<u32>().unwrap_or(320);
                        let ticks = get_text(st.vis_ticks).trim().parse::<u32>().unwrap_or(90);
                        let focus_mode = match SendMessageW(st.vis_focus, CB_GETCURSEL, 0, 0) {
                            1 => VisionFocusMode::FollowCursor,
                            2 => VisionFocusMode::WindowCenter,
                            _ => VisionFocusMode::AutoSwitch,
                        };
                        Some(
                            VisionConfig {
                                enabled,
                                square_size,
                                interest_switch_ticks: ticks,
                                focus_mode,
                            }
                            .normalized(),
                        )
                    });
                    if let Some(vc) = vcfg {
                        push_action(MonitorAction::SaveVisionConfig(vc));
                    }
                }
                ID_VIS_FORCE => push_action(MonitorAction::ForceOcrNow),
                ID_CASA_BROWSE => {
                    if let Some(folder) = browse_for_folder(hwnd, "Escolha a pasta Casa do Leo") {
                        MONITOR_HANDLE.with(|cell| {
                            if let Some(ref st) = *cell.borrow() {
                                set_text(st.casa_dir, &folder);
                            }
                        });
                    }
                }
                ID_CASA_OPEN => {
                    let dir = MONITOR_HANDLE.with(|cell| {
                        cell.borrow()
                            .as_ref()
                            .map(|s| get_text(s.casa_dir))
                            .unwrap_or_default()
                    });
                    if !dir.trim().is_empty() && Path::new(dir.trim()).is_dir() {
                        let _ = std::process::Command::new("explorer.exe").arg(dir.trim()).spawn();
                    }
                }
                ID_CASA_AUTO | ID_CASA_SAVE => {
                    let wcfg = MONITOR_HANDLE.with(|cell| {
                        let borrow = cell.borrow();
                        let st = borrow.as_ref()?;
                        let home_dir = get_text(st.casa_dir).trim().to_string();
                        let auto_produce = SendMessageW(st.casa_auto, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                        let cooldown_secs = get_text(st.casa_cooldown)
                            .trim()
                            .parse::<u64>()
                            .unwrap_or(180)
                            .clamp(15, 3600);
                        Some(WorkspaceConfig {
                            home_dir,
                            auto_produce_when_bored: auto_produce,
                            boredom_threshold: 0.40,
                            cooldown_secs,
                        })
                    });
                    if let Some(wc) = wcfg {
                        push_action(MonitorAction::SaveWorkspaceConfig(wc));
                    }
                }
                ID_CASA_PRODUCE_NOW => push_action(MonitorAction::ProduceNow),
                ID_CASA_SUMMARIZE => push_action(MonitorAction::AssistantSummarizeLatest),
                ID_CASA_ORGANIZE => push_action(MonitorAction::AssistantOrganizeHome),
                ID_LOG_CLEAR => {
                    MONITOR_HANDLE.with(|cell| {
                        if let Some(ref st) = *cell.borrow() {
                            set_text(st.log_text, "");
                        }
                    });
                    push_action(MonitorAction::ClearLogs);
                }
                ID_LOG_OPEN_FILE => {
                    let base = std::env::var_os("LOCALAPPDATA")
                        .map(std::path::PathBuf::from)
                        .unwrap_or_else(|| std::path::PathBuf::from("."));
                    let log_path = base.join("LeoOrganism").join("leo-rs").join("leo.log");
                    if log_path.is_file() {
                        let _ = std::process::Command::new("notepad.exe").arg(log_path).spawn();
                    }
                }
                _ => {}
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
