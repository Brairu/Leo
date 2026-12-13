//! Integração com mídia em reprodução no Windows via SMTC (`Windows.Media.Control`).

#![cfg(windows)]

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};

use crate::perception::redact_text;

#[derive(Debug, Clone, Default)]
pub struct MediaInfo {
    pub has_session: bool,
    pub is_playing: bool,
    pub title: String,
    pub artist: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    TogglePlayPause,
    Next,
    Previous,
}

struct RoGuard(bool);
impl Drop for RoGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { RoUninitialize() };
        }
    }
}

/// Consulta a sessão de mídia atual no Windows de forma segura e não bloqueante para a UI.
pub fn query_media_info() -> MediaInfo {
    let ro_ok = unsafe { RoInitialize(RO_INIT_MULTITHREADED).is_ok() };
    let _guard = RoGuard(ro_ok);

    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return MediaInfo::default();
    };
    let Ok(manager) = op.get() else {
        return MediaInfo::default();
    };
    let Ok(session) = manager.GetCurrentSession() else {
        return MediaInfo::default();
    };

    let is_playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);

    let (title, artist) = if let Ok(prop_op) = session.TryGetMediaPropertiesAsync() {
        if let Ok(props) = prop_op.get() {
            let t = props
                .Title()
                .map(|s| redact_text(s.to_string_lossy().trim()))
                .unwrap_or_default();
            let a = props
                .Artist()
                .map(|s| redact_text(s.to_string_lossy().trim()))
                .unwrap_or_default();
            (t, a)
        } else {
            (String::new(), String::new())
        }
    } else {
        (String::new(), String::new())
    };

    MediaInfo {
        has_session: true,
        is_playing,
        title,
        artist,
    }
}

/// Envia comando de controle de mídia (Play/Pause, Próxima, Anterior) para a sessão ativa.
pub fn send_media_command(cmd: MediaCommand) -> Result<(), String> {
    let ro_ok = unsafe { RoInitialize(RO_INIT_MULTITHREADED).is_ok() };
    let _guard = RoGuard(ro_ok);

    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| format!("SMTC RequestAsync erro: {e}"))?
        .get()
        .map_err(|e| format!("SMTC manager erro: {e}"))?;
    let session = manager
        .GetCurrentSession()
        .map_err(|_| "Nenhuma sessão de mídia ativa no Windows".to_string())?;

    let ok = match cmd {
        MediaCommand::TogglePlayPause => session
            .TryTogglePlayPauseAsync()
            .map_err(|e| format!("Play/Pause erro: {e}"))?
            .get()
            .unwrap_or(false),
        MediaCommand::Next => session
            .TrySkipNextAsync()
            .map_err(|e| format!("SkipNext erro: {e}"))?
            .get()
            .unwrap_or(false),
        MediaCommand::Previous => session
            .TrySkipPreviousAsync()
            .map_err(|e| format!("SkipPrev erro: {e}"))?
            .get()
            .unwrap_or(false),
    };

    if ok {
        Ok(())
    } else {
        Err("Player atual não aceitou o comando de mídia".to_string())
    }
}
