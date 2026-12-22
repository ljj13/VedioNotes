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
    if let Ok(catalog) = vedionotes_core::commands::get_summary_provider_catalog() {
        if let Some(first) = catalog.first() {
            s.settings.selected_catalog_provider = Some(first.id.clone());
            s.settings.selected_catalog_model = first.models.first().map(|m| m.id.clone());
        }
        s.settings.catalog = catalog;
    }
    if let Some(p) = &mut s.settings.preferences {
        p.transcription_mode = TranscriptionMode::SensevoiceCpu;
    }
}

pub static SCENES: &[(&str, fn(&mut AppState))] = &[
    ("default", |s| {
        seed_demo_data(s);
        s.nav.appearance = ColorScheme::Dark;
        s.nav.route = Route::Home;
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
];
