//! 远端工作区按住 `Ctrl`/`Cmd` 悬停在标识符上时，预取定义位置及未打开的目标文件。
//!
//! 悬停稳定 [`PREFETCH_DELAY`] 后在后台发出 `textDocument/definition`；结果只有一处且目标
//! 文件尚未打开时，同时在后台读取目标文件。用户随后点击时直接复用已取得的结果和文件内容；
//! 鼠标移开、修饰键松开、文档修改或切换标签时立即丢弃并取消在途读取。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use winc_editor::{Document, DocumentId, Opened, ReadProgress};
use winc_lsp::{Location, PositionEncoding, Request, RequestError, Response};

use super::features::Feature;
use super::navigation::{Goal, dedup_locations};
use super::{App, ServerKey};
use crate::app::editor::definition::NavigationPoint;
use crate::app::editor::links::TextLink;

/// 按住修饰键悬停多久后开始预取定义，避免鼠标快速扫过代码时发出无用请求。
pub(super) const PREFETCH_DELAY: Duration = Duration::from_millis(100);

/// 一次预取对应的标识符位置与文档版本。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PrefetchKey {
    /// 源文档标识。
    pub(super) doc: DocumentId,
    /// 发起预取时的文档版本。
    pub(super) revision: u64,
    /// 标识符起点（字符偏移）。
    pub(super) from: usize,
    /// 标识符终点（字符偏移，不含）。
    pub(super) to: usize,
}

impl PrefetchKey {
    /// 仅对普通代码标识符预取（排除网址与差异视图）。
    fn from_link(link: &TextLink) -> Option<Self> {
        (link.url.is_none() && link.diff_side.is_none()).then_some(Self {
            doc: link.doc,
            revision: link.revision,
            from: link.from,
            to: link.to,
        })
    }

    fn matches(&self, doc: DocumentId, revision: u64, pos: usize) -> bool {
        self.doc == doc && self.revision == revision && (self.from..=self.to).contains(&pos)
    }
}

/// 预取文件读取槽位，与启动预读 `LaunchSlot` 采用相同的双向交接机制。
#[derive(Default)]
enum PrefetchSlot {
    #[default]
    Waiting,
    Ready(Box<Opened>),
    Attached(Box<dyn FnOnce(Opened) + Send>),
}

impl PrefetchSlot {
    fn put(slot: &Mutex<Self>, value: Self) {
        let previous = {
            let mut state = slot.lock().unwrap_or_else(PoisonError::into_inner);
            if matches!(*state, Self::Waiting) {
                *state = value;
                return;
            }
            std::mem::take(&mut *state)
        };
        match (previous, value) {
            (Self::Ready(opened), Self::Attached(send))
            | (Self::Attached(send), Self::Ready(opened)) => send(*opened),
            _ => {}
        }
    }
}

/// 后台预取中的未打开远端目标文件；丢弃时若尚未交接给正式读取任务，自动取消在途传输。
pub(in crate::app) struct PrefetchedFile {
    path: PathBuf,
    progress: Option<ReadProgress>,
    slot: Arc<Mutex<PrefetchSlot>>,
}

impl PrefetchedFile {
    fn start(path: PathBuf) -> Self {
        let progress = ReadProgress::default();
        let slot: Arc<Mutex<PrefetchSlot>> = Arc::default();
        let worker_path = path.clone();
        let worker_progress = progress.clone();
        let worker_slot = Arc::clone(&slot);
        winc_editor::background::spawn_blocking(move || {
            let opened = Document::read_with_progress(&worker_path, &worker_progress);
            if worker_progress.is_cancelled() {
                return;
            }
            PrefetchSlot::put(&worker_slot, PrefetchSlot::Ready(Box::new(opened)));
        });
        Self {
            path,
            progress: Some(progress),
            slot,
        }
    }

    #[cfg(test)]
    fn from_ready(path: PathBuf, opened: Opened) -> Self {
        let slot = Arc::new(Mutex::new(PrefetchSlot::Ready(Box::new(opened))));
        Self {
            path,
            progress: Some(ReadProgress::default()),
            slot,
        }
    }

    /// 预取的文件路径是否与 `path` 相同。
    pub(in crate::app) fn matches(&self, path: &Path) -> bool {
        self.path == path
    }

    /// 文件已读完时立即取出 `Opened`；仍在传输时返回 `None`，由调用方改用 [`Self::attach`]。
    pub(in crate::app) fn take_ready(&mut self) -> Option<Opened> {
        let mut state = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        match std::mem::take(&mut *state) {
            PrefetchSlot::Ready(opened) => {
                // 已完成并交接，丢弃时无需再取消。
                self.progress = None;
                Some(*opened)
            }
            other => {
                *state = other;
                None
            }
        }
    }

    /// 移交在途读取的进度句柄并挂接完成回调，丢弃本包装器后不再取消传输。
    pub(in crate::app) fn attach(
        mut self,
        on_ready: impl FnOnce(Opened) + Send + 'static,
    ) -> ReadProgress {
        let progress = self.progress.take().unwrap_or_default();
        PrefetchSlot::put(&self.slot, PrefetchSlot::Attached(Box::new(on_ready)));
        progress
    }
}

impl Drop for PrefetchedFile {
    fn drop(&mut self) {
        if let Some(progress) = self.progress.take() {
            progress.cancel();
        }
    }
}

/// 悬停定义预取的状态机。
#[derive(Default)]
pub(super) struct Prefetch {
    /// 正在等待 [`PREFETCH_DELAY`] 到期的悬停位置。
    pending: Option<(PrefetchKey, Instant)>,
    /// 当前已发出或已完成的一次预取。
    state: PrefetchState,
}

#[derive(Default)]
enum PrefetchState {
    #[default]
    Idle,
    /// 定义请求在途；`promote` 不为空表示用户已经点击，应答回来后直接完成跳转。
    Querying {
        key: PrefetchKey,
        promote: Option<(Goal, String, NavigationPoint)>,
    },
    /// 定义结果已就绪，可能同时附带目标文件的预取读取。
    Ready {
        key: PrefetchKey,
        server: Box<ServerKey>,
        wake: u64,
        encoding: PositionEncoding,
        locations: Vec<Location>,
        file: Option<PrefetchedFile>,
    },
}

impl Prefetch {
    fn current_key(&self) -> Option<PrefetchKey> {
        match &self.state {
            PrefetchState::Idle => None,
            PrefetchState::Querying { key, .. } | PrefetchState::Ready { key, .. } => Some(*key),
        }
    }

    pub(super) fn clear(&mut self) {
        self.pending = None;
        self.state = PrefetchState::Idle;
    }

    pub(super) fn accepts_reply(&self, key: PrefetchKey) -> bool {
        matches!(&self.state, PrefetchState::Querying { key: active, .. } if *active == key)
    }
}

impl App {
    fn can_prefetch_definition(&self, key: PrefetchKey) -> bool {
        self.editor.active().is_some_and(|doc| {
            doc.id == key.doc
                && doc.revision == key.revision
                && doc.lsp_attached()
                && doc.path.as_deref().is_some_and(winc_backend::is_remote)
        })
    }

    /// 鼠标下链接变化时更新定义预取：仅对已接入语言服务器的远端文档启用。
    pub(in crate::app) fn update_definition_prefetch(&mut self) {
        let next = self
            .pointer
            .link
            .as_ref()
            .and_then(PrefetchKey::from_link)
            .filter(|&key| self.can_prefetch_definition(key));
        let Some(key) = next else {
            self.clear_definition_prefetch();
            return;
        };
        if self.lsp.prefetch.current_key() == Some(key)
            || self
                .lsp
                .prefetch
                .pending
                .is_some_and(|(queued, _)| queued == key)
        {
            return;
        }
        self.lsp.prefetch.clear();
        self.lsp.prefetch.pending = Some((key, Instant::now() + PREFETCH_DELAY));
    }

    /// 清除当前定义预取并取消任何未交接的目标文件读取。
    pub(in crate::app) fn clear_definition_prefetch(&mut self) {
        self.lsp.prefetch.clear();
    }

    /// 推进悬停预取计时器：到期后发出 `textDocument/definition` 请求。
    pub(super) fn lsp_prefetch_tick(&mut self, now: Instant) -> Option<Instant> {
        let active = self.editor.active().map(|doc| (doc.id, doc.revision));
        if let Some(current) = self.lsp.prefetch.current_key()
            && active != Some((current.doc, current.revision))
        {
            self.lsp.prefetch.clear();
        }
        let (key, due) = self.lsp.prefetch.pending?;
        if !self.can_prefetch_definition(key) {
            self.lsp.prefetch.clear();
            return None;
        }
        if now < due {
            return Some(due);
        }
        self.lsp.prefetch.pending = None;
        self.lsp.prefetch.state = PrefetchState::Querying { key, promote: None };
        let sent = self.request_lsp_in(
            key.doc,
            Feature::PrefetchDefinition(key),
            move |doc, caps| {
                let position = caps.encoding.position(doc.text().rope()?, key.from)?;
                caps.definition.then_some(Request::Definition(position))
            },
        );
        if !sent {
            self.lsp.prefetch.state = PrefetchState::Idle;
        }
        None
    }

    /// 处理预取的 `textDocument/definition` 应答。
    pub(super) fn lsp_prefetch_definition_result(
        &mut self,
        server: ServerKey,
        wake: u64,
        encoding: PositionEncoding,
        key: PrefetchKey,
        result: Result<Response, RequestError>,
    ) {
        let PrefetchState::Querying {
            key: active,
            promote,
        } = std::mem::replace(&mut self.lsp.prefetch.state, PrefetchState::Idle)
        else {
            return;
        };
        if active != key {
            return;
        }
        if let Some((goal, name, origin)) = promote {
            if self.navigation_here() == Some(origin) {
                self.lsp_navigation_result(server, goal, name, wake, encoding, result);
            }
            return;
        }
        let Ok(Response::Definition(mut locations)) = result else {
            return;
        };
        // 文档已切换或已修改时丢弃过期结果。
        if !self
            .editor
            .active()
            .is_some_and(|doc| doc.id == key.doc && doc.revision == key.revision)
        {
            return;
        }
        dedup_locations(&mut locations);
        let file = (locations.len() == 1)
            .then(|| self.prefetch_target_file(&server, &locations[0]))
            .flatten();
        self.lsp.prefetch.state = PrefetchState::Ready {
            key,
            server: Box::new(server),
            wake,
            encoding,
            locations,
            file,
        };
    }

    /// 当唯一定义位于未打开的远端文件时，在后台预取文件内容。
    fn prefetch_target_file(
        &self,
        server: &ServerKey,
        location: &Location,
    ) -> Option<PrefetchedFile> {
        let source = super::LspSource(Arc::new(server.clone()));
        let path = self.lsp_source_path(Some(&source), &location.uri)?;
        if !winc_backend::is_remote(&path) {
            return None;
        }
        if self
            .editor
            .documents
            .iter()
            .any(|open| open.path.as_deref() == Some(path.as_path()))
        {
            return None;
        }
        Some(PrefetchedFile::start(path))
    }

    /// 点击转到定义时尝试复用已预取的结果或在途请求；命中时返回 `true`。
    pub(super) fn try_prefetched_definition(&mut self, beside: bool) -> bool {
        let Some(doc) = self.editor.active() else {
            return false;
        };
        let (doc_id, revision, caret) = (doc.id, doc.revision, doc.selection.head);
        let Some(key) = self.lsp.prefetch.current_key() else {
            return false;
        };
        if !key.matches(doc_id, revision, caret) {
            return false;
        }
        let Some(origin) = self.navigation_here() else {
            return false;
        };
        let name = self
            .name_span()
            .and_then(|(start, end)| doc.text_range(start, end))
            .unwrap_or_default();
        let goal = if beside {
            Goal::DefinitionBeside
        } else {
            Goal::Definition
        };
        match std::mem::replace(&mut self.lsp.prefetch.state, PrefetchState::Idle) {
            PrefetchState::Querying { key, .. } => {
                self.lsp.prefetch.state = PrefetchState::Querying {
                    key,
                    promote: Some((goal, name, origin)),
                };
                true
            }
            PrefetchState::Ready {
                server,
                wake,
                encoding,
                locations,
                file,
                ..
            } => {
                self.lsp.prefetch.pending = None;
                self.disk.loads.prefetched = file;
                self.lsp_navigation_result(
                    *server,
                    goal,
                    name,
                    wake,
                    encoding,
                    Ok(Response::Definition(locations)),
                );
                // 未被 `load_in_background` 消费的预取文件立即释放并取消在途传输。
                self.disk.loads.prefetched = None;
                true
            }
            PrefetchState::Idle => false,
        }
    }
}

#[cfg(test)]
mod tests;
