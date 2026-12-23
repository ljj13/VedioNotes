//! Library, History, semantic search, screenshot preview cache, and Q&A state.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use rune::{Image, ImageCache, TextEdit};
use vedionotes_core::ai_capabilities::{SearchHit, WebSearchResult};
use vedionotes_core::domain::AppError;
use vedionotes_core::history_store::{
    HistoryEntry, LibraryEntry, LibrarySnapshot, LibrarySort, NoteChatTurn,
};

/// Library, History, and Search state.
pub struct LibraryState {
    pub search_input: TextEdit,
    pub favorite_only: bool,
    pub sort: LibrarySort,
    pub tag_filter: Option<String>,
    pub semantic_mode: bool,
    pub semantic_busy: bool,
    pub semantic_hits: Vec<SearchHit>,
    pub snapshot: Option<LibrarySnapshot>,
    pub entries: Vec<LibraryEntry>,
    pub history: Vec<HistoryEntry>,
    pub selected_id: Option<i64>,
    pub selected_markdown: Option<String>,
    pub selected_loading: bool,
    pub selected_error: Option<AppError>,
    pub rename_input: TextEdit,
    pub renaming: bool,
    pub tags_input: TextEdit,
    pub editing_tags: bool,
    pub pending_delete_id: Option<i64>,
    pub drawer_chat_open: bool,

    // Capability outputs triggered from Reader / Result views
    pub last_tts_path: Option<String>,
    pub last_image_path: Option<String>,
    pub capability_busy: bool,
    pub indexing_note_id: Option<i64>,

    // Asynchronous screenshot / cover preview cache
    pub image_cache: Option<ImageCache>,
    pub decoded_images: BTreeMap<PathBuf, Image>,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            search_input: TextEdit::new(""),
            favorite_only: false,
            sort: LibrarySort::Newest,
            tag_filter: None,
            semantic_mode: false,
            semantic_busy: false,
            semantic_hits: Vec::new(),
            snapshot: None,
            entries: Vec::new(),
            history: Vec::new(),
            selected_id: None,
            selected_markdown: None,
            selected_loading: false,
            selected_error: None,
            rename_input: TextEdit::new(""),
            renaming: false,
            tags_input: TextEdit::new(""),
            editing_tags: false,
            pending_delete_id: None,
            drawer_chat_open: false,
            last_tts_path: None,
            last_image_path: None,
            capability_busy: false,
            indexing_note_id: None,
            image_cache: None,
            decoded_images: BTreeMap::new(),
        }
    }
}

impl LibraryState {
    /// Queue async thumbnail decodes for the currently selected note's screenshots.
    pub fn preload_selected_screenshots(&mut self, waker: Option<rune::Waker>) {
        let Some(sel_id) = self.selected_id else {
            return;
        };
        let Some(entry) = self.entries.iter().find(|e| e.id == sel_id) else {
            return;
        };
        let missing: Vec<PathBuf> = entry
            .screenshot_paths
            .iter()
            .filter(|p| p.is_file() && !self.decoded_images.contains_key(*p))
            .cloned()
            .collect();
        if missing.is_empty() {
            return;
        }
        let cache = self.image_cache.get_or_insert_with(|| {
            if let Some(w) = waker {
                ImageCache::new(Arc::new(move || w()))
            } else {
                ImageCache::new(Arc::new(|| {}))
            }
        });
        for p in missing {
            let img = cache.file(&p, 200.0, 2.0);
            self.decoded_images.insert(p, img);
        }
    }

    /// Collect sorted unique tags across currently loaded library entries.
    pub fn all_tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = self
            .entries
            .iter()
            .flat_map(|e| e.tags.iter().cloned())
            .collect();
        tags.sort();
        tags.dedup();
        tags
    }
}

/// Single-note Q&A state.
pub struct QaState {
    pub note_id: Option<i64>,
    pub turns: Vec<NoteChatTurn>,
    pub question_input: TextEdit,
    pub web_search_enabled: bool,
    pub web_searching: bool,
    pub web_search_results: Vec<WebSearchResult>,
    pub asking: bool,
    pub error: Option<AppError>,
}

impl Default for QaState {
    fn default() -> Self {
        Self {
            note_id: None,
            turns: Vec::new(),
            question_input: TextEdit::new(""),
            web_search_enabled: false,
            web_searching: false,
            web_search_results: Vec::new(),
            asking: false,
            error: None,
        }
    }
}
