//! Headless verification scenes (`--snap`, `--tree`, `--script`, `--list-scenes`)
//! with realistic Chinese sample data across every major workspace view and theme.

use std::path::PathBuf;

use rune::ColorScheme;
use vedionotes_core::commands::DownloadCookieStatus;
use vedionotes_core::cuda_runtime::{CudaRuntimeState, CudaRuntimeStatus, LocalComputeMode};
use vedionotes_core::data_management::{
    AboutComponent, AboutSnapshot, CacheCategory, CacheUsage, CacheUsageItem, LogDescriptor,
    LogTail,
};
use vedionotes_core::domain::{
    AppError, DownloadTelemetry, NoteStyle, ProviderFallbackEvent, TaskProgress, TaskStage,
    TranscriptionMode,
};
use vedionotes_core::history_store::{LibraryEntry, NoteChatTurn};
use vedionotes_core::task_store::{HomeSnapshot, TaskRecord, TaskState};

use crate::state::{AiSubTab, AppState, Route, SettingsTab, TranscriptionTab};

const SAMPLE_MARKDOWN: &str = r#"# 深入理解 Rust + Rune 原生 GPU 桌面架构

> **核心结论**：用原生 Rust UI 框架 Rune 替换 Tauri 2 + React + WebView2，可显著降低内存占用与启动耗时，并统一前后端类型与业务边界。

## 关键依据

1. **零 IPC 通信开销** `[02:14]` — 前端状态与后端存储、模型推理在同一进程内通过原生 Rust 接口直连，省去 JSON 序列化往返。
2. **GPU 加速与 CPU 自动回退** `[06:42]` — 默认启用 `wgpu` / Vulkan 管线，无硬件 GPU 时自动切换至 `CpuPainter` 软件渲染。
3. **流式 Markdown 与长列表虚拟化** `[11:08]` — `rune_kit::Markdown` 支持增量块解析，表格与代码块均可选中复制；`El::virtual_rows` 支持万级条目流畅滚动。

## 架构对比

| 维度 | Tauri 2 + React + WebView2 | Rust + Rune Native |
| --- | --- | --- |
| 界面渲染 | Chromium / WebView2 | 原生 GPU + CpuPainter |
| 前后端通信 | IPC JSON 序列化 | 同进程原生 Rust 调用 |
| 列表滚动 | DOM / JS 虚拟化 | `El::virtual_rows` |
| 自动化验证 | 浏览器 / Playwright | 内置 `--snap` / `--tree` |

```rust
// 使用原生 Tracked 状态与无头测试驱动 UI
fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let dark = s.is_dark(cx.system_dark());
    let t = Tokens::resolve(dark, cx.env().scale, s.nav.density);
    col().w_full().h_full().fill(t.bg).child(page_body(s, t))
}
```

## 启示与行动项

- [x] 将核心业务模块拆分为独立 `vedionotes-core` crate
- [x] 固定 `anomalyco/rune` Git revision，确保可复现构建
- [ ] 在 Windows 真机补齐 FFmpeg sidecar 并验证打包
"#;

pub fn seed_demo_data(s: &mut AppState) {
    s.is_headless_scene = true;
    let notes = vec![
        LibraryEntry {
            id: 1,
            title: "深入理解 Rust + Rune 原生 GPU 桌面架构".into(),
            source: "https://www.bilibili.com/video/BV1xx411c7mD".into(),
            note_template: "core_distillation".into(),
            note_style: NoteStyle::Detailed,
            created_at: "2026-12-22 14:20".into(),
            updated_at: "2026-12-22 14:25".into(),
            revision: 3,
            markdown_path: PathBuf::from("/notes/rust-rune-arch.md"),
            transcript_path: PathBuf::from("/notes/rust-rune-arch.txt"),
            thumbnail_path: None,
            screenshot_paths: Vec::new(),
            favorite: true,
            tags: vec!["Rust".into(), "GUI".into(), "架构".into()],
            last_opened_at: Some("2026-12-22 14:30".into()),
        },
        LibraryEntry {
            id: 2,
            title: "Whisper.cpp CUDA 与 SenseVoice CPU 性能实测".into(),
            source: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".into(),
            note_template: "core_distillation".into(),
            note_style: NoteStyle::Academic,
            created_at: "2026-12-21 19:05".into(),
            updated_at: "2026-12-21 19:12".into(),
            revision: 1,
            markdown_path: PathBuf::from("/notes/asr-bench.md"),
            transcript_path: PathBuf::from("/notes/asr-bench.txt"),
            thumbnail_path: None,
            screenshot_paths: Vec::new(),
            favorite: false,
            tags: vec!["ASR".into(), "性能".into()],
            last_opened_at: None,
        },
        LibraryEntry {
            id: 3,
            title: "产品需求评审会议纪要（VedioNotes v0.1）".into(),
            source: "/media/meetings/2026-12-review.mp4".into(),
            note_template: "core_distillation".into(),
            note_style: NoteStyle::MeetingMinutes,
            created_at: "2026-12-20 10:00".into(),
            updated_at: "2026-12-20 10:15".into(),
            revision: 2,
            markdown_path: PathBuf::from("/notes/meeting.md"),
            transcript_path: PathBuf::from("/notes/meeting.txt"),
            thumbnail_path: None,
            screenshot_paths: Vec::new(),
            favorite: true,
            tags: vec!["会议".into()],
            last_opened_at: None,
        },
        LibraryEntry {
            id: 4,
            title: "高效技术笔记提炼方法论与提示词设计".into(),
            source: "https://www.douyin.com/video/7400000000000000000".into(),
            note_template: "core_distillation".into(),
            note_style: NoteStyle::Tutorial,
            created_at: "2026-12-19 21:40".into(),
            updated_at: "2026-12-19 21:40".into(),
            revision: 1,
            markdown_path: PathBuf::from("/notes/prompt-guide.md"),
            transcript_path: PathBuf::from("/notes/prompt-guide.txt"),
            thumbnail_path: None,
            screenshot_paths: Vec::new(),
            favorite: false,
            tags: vec!["AI".into(), "方法论".into()],
            last_opened_at: None,
        },
    ];

    let tasks = vec![
        TaskRecord {
            id: 101,
            task_id: "t-101".into(),
            title: "深入理解 Rust + Rune 原生 GPU 桌面架构".into(),
            source_label: "bilibili.com/video/BV1xx411c7mD".into(),
            state: TaskState::Succeeded,
            started_at: "2026-12-22 14:19".into(),
            finished_at: Some("2026-12-22 14:20".into()),
            duration_ms: Some(18_400),
            transcription_profile_id: "local-sv".into(),
            transcription_profile_name: "SenseVoice CPU".into(),
            transcription_model: "sensevoice-int8".into(),
            summary_profile_id: "deepseek".into(),
            summary_profile_name: "DeepSeek".into(),
            summary_model: "deepseek-chat".into(),
            compute: "CPU".into(),
            note_id: Some(1),
            error_code: None,
            diagnostic_log_id: None,
        },
        TaskRecord {
            id: 102,
            task_id: "t-102".into(),
            title: "Whisper.cpp CUDA 与 SenseVoice CPU 性能实测".into(),
            source_label: "youtube.com/watch?v=dQw4w9WgXcQ".into(),
            state: TaskState::Succeeded,
            started_at: "2026-12-21 19:03".into(),
            finished_at: Some("2026-12-21 19:05".into()),
            duration_ms: Some(64_200),
            transcription_profile_id: "whisper".into(),
            transcription_profile_name: "Whisper GPU".into(),
            transcription_model: "large-v3-turbo".into(),
            summary_profile_id: "mimo".into(),
            summary_profile_name: "MiMo".into(),
            summary_model: "mimo-v2.5".into(),
            compute: "CUDA".into(),
            note_id: Some(2),
            error_code: None,
            diagnostic_log_id: None,
        },
        TaskRecord {
            id: 103,
            task_id: "t-103".into(),
            title: "抖音长视频音频抓取测试".into(),
            source_label: "douyin.com/video/740000123456".into(),
            state: TaskState::Failed,
            started_at: "2026-12-21 15:10".into(),
            finished_at: Some("2026-12-21 15:11".into()),
            duration_ms: Some(8_100),
            transcription_profile_id: "tencent".into(),
            transcription_profile_name: "腾讯云极速版".into(),
            transcription_model: "16k_zh".into(),
            summary_profile_id: "deepseek".into(),
            summary_profile_name: "DeepSeek".into(),
            summary_model: "deepseek-chat".into(),
            compute: "Online".into(),
            note_id: None,
            error_code: Some("download_rate_limited".into()),
            diagnostic_log_id: Some("video-distiller.log".into()),
        },
        TaskRecord {
            id: 104,
            task_id: "t-104".into(),
            title: "产品需求评审会议纪要（实时）".into(),
            source_label: "2026-12-review.mp4".into(),
            state: TaskState::Running,
            started_at: "2026-12-22 14:32".into(),
            finished_at: None,
            duration_ms: None,
            transcription_profile_id: "local-sv".into(),
            transcription_profile_name: "SenseVoice CPU".into(),
            transcription_model: "sensevoice-int8".into(),
            summary_profile_id: "deepseek".into(),
            summary_profile_name: "DeepSeek".into(),
            summary_model: "deepseek-chat".into(),
            compute: "CPU".into(),
            note_id: None,
            error_code: None,
            diagnostic_log_id: None,
        },
    ];

    s.home = Some(HomeSnapshot {
        note_count: notes.len() as u64,
        task_count: tasks.len() as u64,
        ready_local_model_count: 2,
        recent_notes: notes.clone(),
        recent_tasks: tasks.clone(),
    });
    s.library.entries = notes;
    s.library.selected_id = Some(1);
    s.library.selected_markdown = Some(SAMPLE_MARKDOWN.to_string());
    s.tasks = tasks;
    s.task.last_result = Some(AppState::make_demo_distillation_result(
        "t-101",
        "深入理解 Rust + Rune 原生 GPU 桌面架构",
        SAMPLE_MARKDOWN,
        "/home/user/Videos/video-distiller/深入理解 Rust + Rune 原生 GPU 桌面架构.md",
    ));
    s.task.last_result_source = "https://www.bilibili.com/video/BV1xx411c7mD".into();
    s.task.last_result_style = "detailed".into();
    s.task.last_result_template = "core_distillation".into();
    s.qa.note_id = Some(1);
    s.qa.turns = vec![
        NoteChatTurn::user("Rune 相比 Tauri 2 + WebView2 最大的架构优势是什么？"),
        NoteChatTurn::assistant(
            "根据当前笔记内容，核心优势体现在三点：\n\n1. **零 IPC 与零 WebView2 依赖**：UI 与业务层共享 Rust 类型，直接同进程调用。\n2. **GPU 加速 + CPU 自动回退**：有 Vulkan/Metal/DX12 时使用统一 `uber-quad` 管线，无 GPU 环境自动回退 `CpuPainter`。\n3. **内置无头测试能力**：通过 `--snap`、`--tree` 与 `--script` 可直接在 Linux CI 中完成 UI 截图与元素树校验。",
        ),
    ];
    s.settings.cuda_status = Some(CudaRuntimeStatus {
        state: CudaRuntimeState::NotInstalled,
        gpu_name: None,
        version: "v1.8.3".into(),
        compute_mode: LocalComputeMode::Auto,
        message: Some("未检测到 NVIDIA CUDA 环境，自动回退 CPU".into()),
    });
    s.settings.cookie_status = Some(DownloadCookieStatus {
        bilibili: true,
        douyin: false,
        youtube: false,
    });
    s.settings.cache_usage = Some(CacheUsage {
        total_bytes: 42 * 1024 * 1024,
        categories: vec![CacheUsageItem {
            category: CacheCategory::TemporaryMedia,
            bytes: 42 * 1024 * 1024,
            file_count: 3,
        }],
    });
    s.settings.logs = vec![LogDescriptor {
        id: "video-distiller.log".into(),
        name: "video-distiller.log".into(),
        bytes: 4_820,
        modified_at: Some("2026-12-22 14:30".into()),
    }];
    s.settings.log_tail = Some(LogTail {
        id: "video-distiller.log".into(),
        content: r#"{"level":"info","event":"app_started","renderer":"cpu_painter"}
{"level":"info","event":"stage_changed","taskId":"t-101","stage":"transcribing","percent":52}
{"level":"info","event":"task_completed","taskId":"t-101","percent":100,"elapsedMs":18400}"#.into(),
        truncated: false,
    });
    s.settings.about = Some(AboutSnapshot {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        tauri_version: "Rune native".into(),
        frontend_version: "Rune + rune-kit (GPU / CPU fallback)".into(),
        rust_version: option_env!("VIDEO_DISTILLER_RUST_VERSION")
            .unwrap_or("rustc 1.100.0")
            .into(),
        app_data_dir: "/home/antigravity/.local/share/VedioNotes".into(),
        export_dir: "/home/antigravity/Videos/video-distiller".into(),
        log_dir: "/home/antigravity/.local/share/VedioNotes/logs".into(),
        components: vec![
            AboutComponent {
                name: "Rune".into(),
                version: "5a46d97f (pinned)".into(),
                status: "ready".into(),
                license: "MIT".into(),
            },
            AboutComponent {
                name: "SenseVoice".into(),
                version: "int8".into(),
                status: "ready".into(),
                license: "MIT".into(),
            },
            AboutComponent {
                name: "whisper.cpp".into(),
                version: "v1.8.3".into(),
                status: "model_required".into(),
                license: "MIT".into(),
            },
        ],
    });
    {
        use vedionotes_core::artifact_download::ArtifactState;
        use vedionotes_core::model_services::{
            DiscoveredModel, ModelCapability, ModelSource, now_epoch_secs,
        };
        use vedionotes_core::sensevoice_models::{
            SenseVoiceModelId, SenseVoiceModelStatus, SenseVoiceStatus,
        };

        s.settings.sensevoice_status = Some(SenseVoiceStatus {
            state: ArtifactState::Ready,
            selected_model: SenseVoiceModelId::Int8,
            runtime_ready: true,
            tokens_ready: true,
            model_path: None,
            models: vec![
                SenseVoiceModelStatus {
                    id: SenseVoiceModelId::Int8,
                    state: ArtifactState::Ready,
                    downloaded_bytes: 239_233_841,
                    total_bytes: 239_233_841,
                    is_selected: true,
                },
                SenseVoiceModelStatus {
                    id: SenseVoiceModelId::Float32,
                    state: ArtifactState::Missing,
                    downloaded_bytes: 0,
                    total_bytes: 937_617_178,
                    is_selected: false,
                },
            ],
            downloaded_bytes: 261_325_095,
            total_bytes: 261_325_095,
        });
        s.settings.sensevoice_preferred_model = Some(SenseVoiceModelId::Int8);

        s.settings.provider_has_cred.insert("deepseek".into());
        s.settings.provider_has_cred.insert("xiaomi".into());
        let entry = s
            .settings
            .model_service_prefs
            .settings
            .entry("deepseek".into())
            .or_default();
        entry.favorite = true;
        entry.enabled = true;
        entry.selected_model = Some("deepseek-chat".into());

        s.settings.selected_catalog_provider = Some("xiaomi".into());
        s.settings.selected_catalog_model = Some("mimo-v2.5-flash".into());
        s.settings.provider_last_fetched_secs = now_epoch_secs();
        s.settings.provider_cache_from_disk = true;
        s.settings.provider_cache_stale = false;
        s.settings.provider_live_models = vec![
            DiscoveredModel {
                id: "mimo-v2-tts".into(),
                display_name: None,
                capability: ModelCapability::Tts,
                capability_override: None,
                source: ModelSource::Remote,
                context_length: None,
            },
            DiscoveredModel {
                id: "mimo-v2.5-asr".into(),
                display_name: None,
                capability: ModelCapability::Asr,
                capability_override: None,
                source: ModelSource::Remote,
                context_length: None,
            },
            DiscoveredModel {
                id: "mimo-v2.5-flash".into(),
                display_name: None,
                capability: ModelCapability::Chat,
                capability_override: None,
                source: ModelSource::Remote,
                context_length: Some(128_000),
            },
            DiscoveredModel {
                id: "mimo-v2.5-pro".into(),
                display_name: None,
                capability: ModelCapability::Multimodal,
                capability_override: None,
                source: ModelSource::Manual,
                context_length: Some(256_000),
            },
        ];
    }
    if let Ok(catalog) = vedionotes_core::commands::get_summary_provider_catalog() {
        s.settings.catalog = catalog;
    }
    s.settings.preferences = Some(vedionotes_core::preferences::AppPreferences {
        transcription_mode: TranscriptionMode::SensevoiceCpu,
        ..Default::default()
    });
    s.settings.has_active_summary_cred = Some(true);
    s.settings.has_active_asr_cred = Some(true);
    s.settings.profiles = Some(vedionotes_core::profiles::AppProfiles {
        schema_version: 2,
        migration_required: false,
        active_transcription_profile_id: Some("asr-tencent".into()),
        fallback_transcription_profile_id: Some("asr-mimo".into()),
        active_summary_profile_id: Some("sum-deepseek".into()),
        transcription_profiles: vec![
            vedionotes_core::profiles::TranscriptionProfile {
                id: "asr-tencent".into(),
                name: "腾讯云极速版".into(),
                provider: vedionotes_core::profiles::TranscriptionProviderKind::TencentFlash,
                base_url: "https://asr.cloud.tencent.com".into(),
                model: "16k_zh".into(),
                online_options: vedionotes_core::profiles::OnlineTranscriptionOptions {
                    language: vedionotes_core::profiles::OnlineTranscriptionLanguage::Zh,
                    timeout_ms: 90_000,
                    max_concurrency: 3,
                },
                enabled: true,
                built_in: false,
            },
            vedionotes_core::profiles::TranscriptionProfile {
                id: "asr-mimo".into(),
                name: "MiMo ASR 备用".into(),
                provider: vedionotes_core::profiles::TranscriptionProviderKind::MimoAsr,
                base_url: "https://api.xiaomimimo.com".into(),
                model: "mimo-v2.5-asr".into(),
                online_options: vedionotes_core::profiles::OnlineTranscriptionOptions::default(),
                enabled: true,
                built_in: false,
            },
        ],
        summary_profiles: vec![vedionotes_core::profiles::SummaryProfile {
            id: "sum-deepseek".into(),
            name: "DeepSeek Chat".into(),
            provider: vedionotes_core::profiles::SummaryProviderKind::DeepSeek,
            catalog_provider_id: Some("deepseek".into()),
            base_url: "https://api.deepseek.com/v1".into(),
            model: "deepseek-chat".into(),
            enabled: true,
            built_in: false,
        }],
    });
}

pub static SCENES: &[(&str, fn(&mut AppState))] = &[
    ("glass-lab", crate::glass::lab::Lab::open),
    ("glass-lab-motion", crate::glass::lab::Lab::record),
    ("default", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.route = Route::Home;
    }),
    ("home-loading", |s| {
        s.is_headless_scene = true;
        s.nav.route = Route::Home;
    }),
    ("palette-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.command_palette_open = true;
    }),
    ("shortcuts-light", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Settings;
        s.nav.settings_tab = SettingsTab::Appearance;
        s.nav.appearance = ColorScheme::Light;
        s.shortcuts.expanded = true;
    }),
    ("home-light", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Light;
        s.nav.route = Route::Home;
    }),
    ("create-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.task.url_input.replace_text("https://www.bilibili.com/video/BV1xx411c7mD");
        s.nav.route = Route::Create;
    }),
    ("create-local-narrow", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Create;
        s.nav.sidebar_width = 320.0;
        s.task.local_file = Some(PathBuf::from("/demo/recordings/project/产品需求与长视频交互体验阶段性评审会议纪要.mp4"));
        s.task.url_input.replace_text("https://example.org/demo");
    }),
    ("progress-subtitles", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Progress;
        s.task.running = true;
        s.task.progress = Some(TaskProgress {
            stage: TaskStage::Distilling, message: "正在根据字幕提炼笔记".into(),
            percent: 75, download: None,
        });
    }),
    ("progress-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.task.running = true;
        s.task.elapsed_secs = 27.0;
        s.task.active_source_label = "https://www.bilibili.com/video/BV1xx411c7mD".into();
        s.task.active_transcription_label = "SenseVoice CPU · int8".into();
        s.task.active_summary_label = "DeepSeek · deepseek-chat".into();
        s.task.progress = Some(TaskProgress {
            stage: TaskStage::Transcribing,
            message: "正在进行语音转写（分片 3/5）…".into(),
            percent: 62,
            download: Some(DownloadTelemetry {
                phase: "completed".into(),
                percent: Some(100.0),
                downloaded_bytes: 18 * 1024 * 1024,
                total_bytes: Some(18 * 1024 * 1024),
                speed_bytes_per_second: Some(4_800_000),
                eta_seconds: Some(0),
            }),
        });
        s.task.fallback_notice = Some(ProviderFallbackEvent {
            from_profile_id: "tencent-flash".into(),
            from_profile_name: "腾讯云极速版".into(),
            to_profile_id: "mimo-asr".into(),
            to_profile_name: "MiMo ASR".into(),
            reason: "quota_exhausted".into(),
        });
        s.nav.route = Route::Progress;
    }),
    ("result-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.route = Route::Result;
    }),
    ("result-light", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Light;
        s.nav.route = Route::Result;
        let title = "面向长视频与中文会议纪要的原生桌面阅读体验设计、性能验证与后续改进建议";
        let note = &mut s.task.last_result.as_mut().unwrap().distillation;
        note.title = title.into();
        note.markdown = format!("# {title}\n\n{}", SAMPLE_MARKDOWN.split_once('\n').unwrap().1);
        use crate::state::library::{Attachment, AttachmentKind};
        for (kind, path) in [(AttachmentKind::Speech, "demo/summary.wav"), (AttachmentKind::Image, "demo/cover.png")] {
            s.library.attachments.insert(("t-101".into(), kind), Attachment {
                path: Some(path.into()), ..Default::default()
            });
        }
    }),
    ("qa-empty", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Qa;
        s.qa.note_id = None;
        s.library.selected_id = None;
        s.qa.turns.clear();
    }),
    ("library-filter-empty", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Library;
        s.library.search_input.replace_text("无匹配的查询");
    }),
    ("library-read-error", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Library;
        s.library.selected_markdown = None;
        s.library.selected_error = Some(AppError::new("read", "文件不可用", "请检查文件位置。"));
    }),
    ("library-empty", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Library;
        s.library.entries.clear();
        s.library.selected_id = None;
        let home = s.home.as_mut().unwrap();
        home.recent_notes.clear();
        home.note_count = 0;
    }),
    ("library-semantic", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Library;
        s.library.semantic_mode = true;
    }),
    ("library-loading", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Library;
        s.library.selected_loading = true;
        s.library.selected_markdown = None;
    }),
    ("library-semantic-busy", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Library;
        s.library.semantic_mode = true;
        s.library.semantic_busy = true;
        s.library.search_input.replace_text("如何缓存");
        s.library.semantic_query = "如何缓存".into();
    }),
    ("library-semantic-empty", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Library;
        s.library.semantic_mode = true;
        s.library.search_input.replace_text("如何缓存");
        s.library.semantic_query = "如何缓存".into();
    }),
    ("library-semantic-error", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Library;
        s.library.semantic_mode = true;
        s.library.search_input.replace_text("如何缓存");
        s.library.semantic_query = "如何缓存".into();
        s.library.semantic_error = Some(AppError::new("search", "检索失败", "请检查向量服务并重试"));
    }),
    ("home-first-use", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Home;
        s.library.entries.clear();
        s.library.selected_id = None;
        s.tasks.clear();
        let home = s.home.as_mut().unwrap();
        home.recent_notes.clear();
        home.recent_tasks.clear();
        home.note_count = 0;
        home.task_count = 0;
        s.settings.profiles.as_mut().unwrap().active_summary_profile_id = None;
    }),
    ("home-system-compact", |s| {
        seed_demo_data(s);
        s.nav.route = Route::Home;
        s.nav.appearance = ColorScheme::System;
        s.nav.density = crate::theme::DensityMode::Compact;
        s.nav.reduce_motion = true;
    }),
    ("library-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.route = Route::Library;
    }),
    ("library-light", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Light;
        s.nav.route = Route::Library;
    }),
    ("qa-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.route = Route::Qa;
    }),
    ("tasks-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.route = Route::Tasks;
    }),
    ("error-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.task.last_error = Some(AppError::new(
            "download_rate_limited",
            "平台接口触发临时频率限制，未能取得媒体音频。",
            "请在「设置 → 数据管理 → 平台连接」中配置可选 Cookie 或稍后重试。",
        ));
        s.nav.route = Route::Error;
    }),
    ("settings-appearance", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Appearance;
        s.nav.route = Route::Settings;
    }),
    ("settings-transcription", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Transcription;
        s.nav.transcription_tab = TranscriptionTab::Gpu;
        s.nav.route = Route::Settings;
    }),
    ("settings-ai", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Ai;
        s.nav.ai_sub_tab = AiSubTab::Llm;
        s.nav.route = Route::Settings;
    }),
    ("settings-data", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Data;
        s.nav.route = Route::Settings;
    }),
    ("settings-about", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::About;
        s.nav.route = Route::Settings;
    }),
    ("settings-ai-prompts", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Ai;
        s.nav.ai_sub_tab = AiSubTab::Prompts;
        s.settings.note_styles = Some(vedionotes_core::note_styles::NoteStylesState {
            revision: 2,
            selected_note_style_id: "detailed".into(),
            styles: vec![
                vedionotes_core::note_styles::NoteStylePrompt {
                    id: "minimal".into(),
                    kind: vedionotes_core::note_styles::NoteStyleKind::Builtin,
                    name: "精简".into(),
                    description: "聚焦核心结论与行动项".into(),
                    prompt: "请仅依据转写事实输出核心结论与待办。".into(),
                    enabled: true,
                    order: 1,
                    created_at: None,
                    updated_at: None,
                },
                vedionotes_core::note_styles::NoteStylePrompt {
                    id: "detailed".into(),
                    kind: vedionotes_core::note_styles::NoteStyleKind::Builtin,
                    name: "详细".into(),
                    description: "完整覆盖论据、细节与上下文".into(),
                    prompt: "请基于视频转写生成结构完整、包含关键依据与时间戳的详尽笔记。".into(),
                    enabled: true,
                    order: 2,
                    created_at: None,
                    updated_at: None,
                },
                vedionotes_core::note_styles::NoteStylePrompt {
                    id: "custom-arch".into(),
                    kind: vedionotes_core::note_styles::NoteStyleKind::Custom,
                    name: "架构评审".into(),
                    description: "提取技术决策、权衡与风险".into(),
                    prompt: "按背景、方案对比、性能数据与风险清单总结。".into(),
                    enabled: true,
                    order: 10,
                    created_at: None,
                    updated_at: None,
                },
            ],
        });
        s.settings.editing_prompt_id = Some("detailed".into());
        s.settings.editing_prompt_is_builtin = true;
        s.settings.prompt_name_input.replace_text("详细");
        s.settings.prompt_desc_input.replace_text("完整覆盖论据、细节与上下文");
        s.settings.prompt_body_input.replace_text(
            "请基于视频转写生成结构完整、包含关键依据与时间戳的详尽笔记；严禁编造转写中未出现的信息。",
        );
        s.nav.route = Route::Settings;
    }),
    ("settings-transcription-online", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Transcription;
        s.nav.transcription_tab = TranscriptionTab::Online;
        s.settings.preferences.as_mut().unwrap().transcription_mode = TranscriptionMode::OnlineProfile;
        s.nav.route = Route::Settings;
    }),
    ("library-tags-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.library.editing_tags = true;
        s.library.tags_input.replace_text("Rust, GUI, 架构, 性能测试");
        s.nav.route = Route::Library;
    }),
    ("confirm-modal-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.route = Route::Library;
        s.confirm_modal = Some(crate::state::ConfirmAction::DeleteNote {
            id: 1,
            title: "深入理解 Rust + Rune 原生 GPU 桌面架构".into(),
        });
    }),
    ("qa-websearch-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.settings.capability_status = Some(vedionotes_core::commands::CapabilityStatus {
            vector: vedionotes_core::commands::CapabilityStatusItem {
                enabled: true,
                configured: true,
                credential_ready: true,
                provider_id: "vector-default".into(),
            },
            rerank: vedionotes_core::commands::CapabilityStatusItem {
                enabled: false,
                configured: false,
                credential_ready: false,
                provider_id: "rerank-default".into(),
            },
            web_search: vedionotes_core::commands::CapabilityStatusItem {
                enabled: true,
                configured: true,
                credential_ready: true,
                provider_id: "web-search-default".into(),
            },
            tts: vedionotes_core::commands::CapabilityStatusItem {
                enabled: true,
                configured: true,
                credential_ready: true,
                provider_id: "tts-default".into(),
            },
            image: vedionotes_core::commands::CapabilityStatusItem {
                enabled: false,
                configured: false,
                credential_ready: false,
                provider_id: "image-default".into(),
            },
            local_agent: vedionotes_core::commands::CapabilityStatusItem {
                enabled: false,
                configured: false,
                credential_ready: false,
                provider_id: "local-agent-default".into(),
            },
        });
        s.qa.web_search_enabled = true;
        s.qa.web_search_results = vec![
            vedionotes_core::ai_capabilities::WebSearchResult {
                title: "Rune — GPU-accelerated Rust UI framework".into(),
                url: "https://github.com/anomalyco/rune".into(),
                snippet: "Keyed element trees, Taffy layout, analytic springs, and headless tooling.".into(),
            },
            vedionotes_core::ai_capabilities::WebSearchResult {
                title: "OpenCode v2.6.0 Native Architecture".into(),
                url: "https://github.com/anomalyco/opencode".into(),
                snippet: "Reference architecture for low-latency native desktop apps.".into(),
            },
        ];
        s.nav.route = Route::Qa;
    }),
    ("home-collapsed-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.sidebar_collapsed = true;
        s.nav.route = Route::Home;
    }),
    ("home-collapsed-light", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Light;
        s.nav.sidebar_collapsed = true;
        s.nav.route = Route::Home;
    }),
    ("library-more-menu-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.reader_more_menu_open = true;
        s.nav.route = Route::Library;
    }),
    ("quit-confirm-dark", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.task.running = true;
        s.nav.route = Route::Progress;
        s.confirm_modal = Some(crate::state::ConfirmAction::QuitWithRunningTask);
    }),
    ("settings-transcription-cpu-float32", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Transcription;
        s.nav.transcription_tab = TranscriptionTab::Cpu;
        s.settings.sensevoice_preferred_model =
            Some(vedionotes_core::sensevoice_models::SenseVoiceModelId::Float32);
        s.nav.route = Route::Settings;
    }),
    ("settings-ai-tts-warning", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Ai;
        s.nav.ai_sub_tab = AiSubTab::Llm;
        s.settings.selected_catalog_provider = Some("xiaomi".into());
        s.settings.selected_catalog_model = Some("mimo-v2-tts".into());
        s.nav.route = Route::Settings;
    }),
    ("settings-ai-light", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Light;
        s.nav.settings_tab = SettingsTab::Ai;
        s.nav.ai_sub_tab = AiSubTab::Llm;
        s.nav.route = Route::Settings;
    }),
    ("settings-ai-openrouter", |s| {
        seed_demo_data(s);
        use vedionotes_core::model_services::{
            DiscoveredModel, ModelCapability, ModelSource,
        };
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Ai;
        s.nav.ai_sub_tab = AiSubTab::Llm;
        s.settings.provider_has_cred.insert("openrouter".into());
        s.settings.selected_catalog_provider = Some("openrouter".into());
        s.settings.selected_catalog_model = Some("anthropic/claude-sonnet-4".into());
        s.settings.provider_live_models = vec![
            DiscoveredModel {
                id: "anthropic/claude-sonnet-4".into(),
                display_name: None,
                capability: ModelCapability::Multimodal,
                capability_override: None,
                source: ModelSource::Remote,
                context_length: Some(200_000),
            },
            DiscoveredModel {
                id: "deepseek/deepseek-r1".into(),
                display_name: None,
                capability: ModelCapability::Chat,
                capability_override: None,
                source: ModelSource::Remote,
                context_length: Some(128_000),
            },
            DiscoveredModel {
                id: "openai/gpt-4o-mini".into(),
                display_name: None,
                capability: ModelCapability::Multimodal,
                capability_override: None,
                source: ModelSource::Remote,
                context_length: Some(128_000),
            },
            DiscoveredModel {
                id: "google/gemini-2.5-pro".into(),
                display_name: None,
                capability: ModelCapability::Multimodal,
                capability_override: None,
                source: ModelSource::Remote,
                context_length: Some(1_000_000),
            },
            DiscoveredModel {
                id: "qwen/qwen3-235b".into(),
                display_name: None,
                capability: ModelCapability::Chat,
                capability_override: None,
                source: ModelSource::Remote,
                context_length: Some(128_000),
            },
            DiscoveredModel {
                id: "BAAI/bge-m3".into(),
                display_name: None,
                capability: ModelCapability::Embedding,
                capability_override: None,
                source: ModelSource::Remote,
                context_length: None,
            },
        ];
        s.nav.route = Route::Settings;
    }),
    ("settings-ai-openai-profiles", |s| {
        seed_demo_data(s);
        use vedionotes_core::model_services::ProviderProfileEntry;
        use vedionotes_core::provider_catalog::SummaryProtocolKind;
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Ai;
        s.nav.ai_sub_tab = AiSubTab::Llm;
        s.settings.provider_has_cred.insert("openai".into());
        let st = s.settings.model_service_prefs.settings.entry("openai".into()).or_default();
        st.last_test_ok = Some(true);
        st.last_test_message = Some("连接成功，获取到 14 个可用模型。(182 ms)".into());
        s.settings.model_service_prefs.upsert_profile(ProviderProfileEntry {
            profile_id: "catalog-openai".into(),
            provider_id: "openai".into(),
            display_name: "OpenAI 个人".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            base_url: "https://api.openai.com/v1".into(),
            selected_model: Some("gpt-4o-mini".into()),
            enabled: true,
            last_used_at: None,
            last_test_ok: Some(true),
            last_test_message: Some("连接成功，获取到 14 个可用模型。(182 ms)".into()),
        });
        s.settings.model_service_prefs.upsert_profile(ProviderProfileEntry {
            profile_id: "catalog-openai-team".into(),
            provider_id: "openai".into(),
            display_name: "OpenAI 团队 (Responses)".into(),
            protocol: SummaryProtocolKind::OpenAiResponses,
            base_url: "https://team-proxy.example.com/v1".into(),
            selected_model: Some("gpt-4.1".into()),
            enabled: true,
            last_used_at: None,
            last_test_ok: None,
            last_test_message: None,
        });
        s.settings.selected_catalog_provider = Some("openai".into());
        s.settings.selected_profile_id = Some("catalog-openai-team".into());
        s.settings.connection_status = Some((true, "连接成功，获取到 14 个可用模型。(182 ms)".into()));
        s.settings.selected_catalog_model = Some("gpt-4.1".into());
        s.settings.catalog_base_url_override.replace_text("https://team-proxy.example.com/v1");
        s.nav.route = Route::Settings;
    }),
    ("settings-integrated-cpu-dark", |s| {
        seed_demo_data(s);
        s.settings.cpu_resources_open = true;
        seed_integrated_resources_demo(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Transcription;
        s.nav.transcription_tab = TranscriptionTab::Cpu;
        s.nav.route = Route::Settings;
    }),
    ("settings-integrated-cpu-light", |s| {
        seed_demo_data(s);
        s.settings.cpu_resources_open = true;
        seed_integrated_resources_demo(s);
        s.nav.appearance = ColorScheme::Light;
        s.nav.settings_tab = SettingsTab::Transcription;
        s.nav.transcription_tab = TranscriptionTab::Cpu;
        s.nav.route = Route::Settings;
    }),
    ("settings-integrated-gpu-dark", |s| {
        seed_demo_data(s);
        s.settings.gpu_resources_open = true;
        seed_integrated_resources_demo(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Transcription;
        s.nav.transcription_tab = TranscriptionTab::Gpu;
        s.nav.route = Route::Settings;
    }),
    ("settings-integrated-online-dark", |s| {
        seed_demo_data(s);
        seed_integrated_resources_demo(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Transcription;
        s.nav.transcription_tab = TranscriptionTab::Online;
        s.nav.route = Route::Settings;
    }),
    ("settings-integrated-data-dark", |s| {
        seed_demo_data(s);
        seed_integrated_resources_demo(s);
        s.push_toast("已复制路径到剪贴板", false);
        s.push_toast("已复制路径到剪贴板", false);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.settings_tab = SettingsTab::Data;
        s.nav.route = Route::Settings;
    }),
];

fn seed_integrated_resources_demo(s: &mut AppState) {
    use vedionotes_core::local_resources::{
        ComputeDevice, DiscoveredResourceCandidate, LocalResourceEntry, ResourceFormat,
        ResourceKind, ResourceOrigin, ResourceStatus, TestTranscribeResult,
        TranscriptionEngineKind,
    };
    s.settings.local_resources.resources = vec![
        LocalResourceEntry {
            id: "demo-ggml".into(),
            name: "ggml-large-v3-turbo.bin".into(),
            kind: ResourceKind::WhisperCppModel,
            origin: ResourceOrigin::ExternalFile,
            format: ResourceFormat::Ggml,
            path: "/data/models/whisper/very/deep/nested/archive/ggml-large-v3-turbo.bin".into(),
            version: None,
            size_bytes: Some(1_624_555_275),
            hardware_support: "CPU / CUDA".into(),
            active: true,
            status: ResourceStatus::Valid,
            note: None,
            added_at_epoch_secs: 1_760_000_000,
            last_checked_epoch_secs: 1_760_000_000,
            verified_at_epoch_secs: Some(1_760_000_100),
            last_error: None,
            is_launcher_stub: false,
        },
        LocalResourceEntry {
            id: "demo-ffmpeg".into(),
            name: "ffmpeg.exe".into(),
            kind: ResourceKind::Ffmpeg,
            origin: ResourceOrigin::ExternalEngine,
            format: ResourceFormat::Executable,
            path: r"C:\Users\Administrator\scoop\apps\ffmpeg-full\7.1.1-essentials_build\bin\ffmpeg.exe".into(),
            version: Some("n7.1.1".into()),
            size_bytes: Some(82_400_000),
            hardware_support: "本机 CPU/硬件".into(),
            active: true,
            status: ResourceStatus::Valid,
            note: None,
            added_at_epoch_secs: 1_760_000_000,
            last_checked_epoch_secs: 1_760_000_000,
            verified_at_epoch_secs: Some(1_760_000_100),
            last_error: None,
            is_launcher_stub: false,
        },
        LocalResourceEntry {
            id: "demo-ytdlp-stub".into(),
            name: "yt-dlp.exe".into(),
            kind: ResourceKind::YtDlp,
            origin: ResourceOrigin::ExternalEngine,
            format: ResourceFormat::Executable,
            path: r"C:\Users\Administrator\AppData\Roaming\uv\tools\yt-dlp\Scripts\yt-dlp.exe".into(),
            version: None,
            size_bytes: Some(39_424),
            hardware_support: "本机".into(),
            active: true,
            status: ResourceStatus::Detected,
            note: Some("检测到小型 yt-dlp 启动器".into()),
            added_at_epoch_secs: 1_760_000_000,
            last_checked_epoch_secs: 1_760_000_000,
            verified_at_epoch_secs: None,
            last_error: Some("约 39 KB 启动器尚未验证，请点击「测试可用性」确认是否可运行。".into()),
            is_launcher_stub: true,
        },
        LocalResourceEntry {
            id: "demo-sv-missing".into(),
            name: "sense-voice-int8.onnx".into(),
            kind: ResourceKind::SenseVoiceModel,
            origin: ResourceOrigin::ExternalFile,
            format: ResourceFormat::Onnx,
            path: "/mnt/old-drive/models/archive/sense-voice-int8.onnx".into(),
            version: None,
            size_bytes: Some(239_233_841),
            hardware_support: "CPU".into(),
            active: false,
            status: ResourceStatus::Missing,
            note: None,
            added_at_epoch_secs: 1_760_000_000,
            last_checked_epoch_secs: 1_760_000_000,
            verified_at_epoch_secs: None,
            last_error: None,
            is_launcher_stub: false,
        },
        LocalResourceEntry {
            id: "demo-http".into(),
            name: "本地 Whisper Server".into(),
            kind: ResourceKind::LocalHttpService,
            origin: ResourceOrigin::ExternalHttp,
            format: ResourceFormat::HttpEndpoint,
            path: "http://127.0.0.1:8080/v1".into(),
            version: None,
            size_bytes: None,
            hardware_support: "服务端决定".into(),
            active: true,
            status: ResourceStatus::Unchecked,
            note: None,
            added_at_epoch_secs: 1_760_000_000,
            last_checked_epoch_secs: 1_760_000_000,
            verified_at_epoch_secs: None,
            last_error: None,
            is_launcher_stub: false,
        },
    ];
    s.settings.scanned_candidates = vec![
        DiscoveredResourceCandidate {
            name: "faster-whisper-medium".into(),
            kind: ResourceKind::FasterWhisperModel,
            origin: ResourceOrigin::ExternalFile,
            format: ResourceFormat::CTranslate2,
            path: "/home/user/.cache/huggingface/hub/models--Systran--faster-whisper-medium".into(),
            canonical_key: "/home/user/.cache/huggingface/hub/models--systran--faster-whisper-medium".into(),
            version: None,
            size_bytes: Some(1_528_000_000),
            hardware_support: "CPU / CUDA".into(),
            compatible: true,
            compatibility_note: "检测到 CTranslate2 模型目录（model.bin + config.json）".into(),
            source_label: "Hugging Face 缓存".into(),
            is_launcher_stub: false,
        },
        DiscoveredResourceCandidate {
            name: "python3".into(),
            kind: ResourceKind::FasterWhisperPython,
            origin: ResourceOrigin::ExternalEngine,
            format: ResourceFormat::PythonEnv,
            path: "/home/user/.local/share/uv/python/cpython-3.12.7-linux-x86_64-gnu/bin/python3".into(),
            canonical_key: "/home/user/.local/share/uv/python/cpython-3.12.7-linux-x86_64-gnu/bin/python3".into(),
            version: None,
            size_bytes: Some(18_400_000),
            hardware_support: "uv 托管 Python".into(),
            compatible: true,
            compatibility_note: "uv 托管 Python（需测试可用性验证依赖）".into(),
            source_label: "uv Python".into(),
            is_launcher_stub: false,
        },
    ];
    s.settings.tt_result = Some(TestTranscribeResult {
        ok: true,
        engine: TranscriptionEngineKind::WhisperCpp,
        device: ComputeDevice::Cpu,
        elapsed_ms: 842,
        output_preview: "引擎执行成功（测试音频无语音文本输出）".into(),
        error: None,
    });
}
