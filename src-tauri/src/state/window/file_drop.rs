//! 메인 창 파일 끌어놓기 - 놓인 경로를 기억해 그 파일만 읽게 하고 프론트에 알린다.
//! 관리자 권한 Windows(배포판)는 탐색기(일반 권한)에서의 끌어놓기를 UIPI가 막아 이벤트가 오지 않는다

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::Serialize;
use tauri::{AppHandle, DragDropEvent, Emitter, EventTarget};

pub(crate) const FILE_DROP_EVENT: &str = "main:file-drop";

// 마지막으로 놓인 파일 목록 - 읽기 허용 범위
static LAST_DROPPED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum FileDropPayload {
    Enter,
    Leave,
    Drop { paths: Vec<String> },
}

pub(crate) fn handle_drag_drop_event(app: &AppHandle, event: &DragDropEvent) {
    match event {
        DragDropEvent::Enter { .. } => emit(app, FileDropPayload::Enter),
        DragDropEvent::Leave => emit(app, FileDropPayload::Leave),
        DragDropEvent::Drop { paths, .. } => deliver_drop(app, paths.clone()),
        _ => {}
    }
}

fn deliver_drop(app: &AppHandle, paths: Vec<PathBuf>) {
    let payload = paths
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    remember_dropped(paths);
    emit(app, FileDropPayload::Drop { paths: payload });
}

fn remember_dropped(paths: Vec<PathBuf>) {
    match LAST_DROPPED.lock() {
        Ok(mut last) => *last = paths,
        Err(poisoned) => *poisoned.into_inner() = paths,
    }
}

/// 마지막 끌어놓기로 들어온 파일인지
pub(crate) fn was_dropped(path: &Path) -> bool {
    match LAST_DROPPED.lock() {
        Ok(last) => last.iter().any(|dropped| dropped == path),
        Err(poisoned) => poisoned.into_inner().iter().any(|dropped| dropped == path),
    }
}

fn emit(app: &AppHandle, payload: FileDropPayload) {
    if let Err(err) = app.emit_to(
        EventTarget::webview_window("main"),
        FILE_DROP_EVENT,
        payload,
    ) {
        log::warn!("[FileDrop] 이벤트 전송 실패: {err}");
    }
}

#[cfg(test)]
pub(crate) fn remember_dropped_for_test(paths: Vec<PathBuf>) {
    remember_dropped(paths);
}
