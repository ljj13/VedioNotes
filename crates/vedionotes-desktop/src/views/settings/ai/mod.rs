//! AI Access settings shell (LLM catalog & custom profiles, extended capabilities,
//! and prompt/note style manager).

pub mod capabilities;
pub mod llm;
pub mod prompts;

use rune::{El, col, row};

use crate::state::{AiSubTab, AppState};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let sub_labels = ["大模型", "向量", "重排", "联网搜索", "TTS", "作图", "本地智能体", "提示词"];
    let sub_idx = match s.nav.ai_sub_tab {
        AiSubTab::Llm => 0,
        AiSubTab::Vector => 1,
        AiSubTab::Rerank => 2,
        AiSubTab::WebSearch => 3,
        AiSubTab::Tts => 4,
        AiSubTab::Image => 5,
        AiSubTab::LocalAgent => 6,
        AiSubTab::Prompts => 7,
    };

    let tabs = theme::segmented_tabs(
        t,
        "ai-subtabs",
        &sub_labels,
        sub_idx,
        |s: &mut AppState, idx, _| {
            let next = match idx {
                0 => AiSubTab::Llm,
                1 => AiSubTab::Vector,
                2 => AiSubTab::Rerank,
                3 => AiSubTab::WebSearch,
                4 => AiSubTab::Tts,
                5 => AiSubTab::Image,
                6 => AiSubTab::LocalAgent,
                _ => AiSubTab::Prompts,
            };
            if next != s.nav.ai_sub_tab {
                s.settings.clear_revealed_secret();
                s.nav.ai_sub_tab = next;
                s.sync_capability_fields(next);
            }
        },
    );

    let panel = match s.nav.ai_sub_tab {
        AiSubTab::Llm => llm::view(s, t),
        AiSubTab::Prompts => prompts::view(s, t),
        other => capabilities::view(s, t, other),
    };

    col()
        .w_full()
        .gap(t.s4())
        .child(row().w_full().items_center().child(tabs))
        .child(panel)
}
