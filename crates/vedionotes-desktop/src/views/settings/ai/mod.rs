//! AI Access settings panel router (sub-navigation moved to vertical rail in `settings/mod.rs`).

pub mod capabilities;
pub mod llm;
pub mod prompts;

use rune::El;

use crate::state::{AiSubTab, AppState};
use crate::theme::Tokens;

pub fn view(s: &AppState, t: Tokens, width: f32) -> El {
    match s.nav.ai_sub_tab {
        AiSubTab::Llm => llm::view(s, t, width),
        AiSubTab::Prompts => prompts::view(s, t),
        other => capabilities::view(s, t, other),
    }
}
