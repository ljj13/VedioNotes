//! Task execution, cancellation, retry, and search actions.

use vedionotes_core::commands;
use vedionotes_core::domain::{InputSource, TaskOptions};

use super::Dispatcher;
use crate::events::CoreEvent;

impl Dispatcher {
    // Keep the complete task-to-note association, including tasks outside
    // the current filter. AppState::filtered_tasks filters the displayed rows.
    pub fn refresh_tasks(&self) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::list_task_records(&d.backend.services, String::new());
            d.emit(CoreEvent::TasksRefreshed(res));
        });
    }

    pub fn retry_task_record(&self, id: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::retry_task_record(&d.backend.services, id);
            d.emit(CoreEvent::TaskRetryReady(res));
        });
    }

    pub fn start_distillation(
        &self,
        task_id: String,
        source: InputSource,
        transcription_profile_id: String,
        summary_profile_id: String,
        options: TaskOptions,
    ) {
        let d = self.clone();
        let tid = task_id.clone();
        self.tokio.spawn(async move {
            if let Err(err) = commands::start_distillation(
                d.backend.events.clone(),
                &d.backend.app_state,
                &d.backend.services,
                task_id,
                source,
                transcription_profile_id,
                summary_profile_id,
                Some(options),
            )
            .await
            {
                d.emit(CoreEvent::TaskError {
                    task_id: tid,
                    error: err,
                });
            }
        });
    }

    pub fn cancel_distillation(&self, task_id: String) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let _ = commands::cancel_distillation(&d.backend.app_state, task_id).await;
        });
    }
}
