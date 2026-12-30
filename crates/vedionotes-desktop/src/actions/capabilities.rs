//! Extended AI capabilities (vector, rerank, web search, TTS, image, local agent)
//! with shared refresh helper to eliminate duplication.

use vedionotes_core::capability_store::{
    ImageConfig, LocalAgentConfig, RerankConfig, TtsConfig, VectorConfig, WebSearchConfig,
};
use vedionotes_core::commands;
use vedionotes_core::domain::{AppError, SecretInput};

use super::Dispatcher;
use crate::events::CoreEvent;

impl Dispatcher {
    fn finish_capability_save(&self, ok_msg: &'static str, result: Result<(), AppError>) {
        match result {
            Ok(()) => {
                let svc = &self.backend.services;
                self.emit(CoreEvent::CapabilitiesLoaded {
                    settings: commands::get_capability_settings(svc),
                    status: commands::get_capability_status(svc),
                    agents: commands::detect_local_agents(svc).unwrap_or_default(),
                });
                self.emit(CoreEvent::Toast {
                    message: ok_msg.into(),
                    is_error: false,
                });
            }
            Err(e) => self.emit(CoreEvent::Toast {
                message: e.message,
                is_error: true,
            }),
        }
    }

    pub fn save_vector_capability(&self, cfg: VectorConfig, cred: Option<SecretInput>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::save_vector_config(&d.backend.services, cfg, cred).map(|_| ());
            d.finish_capability_save("向量能力配置已保存", res);
        });
    }

    pub fn save_rerank_capability(&self, cfg: RerankConfig, cred: Option<SecretInput>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::save_rerank_config(&d.backend.services, cfg, cred).map(|_| ());
            d.finish_capability_save("重排能力配置已保存", res);
        });
    }

    pub fn save_web_search_capability(&self, cfg: WebSearchConfig, cred: Option<SecretInput>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::save_web_search_config(&d.backend.services, cfg, cred).map(|_| ());
            d.finish_capability_save("联网搜索配置已保存", res);
        });
    }

    pub fn save_tts_capability(&self, cfg: TtsConfig, cred: Option<SecretInput>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::save_tts_config(&d.backend.services, cfg, cred).map(|_| ());
            d.finish_capability_save("TTS 语音合成配置已保存", res);
            let tts_has = commands::has_profile_credential(
                &d.backend.services,
                "capability_tts".into(),
                "tts-default".into(),
            )
            .ok();
            d.emit(CoreEvent::TtsCredentialPresence(tts_has));
        });
    }

    pub fn save_image_capability(&self, cfg: ImageConfig, cred: Option<SecretInput>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::save_image_config(&d.backend.services, cfg, cred).map(|_| ());
            d.finish_capability_save("图像生成配置已保存", res);
        });
    }

    pub fn save_local_agent_capability(&self, cfg: LocalAgentConfig) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::save_local_agent_config(&d.backend.services, cfg).map(|_| ());
            d.finish_capability_save("本地智能体配置已保存", res);
        });
    }

    pub fn test_capability(&self, kind: &'static str) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = match kind {
                "vector" => commands::test_vector_config(&d.backend.services).await,
                "rerank" => commands::test_rerank_config(&d.backend.services).await,
                "web_search" => commands::test_web_search_config(&d.backend.services).await,
                "tts" => commands::test_tts_config(&d.backend.services).await,
                "image" => commands::test_image_config(&d.backend.services).await,
                _ => commands::test_local_agent_config(&d.backend.services),
            };
            d.emit(CoreEvent::CapabilityTestDone(kind.to_string(), res));
        });
    }

    pub fn index_note(&self, note_id: String, text: String) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::index_note(&d.backend.services, note_id, text).await;
            d.emit(CoreEvent::NoteIndexed(res));
        });
    }

    pub fn semantic_search_tracked(&self, query: String, limit: usize, request_id: u64) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::semantic_search(&d.backend.services, query.clone(), limit).await;
            d.emit(CoreEvent::SemanticSearchDoneTracked { request_id, query, result: res });
        });
    }

    pub fn web_search(&self, query: String) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::web_search(&d.backend.services, query).await;
            d.emit(CoreEvent::WebSearchDone(res));
        });
    }

    pub fn generate_attachment(
        &self,
        task_id: String,
        kind: crate::state::library::AttachmentKind,
        request_id: u64,
        input: String,
    ) {
        use crate::state::library::AttachmentKind;
        let d = self.clone();
        self.tokio.spawn(async move {
            let result = match kind {
                AttachmentKind::Speech => commands::synthesize_speech(&d.backend.services, input).await,
                AttachmentKind::Image => commands::generate_note_image(&d.backend.services, input).await,
            };
            d.emit(CoreEvent::AttachmentReady { task_id, kind, request_id, result });
        });
    }

    pub fn run_local_agent(&self, prompt: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::run_local_agent(&d.backend.services, prompt);
            d.emit(CoreEvent::LocalAgentRunDone(res));
        });
    }
}
