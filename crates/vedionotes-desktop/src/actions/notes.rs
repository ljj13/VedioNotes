//! Note library, history, tags, Q&A, and export actions.

use vedionotes_core::commands;
use vedionotes_core::data_management::ExportFormat;
use vedionotes_core::domain::AppError;
use vedionotes_core::history_store::{LibraryQuery, LibrarySort};

use super::Dispatcher;
use crate::events::CoreEvent;

impl Dispatcher {
    pub fn refresh_library(
        &self,
        query_text: String,
        favorite_only: bool,
        tag: Option<String>,
        sort: LibrarySort,
    ) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let query = LibraryQuery {
                text: query_text.trim().to_string(),
                favorite: favorite_only.then_some(true),
                tag: tag.filter(|t| !t.trim().is_empty()),
                sort,
                limit: 200,
                offset: 0,
            };
            let result = commands::search_library(&d.backend.services, query);
            d.emit(CoreEvent::LibraryRefreshed(result));
        });
    }

    pub fn load_history_markdown(&self, id: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let result = commands::get_history_markdown(&d.backend.services, id);
            d.emit(CoreEvent::HistoryMarkdownLoaded { id, result });
        });
    }

    pub fn load_history_conversation(&self, id: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let result = commands::list_history_conversation(&d.backend.services, id);
            d.emit(CoreEvent::NoteChatLoaded {
                history_id: id,
                result,
            });
        });
    }

    #[allow(dead_code)]
    pub fn load_history_detail(&self, id: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || match commands::get_history(&d.backend.services, id) {
            Ok(Some(entry)) => d.emit(CoreEvent::HistoryDetailLoaded(Ok(entry))),
            Ok(None) => d.emit(CoreEvent::HistoryDetailLoaded(Err(AppError::new(
                "history_not_found",
                "未找到该历史记录。",
                "请刷新笔记库。",
            )))),
            Err(e) => d.emit(CoreEvent::HistoryDetailLoaded(Err(e))),
        });
    }

    pub fn mark_note_opened(&self, id: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::mark_note_opened(d.backend.events.clone(), &d.backend.services, id);
            d.emit(CoreEvent::NoteOpened { id, result: res });
        });
    }

    pub fn set_note_favorite(&self, id: i64, favorite: bool) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::set_note_favorite(
                d.backend.events.clone(),
                &d.backend.services,
                id,
                favorite,
            );
            d.emit(CoreEvent::NoteActionDone {
                toast: if favorite {
                    "已收藏笔记".into()
                } else {
                    "已取消收藏".into()
                },
                error: res.err(),
            });
        });
    }

    pub fn set_note_tags(&self, id: i64, tags: Vec<String>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res =
                commands::set_note_tags(d.backend.events.clone(), &d.backend.services, id, tags);
            d.emit(CoreEvent::NoteActionDone {
                toast: "已更新笔记标签".into(),
                error: res.err(),
            });
        });
    }

    pub fn rename_note(&self, id: i64, new_title: String, revision: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::rename_note(
                d.backend.events.clone(),
                &d.backend.services,
                id,
                new_title,
                revision,
            );
            d.emit(CoreEvent::NoteActionDone {
                toast: "已重命名笔记".into(),
                error: res.err(),
            });
        });
    }

    pub fn delete_history(&self, id: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::delete_history(d.backend.events.clone(), &d.backend.services, id);
            d.emit(CoreEvent::NoteActionDone {
                toast: "已删除笔记".into(),
                error: res.err(),
            });
        });
    }

    pub fn ask_note(&self, id: i64, question: String) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::ask_history_note(&d.backend.services, id, question).await;
            d.emit(CoreEvent::NoteChatCompleted {
                history_id: id,
                result: res,
            });
        });
    }

    pub fn export_note(&self, title: String, markdown: String, format: ExportFormat) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::export_note(title, markdown, format, &d.backend.services);
            d.emit(CoreEvent::ExportDone(res));
        });
    }

    pub fn copy_result_file(&self, src: String, dst: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::copy_markdown_result(src, dst);
            d.emit(CoreEvent::CopyDone(res));
        });
    }
}
