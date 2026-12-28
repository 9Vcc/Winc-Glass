//! 由已关联的语言服务器格式化、全文修复（`source.fixAll`）文档，或在保存时整理导入
//! （`source.organizeImports`）。
//!
//! 格式化和修复仅在未配置外部命令、无代码插件格式化该语言，项目中也没有使用其他工具的迹象时使用，
//! 整理导入只由语言服务器执行。
//! 请求、超时与结果应用接入统一的 [`Running`] 队列，手动调用与保存时自动执行共用同一套状态机。

use std::ops::Range;
use std::sync::Arc;

use winc_config::plugin::Server;
use winc_core::Indent;
use winc_lsp::{
    Capabilities, CodeAction, Formatting, InteractiveRequest, InteractiveResponse,
    PositionEncoding, Request, RequestError, Response, SyncKind, WorkspaceEdit,
};

use super::*;
use crate::app::lsp::ServerKey;
use crate::app::lsp::actions::actions_request;
use crate::app::lsp::edits::changes;

/// 全文修复的代码操作类别。
pub(super) const FIX_ALL: &str = "source.fixAll";
/// 整理导入的代码操作类别。
const ORGANIZE_IMPORTS: &str = "source.organizeImports";

/// 返回由语言服务器执行 `task` 时的第一步。
pub(super) fn task_step(task: Task) -> LspTaskStep {
    match task {
        Task::Format => LspTaskStep::Format,
        Task::Fix => LspTaskStep::Source(FIX_ALL.to_owned(), false),
    }
}

/// 语言服务器 `server` 是否就是命令行工具 `tool`，或自己会按该工具的配置处理：`known` 中有同名
/// 或以其名称开头的服务器声明了该工具。
fn runs_tool(known: &[Arc<Server>], server: &str, tool: &str) -> bool {
    let server = server.to_ascii_lowercase();
    let tool = tool.to_ascii_lowercase();
    server.contains(&tool)
        || tool == "swift-format" && server.starts_with("sourcekit-lsp")
        || known.iter().any(|known| {
            server.starts_with(&known.name.to_ascii_lowercase())
                && known
                    .tools
                    .iter()
                    .any(|own| own.eq_ignore_ascii_case(&tool))
        })
}

/// 等待语言服务器应答的格式化或全文修复请求。
pub(super) struct LspCall {
    /// 任务在 `FormatState` 与 `Feature::FormatTask` 之间的唯一标识。
    pub(super) token: u64,
    /// 当前负责该请求的服务器显示名（用于状态栏与超时提示）。
    pub(super) tool: String,
    /// 应答的时限：保存时为 [`SAVE_TIMEOUT`]，手动触发为 [`TIMEOUT`]。
    pub(super) timeout: Duration,
}

impl App {
    /// 当前文档所属语言是否在 `format.codeActionsOnSave` 中显式禁用了 `source.fixAll`（`"never"`）。
    pub(super) fn fix_all_disabled_on_save(&mut self, id: DocumentId) -> bool {
        let project = self.project_format();
        let Some(doc) = self.editor.document(id) else {
            return false;
        };
        let lang = doc.highlighter.language().id;
        let merged = winc_config::CodeActionsOnSave::resolve(
            &self.config.code_actions_on_save,
            project.as_ref().map(|p| &p.code_actions_on_save),
            lang,
        );
        merged.get(FIX_ALL) == Some(&winc_config::CodeActionOnSave::Never)
    }

    /// 计算文档 `id` 在本次保存时应执行的 `codeActionsOnSave` 操作列表：`(类别, 是否显式配置)`。
    ///
    /// - 合并用户与项目的 `format.codeActionsOnSave`（全局与按语言覆盖）；
    /// - 兼容旧开关 `format.organizeImportsOnSave`（未被 `codeActionsOnSave` 显式覆盖时按 `explicit` 处理）；
    /// - 手动保存（`auto_save == false`）执行 `explicit` 和 `always`，自动保存只执行 `always`；
    /// - `respect_fix_ran` 为真时过滤掉本轮 `Task::Fix` 已通过 LSP 执行过的 `source.fixAll`；
    /// - 若 `log_skips` 为真，把服务器未声明支持的已配置类别记入 LSP 日志，便于排查。
    fn resolve_save_code_actions(
        &self,
        project: Option<&Config>,
        id: DocumentId,
        auto_save: bool,
        respect_fix_ran: bool,
        log_skips: bool,
    ) -> Vec<(String, bool)> {
        let Some(doc) = self.editor.document(id) else {
            return Vec::new();
        };
        if doc.is_large() || doc.in_provisional() {
            return Vec::new();
        }
        let lang = doc.highlighter.language().id;
        if self.excluded_on_save(project, lang) {
            return Vec::new();
        }
        let merged = winc_config::CodeActionsOnSave::resolve(
            &self.config.code_actions_on_save,
            project.map(|p| &p.code_actions_on_save),
            lang,
        );
        let mut entries: std::collections::BTreeMap<String, (winc_config::CodeActionOnSave, bool)> =
            merged
                .into_iter()
                .map(|(kind, mode)| (kind, (mode, true)))
                .collect();
        // 兼容旧开关 `organizeImportsOnSave`：未被 `codeActionsOnSave` 显式指定（含 `never`）时按 `explicit` 补入。
        let legacy_organize = project
            .and_then(|c| c.organize_imports_on_save)
            .or(self.config.organize_imports_on_save)
            == Some(true);
        if legacy_organize && !entries.contains_key(ORGANIZE_IMPORTS) {
            entries.insert(
                ORGANIZE_IMPORTS.to_owned(),
                (winc_config::CodeActionOnSave::Explicit, false),
            );
        }
        let fix_already_ran =
            respect_fix_ran && !auto_save && self.format.lsp_fix_ran.contains(&id);
        let mut out = Vec::new();
        for (kind, (mode, configured)) in entries {
            let active = match mode {
                winc_config::CodeActionOnSave::Always => true,
                winc_config::CodeActionOnSave::Explicit => !auto_save,
                winc_config::CodeActionOnSave::Never => false,
            };
            if !active {
                continue;
            }
            if fix_already_ran && kind == FIX_ALL {
                continue;
            }
            let step = LspTaskStep::Source(kind.clone(), configured);
            if self.lsp_task_server(&step, id, false, |_| true).is_some() {
                out.push((kind, configured));
            } else if log_skips {
                let dirty = doc.is_dirty();
                if let Some(key) = self.lsp_find_in(id, |key, _| Some(key.clone())) {
                    self.lsp_append_log(
                        &key,
                        format!(
                            "codeActionsOnSave: skipped '{kind}' (server does not support this codeActionKind or document sync; dirty={dirty})"
                        ),
                    );
                }
            }
        }
        out
    }

    /// 文档 `id` 在本次手动保存时是否有待执行的 `codeActionsOnSave`（含整理导入）。
    pub(super) fn has_save_code_actions(&self, project: Option<&Config>, id: DocumentId) -> bool {
        !self
            .resolve_save_code_actions(project, id, false, false, false)
            .is_empty()
    }

    /// 自动保存前启动所有配置为 `"always"` 的 `codeActionsOnSave`，返回自动保存是否交由异步队列继续。
    pub(in crate::app) fn start_auto_save_code_actions(&mut self, id: DocumentId) -> bool {
        let project = self.project_format();
        let actions = self.resolve_save_code_actions(project.as_ref(), id, true, false, true);
        if actions.is_empty() {
            return false;
        }
        self.format.auto_saves.insert(id);
        self.format.code_actions.insert(id, actions.into());
        if self.start_next_save_code_action(id) {
            true
        } else {
            self.format.auto_saves.remove(&id);
            self.format.code_actions.remove(&id);
            false
        }
    }

    /// 手动保存流程进入 `codeActionsOnSave` 阶段：计算队列并启动第一步，返回保存流程是否继续等待异步任务。
    pub(super) fn start_save_code_actions(&mut self, id: DocumentId) -> bool {
        let project = self.project_format();
        let actions = self.resolve_save_code_actions(project.as_ref(), id, false, true, true);
        if actions.is_empty() {
            return false;
        }
        if self.join_task(id, true) {
            // 若命中了正在运行中的自动保存 codeAction，将其余待执行的手动保存操作补进队列，
            // 避免当前步骤结束后漏跑 `"explicit"` 或后续 `"always"` 操作。
            let running_kind = (self.format.running.iter())
                .find(|r| r.id == id)
                .and_then(|r| r.code_action.as_deref());
            let rest: std::collections::VecDeque<_> = actions
                .into_iter()
                .filter(|(kind, _)| Some(kind.as_str()) != running_kind)
                .collect();
            if !rest.is_empty() {
                self.format.code_actions.insert(id, rest);
            }
            return true;
        }
        self.format.code_actions.insert(id, actions.into());
        self.start_next_save_code_action(id)
    }

    /// 从文档 `id` 的队列中取出下一个 `codeActionsOnSave` 类别并基于当前最新文档发起请求。
    fn start_next_save_code_action(&mut self, id: DocumentId) -> bool {
        loop {
            let next = self
                .format
                .code_actions
                .get_mut(&id)
                .and_then(|q| q.pop_front());
            let Some((kind, configured)) = next else {
                self.format.code_actions.remove(&id);
                return false;
            };
            let source = (self.editor.document(id)).and_then(|doc| doc.format_source().ok());
            let Some(sent) = source else {
                self.format.code_actions.remove(&id);
                return false;
            };
            let step = LspTaskStep::Source(kind.clone(), configured);
            if self.start_lsp_task(step, id, sent, true, None, None, Some(kind)) {
                return true;
            }
        }
    }

    /// 应用某一步 `codeActionsOnSave` 的结果，然后继续执行队列中的下一步或进入格式化/写盘。
    pub(super) fn save_code_action_done(
        &mut self,
        id: DocumentId,
        kind: &str,
        source: RunningSource,
        result: Result<FormatOutput, FormatError>,
    ) {
        let auto_save = self.format.auto_saves.contains(&id);
        let note = match (source, result) {
            (RunningSource::Rope(sent), Ok(FormatOutput::Rope(done))) => {
                let (tool, count) = (done.tool.as_str(), done.lines);
                let applied = self.apply_formatted(id, &sent, done.changes);
                (!auto_save && applied && count > 0).then(|| {
                    if winc_lsp::code_action_kind_within(kind, ORGANIZE_IMPORTS) {
                        t!("format-organize-note", tool = tool, count = count)
                    } else {
                        t!("format-fix-note", tool = tool, count = count)
                    }
                })
            }
            (_, Err(FormatError::Failed(error))) if !auto_save => Some(
                if winc_lsp::code_action_kind_within(kind, ORGANIZE_IMPORTS) {
                    t!("format-organize-failed", error = error)
                } else {
                    t!("format-fix-failed", error = error)
                },
            ),
            _ => None,
        };
        self.format.notes.extend(note.map(|note| (id, note)));
        if self.start_next_save_code_action(id) {
            return;
        }
        if self.format.auto_saves.remove(&id) {
            // 异步期间文件可能被外部删除、发生冲突或已被丢弃，落盘前重新确认静默保存前提。
            if !self.discarding_document(id)
                && self.editor.document(id).is_some_and(|doc| {
                    doc.is_dirty() && doc.can_save_quietly() && !doc.deleted_on_disk()
                })
            {
                self.write_document_with(id, None, true, true);
            }
        } else {
            self.format_or_save(id);
        }
    }

    /// 返回第一个可以对文档 `id` 执行 `step`、且名称符合 `fits` 的已就绪服务器，没有时返回 `None`。
    /// `selection` 为 `true` 时只格式化选中部分。
    fn lsp_task_server(
        &self,
        step: &LspTaskStep,
        id: DocumentId,
        selection: bool,
        fits: impl Fn(&str) -> bool,
    ) -> Option<ServerKey> {
        let doc = self.editor.document(id)?;
        if doc.in_provisional() || (*step != LspTaskStep::Format && selection) {
            return None;
        }
        let dirty = doc.is_dirty();
        self.lsp_find_in(id, |key, caps| {
            (supports(caps, step, selection, dirty) && fits(&key.name())).then(|| key.clone())
        })
    }

    /// 尝试把文档 `id`（原快照为 `sent`）的 `step`（格式化，或查询全文修复、整理导入等代码操作）交给
    /// 已就绪且声明了对应能力的语言服务器处理。返回 `true` 表示已入队并发出请求，`false` 表示无可用
    /// 服务器。
    ///
    /// `selected` 是只格式化的部分的字符偏移，给出 `only` 时只交给该服务器。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn start_lsp_task(
        &mut self,
        step: LspTaskStep,
        id: DocumentId,
        sent: Rope,
        save: bool,
        selected: Option<Range<usize>>,
        only: Option<ServerKey>,
        code_action: Option<String>,
    ) -> bool {
        let selection = selected.is_some();
        let server =
            (only.clone()).or_else(|| self.lsp_task_server(&step, id, selection, |_| true));
        let Some(tool) = server.map(|key| key.name()) else {
            return false;
        };
        let dirty = self.editor.document(id).is_some_and(|doc| doc.is_dirty());
        let step_for_caps = step.clone();
        let supported = move |caps: &Capabilities| supports(caps, &step_for_caps, selection, dirty);

        self.format.next_lsp_token += 1;
        let token = self.format.next_lsp_token;
        let is_format = matches!(step, LspTaskStep::Format);
        let sent_ok = match &step {
            LspTaskStep::Format => {
                let tab_size = self.editor.tab_width;
                self.send_lsp_task(only, id, token, step.clone(), move |doc, caps| {
                    supported(caps).then_some(())?;
                    let rope = doc.text().rope()?;
                    let range = match &selected {
                        Some(chars) => Some(winc_lsp::Range {
                            start: caps.encoding.position(rope, chars.start)?,
                            end: caps.encoding.position(rope, chars.end)?,
                        }),
                        None => None,
                    };
                    let options = Formatting {
                        range,
                        tab_size: doc.indent_size(tab_size),
                        insert_spaces: matches!(doc.indent(), Indent::Spaces(_)),
                    };
                    Some(Request::Interactive(InteractiveRequest::Format(options)))
                })
            }
            LspTaskStep::Source(kind, _) | LspTaskStep::ResolveSource(kind) => {
                let kind = kind.clone();
                self.send_lsp_task(only, id, token, step.clone(), move |doc, caps| {
                    supported(caps).then_some(())?;
                    let rope = doc.text().rope()?;
                    actions_request(doc, caps, 0..rope.len_chars(), Some(kind.clone()), save)
                })
            }
        };
        if !sent_ok {
            return false;
        }

        let timeout = if save { SAVE_TIMEOUT } else { TIMEOUT };
        if save && code_action.is_none() && !is_format {
            self.format.lsp_fix_ran.insert(id);
        }
        self.format.running.push(Running {
            id,
            task: if is_format { Task::Format } else { Task::Fix },
            code_action,
            source: RunningSource::Rope(sent),
            save,
            partial: selection,
            started: Instant::now(),
            shown: false,
            cancel: Cancel::default(),
            call: None,
            lsp: Some(LspCall {
                token,
                tool,
                timeout,
            }),
        });
        true
    }

    /// 发出任务 `token` 的请求：给出 `only` 时只交给该服务器，否则交给第一个能处理的。
    fn send_lsp_task(
        &mut self,
        only: Option<ServerKey>,
        id: DocumentId,
        token: u64,
        step: LspTaskStep,
        make: impl Fn(&winc_editor::Document, &Capabilities) -> Option<Request> + 'static,
    ) -> bool {
        match only {
            Some(key) => self.request_lsp_format_task_to(id, key, token, step, make),
            None => self.request_lsp_format_task(id, token, step, make),
        }
    }

    /// 后台选择工具之后，尝试由已就绪的语言服务器执行任务 `launch`，返回任务是否已处理。
    ///
    /// 项目中有使用预设工具的迹象（`launch.sign`，如 `.prettierrc`）时，只交给以它为自己工具的
    /// 服务器，没有这样的服务器时返回 `false`。
    pub(super) fn launch_lsp(&mut self, launch: &Launch) -> bool {
        let (id, step) = (launch.id, task_step(launch.task));
        let selected = launch.range.as_ref().map(FormatRange::chars);
        // Windows 上程序的文件名带扩展名，如 `eslint.cmd`。
        let sign = launch
            .sign
            .as_deref()
            .map(|tool| Path::new(tool).with_extension(""));
        let sign = sign.as_deref().and_then(Path::to_str);
        let known = self.lsp_choices();
        let server = self.lsp_task_server(&step, id, selected.is_some(), |server| {
            sign.is_none_or(|tool| runs_tool(&known, server, tool))
        });
        let Some(server) = server else {
            return false;
        };
        // 若用户在 `codeActionsOnSave` 中对当前语言显式禁用了 `source.fixAll`（`"never"`），
        // 则跳过由旧开关 `fixOnSave` 触发的 LSP `source.fixAll`。
        if launch.save && launch.task == Task::Fix && self.fix_all_disabled_on_save(id) {
            return false;
        }
        // 选择工具期间文档可能已修改，请求针对当前内容。
        let Some(doc) = self.editor.document(id) else {
            return false;
        };
        let Ok(sent) = doc.format_source() else {
            return false;
        };
        // 选中的部分按修改前的内容记录，修改后不再对应。
        if selected.is_some()
            && !matches!(&launch.source, LaunchSource::Rope(before) if *before == sent)
        {
            if launch.save {
                self.save_step_done(launch.task, id, None);
            } else {
                self.flash(t!("format-modified-during", task = launch.task.key()));
            }
            return true;
        }
        let only = sign.is_some().then_some(server);
        self.start_lsp_task(step, id, sent, launch.save, selected, only, None)
    }

    /// 处理语言服务器对格式化或全文修复任务 `token` 的应答。
    pub(in crate::app) fn lsp_format_task_answered(
        &mut self,
        key: ServerKey,
        token: u64,
        step: LspTaskStep,
        encoding: PositionEncoding,
        result: Result<Response, RequestError>,
    ) {
        let Some(at) = (self.format.running.iter())
            .position(|r| r.lsp.as_ref().is_some_and(|c| c.token == token))
        else {
            return;
        };
        let tool = key.name();
        if let Some(call) = self.format.running[at].lsp.as_mut() {
            call.tool.clone_from(&tool);
        }
        let id = self.format.running[at].id;
        let task = self.format.running[at].task;
        let save = self.format.running[at].save;
        let timeout_secs = self.format.running[at]
            .lsp
            .as_ref()
            .map_or(SAVE_TIMEOUT.as_secs(), |c| c.timeout.as_secs());
        let RunningSource::Rope(sent) = &self.format.running[at].source else {
            return;
        };
        let sent = sent.clone();

        match (step, result) {
            (
                LspTaskStep::Format,
                Ok(Response::Interactive(InteractiveResponse::Format(edits))),
            ) => {
                self.format.running[at].lsp = None;
                let line_ending = self
                    .editor
                    .document(id)
                    .map_or(LineEnding::Lf, |d| d.line_ending);
                let outcome = match changes(&sent, encoding, line_ending, edits) {
                    Some(changes) => Ok(FormatOutput::Rope(formatted_from_changes(changes, tool))),
                    None => Err(lsp_task_failed(Task::Format)),
                };
                self.formatting_done(id, outcome);
            }
            (
                LspTaskStep::Source(kind, _),
                Ok(Response::Interactive(InteractiveResponse::Actions(actions))),
            ) => {
                let is_save_action = self.format.running[at].code_action.is_some();
                let can_resolve = self
                    .lsp_server_caps(&key)
                    .is_some_and(|caps| caps.interactive.resolve_action);
                let skipped_reason = is_save_action
                    .then(|| {
                        actions.iter().find_map(|a| {
                            let matches_kind = a
                                .kind
                                .as_deref()
                                .is_some_and(|k| winc_lsp::code_action_kind_within(k, &kind));
                            if !matches_kind || a.edits_within(&kind, can_resolve) {
                                return None;
                            }
                            if a.disabled.is_some() {
                                Some("action is disabled")
                            } else if a.edit.is_none() && a.command.is_some() {
                                Some("command-only action is not auto-executed on save")
                            } else {
                                Some("action has no resolvable edit")
                            }
                        })
                    })
                    .flatten();
                let Some(action) = pick_action(actions, &kind, can_resolve) else {
                    if let Some(reason) = skipped_reason {
                        self.lsp_append_log(
                            &key,
                            format!("codeActionsOnSave: skipped '{kind}' ({reason})"),
                        );
                    }
                    self.format.running[at].lsp = None;
                    let clean = Formatted {
                        changes: Vec::new(),
                        lines: 0,
                        tool,
                    };
                    self.formatting_done(id, Ok(FormatOutput::Rope(clean)));
                    return;
                };
                if action.needs_resolve() {
                    let unchanged = self
                        .editor
                        .document(id)
                        .and_then(|d| d.text().rope())
                        .is_some_and(|r| *r == sent);
                    if unchanged
                        && self.request_lsp_format_task_to(
                            id,
                            key.clone(),
                            token,
                            LspTaskStep::ResolveSource(kind.clone()),
                            move |_, caps| {
                                caps.interactive.resolve_action.then(|| {
                                    Request::Interactive(InteractiveRequest::ResolveAction(
                                        Box::new(action.clone()),
                                    ))
                                })
                            },
                        )
                    {
                        return;
                    }
                    self.format.running[at].lsp = None;
                    let outcome = if !unchanged {
                        // 查询期间文档已被编辑：交由 `formatting_done` 统一判定版本变化。
                        Ok(FormatOutput::Rope(Formatted {
                            changes: Vec::new(),
                            lines: 0,
                            tool,
                        }))
                    } else {
                        Err(lsp_task_failed(Task::Fix))
                    };
                    self.formatting_done(id, outcome);
                    return;
                }
                if action.command.is_some() {
                    self.lsp_append_log(
                        &key,
                        format!(
                            "codeActionsOnSave: applied edits for '{kind}', skipped server command"
                        ),
                    );
                }
                self.apply_lsp_fix_edit(at, &key, encoding, &sent, action.edit);
            }
            (
                LspTaskStep::ResolveSource(kind),
                Ok(Response::Interactive(InteractiveResponse::ResolvedAction(action))),
            ) => {
                let eligible = action.disabled.is_none()
                    && action
                        .kind
                        .as_deref()
                        .is_none_or(|k| winc_lsp::code_action_kind_within(k, &kind));
                if !eligible || action.edit.is_none() {
                    self.lsp_append_log(
                        &key,
                        format!(
                            "codeActionsOnSave: skipped resolved '{kind}' (disabled, mismatched kind, or command-only)"
                        ),
                    );
                } else if action.command.is_some() {
                    self.lsp_append_log(
                        &key,
                        format!(
                            "codeActionsOnSave: applied resolved edits for '{kind}', skipped server command"
                        ),
                    );
                }
                let edit = eligible.then_some(action.edit).flatten();
                self.apply_lsp_fix_edit(at, &key, encoding, &sent, edit);
            }
            (_, Err(RequestError::Closed)) if save => {
                self.format.running[at].lsp = None;
                self.formatting_done(id, Err(FormatError::Cancelled));
            }
            (_, Err(error)) => {
                self.format.running[at].lsp = None;
                let err = match error {
                    RequestError::Timeout => FormatError::Failed(t!(
                        "format-timeout",
                        tool = tool.as_str(),
                        count = timeout_secs
                    )),
                    RequestError::Server(err) if !err.message.trim().is_empty() => {
                        FormatError::Failed(err.message)
                    }
                    _ => lsp_task_failed(task),
                };
                self.formatting_done(id, Err(err));
            }
            _ => {
                self.format.running[at].lsp = None;
                self.formatting_done(id, Err(lsp_task_failed(task)));
            }
        }
    }

    /// 提取并应用代码操作（直接返回或延迟解析后）的编辑结果。
    fn apply_lsp_fix_edit(
        &mut self,
        at: usize,
        key: &ServerKey,
        encoding: PositionEncoding,
        sent: &Rope,
        edit: Option<WorkspaceEdit>,
    ) {
        let id = self.format.running[at].id;
        let tool = key.name();
        self.format.running[at].lsp = None;
        let outcome = match self.extract_fix_changes(id, key, encoding, sent, edit) {
            Some(changes) => Ok(FormatOutput::Rope(formatted_from_changes(changes, tool))),
            None => Err(lsp_task_failed(Task::Fix)),
        };
        self.formatting_done(id, outcome);
    }

    /// 从代码操作的 `WorkspaceEdit` 中提取作用于文档 `id` 原快照 `sent` 的修改。
    /// 涉及文件重命名/删除、其他文件或落后于已同步版本的编辑时拒绝。
    fn extract_fix_changes(
        &self,
        id: DocumentId,
        key: &ServerKey,
        encoding: PositionEncoding,
        sent: &Rope,
        edit: Option<WorkspaceEdit>,
    ) -> Option<Vec<Change>> {
        let Some(edit) = edit else {
            return Some(Vec::new());
        };
        let doc = self.editor.document(id)?;
        // 请求在途期间用户已修改或重载了文档：交回空修改，由 `apply_formatted` 统一按并发修改收尾，
        // 避免误报「无法应用语言服务器的修改」。
        if doc.text().rope() != Some(sent) {
            return Some(Vec::new());
        }
        if edit.resource_operations {
            return None;
        }
        if edit.documents.is_empty() {
            return Some(Vec::new());
        }
        if !edit
            .documents
            .iter()
            .all(|item| self.lsp_edit_targets_doc(key, id, &item.uri, item.version))
        {
            return None;
        }
        let line_ending = doc.line_ending;
        if edit.documents.len() == 1 {
            let only = edit.documents.into_iter().next()?;
            return changes(sent, encoding, line_ending, only.edits);
        }
        let mut scratch = sent.clone();
        for item in edit.documents {
            let step = changes(&scratch, encoding, line_ending, item.edits)?;
            for change in step {
                let end = change.start + change.removed.chars().count();
                scratch.remove(change.start..end);
                if !change.inserted.is_empty() {
                    scratch.insert(change.start, &change.inserted);
                }
            }
        }
        let (old, new) = (sent.to_string(), scratch.to_string());
        Some(if old == new {
            Vec::new()
        } else {
            winc_core::diff::line_changes(&old, &new)
        })
    }

    /// 取消仍在等待语言服务器应答的格式化/修复请求。
    pub(super) fn cancel_lsp_call(&mut self, call: Option<LspCall>) {
        if let Some(call) = call {
            let _ = self.lsp_format_task_cancel(call.token);
        }
    }

    /// 检查等待语言服务器的格式化/修复请求是否超时或已脱离会话，返回下一个时限。
    pub(super) fn lsp_calls_tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut expired = Vec::new();
        let mut orphaned = Vec::new();
        let waiting_tokens: Vec<u64> = self
            .format
            .running
            .iter()
            .filter_map(|r| r.lsp.as_ref().map(|c| c.token))
            .filter(|&token| self.lsp_format_task_waiting(token))
            .collect();

        for running in &mut self.format.running {
            let Some(call) = running.lsp.as_ref() else {
                continue;
            };
            if !waiting_tokens.contains(&call.token) {
                orphaned.extend(
                    running
                        .lsp
                        .take()
                        .map(|_| (running.id, running.task, running.save)),
                );
                continue;
            }
            let at = running.started + call.timeout;
            if now >= at {
                expired.extend(running.lsp.take().map(|c| (running.id, c)));
            } else {
                next = Some(next.map_or(at, |n| n.min(at)));
            }
        }

        for (id, task, save) in orphaned {
            let err = if save {
                FormatError::Cancelled
            } else {
                lsp_task_failed(task)
            };
            self.formatting_done(id, Err(err));
        }
        for (id, mut call) in expired {
            if let Some(key) = self.lsp_format_task_cancel(call.token) {
                call.tool = key.name();
            }
            let count = call.timeout.as_secs();
            let error = t!("format-timeout", tool = call.tool.as_str(), count = count);
            self.formatting_done(id, Err(FormatError::Failed(error)));
        }
        next
    }
}

/// 返回语言服务器执行 `task` 失败时的统一错误。
fn lsp_task_failed(task: Task) -> FormatError {
    let message = match task {
        Task::Format => t!("lsp-format-failed"),
        Task::Fix => t!("lsp-edit-failed"),
    };
    FormatError::Failed(message.to_owned())
}

/// 能力为 `caps` 的服务器能否执行 `step`。`selection` 为 `true` 时只格式化选中部分，`dirty` 表示
/// 文档有未保存的修改。
///
/// 不接收增量同步（`SyncKind::None`）的服务器仅知晓磁盘内容，存在未保存修改时不得接管，
/// 避免用旧磁盘内容的编辑覆盖用户尚未落盘的修改。
fn supports(caps: &Capabilities, step: &LspTaskStep, selection: bool, dirty: bool) -> bool {
    (caps.sync.change != SyncKind::None || !dirty)
        && match step {
            LspTaskStep::Format if selection => caps.interactive.range_formatting,
            LspTaskStep::Format => caps.interactive.formatting,
            LspTaskStep::Source(kind, configured) => {
                if *configured {
                    caps.interactive.offers_configured_action(kind)
                } else {
                    caps.interactive.offers_action(kind)
                }
            }
            LspTaskStep::ResolveSource(kind) => caps.interactive.offers_configured_action(kind),
        }
}

/// 从服务器返回的候选列表中挑选一条类别 `kind` 的操作：优先取类别恰为 `kind` 的操作，
/// 其次取第一条带编辑或支持延迟解析的子类别操作。只带命令的操作不适用，命令的修改范围无法预先检查。
fn pick_action(mut actions: Vec<CodeAction>, kind: &str, can_resolve: bool) -> Option<CodeAction> {
    let idx = actions
        .iter()
        .position(|a| a.edits_within(kind, can_resolve) && a.kind.as_deref() == Some(kind))
        .or_else(|| (actions.iter()).position(|a| a.edits_within(kind, can_resolve)))?;
    Some(actions.swap_remove(idx))
}
