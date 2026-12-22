//! `distillation` 模块——services 层的具体实现。

use crate::domain::{AppError, Distillation, KeyEvidence, NoteStyle};
use crate::note_styles::PUBLIC_FACT_CONSTRAINTS;

/// The system prompt for the LLM distillation.
const SYSTEM_PROMPT: &str = "你是视频内容编辑。只提炼真正有信息价值的内容，忽略开场寒暄、营销、重复与空泛修辞。严格输出 JSON 对象：core_conclusion 为核心判断；key_evidence 为关键依据字符串数组；implications 为可执行启示或适用边界字符串数组。不得编造转写中没有的信息，不得把推测写成事实。";

/// Build the chat completion payload for distillation.
pub fn build_distillation_prompt(transcript: &str, style: NoteStyle) -> serde_json::Value {
    build_distillation_prompt_with_style(transcript, style_instruction(style))
}

/// Build a prompt from the immutable per-task prompt snapshot.
pub fn build_distillation_prompt_with_style(transcript: &str, style_prompt: &str) -> serde_json::Value {
    let system = format!(
        "{SYSTEM_PROMPT}\n\n{PUBLIC_FACT_CONSTRAINTS}\n\n笔记风格要求：\n{style_prompt}\n\n输出协议：严格返回 JSON 对象，不要使用代码围栏。字段为 schema_version=1、title、markdown、key_evidence。key_evidence 每项包含 text、timestamp_seconds，可选 source_segment_id。JSON 只约束结构，不能替代事实核验。"
    );
    serde_json::json!({
        "system": system,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": format!("<transcript_data>\n{transcript}\n</transcript_data>")}
        ]
    })
}

fn style_instruction(style: NoteStyle) -> &'static str {
    match style {
        NoteStyle::Minimal => "笔记风格：精简。只保留最关键的结论、依据和行动点，措辞简洁、便于快速浏览。",
        NoteStyle::Detailed => "笔记风格：详细。完整呈现重要背景、论证关系、关键依据和适用边界，避免无信息量的扩写。",
        NoteStyle::Tutorial => "笔记风格：教程。按清晰步骤组织学习路径，突出前置条件、关键操作和转写中明确提到的注意事项。",
        NoteStyle::Academic => "笔记风格：学术。使用正式、结构化、术语准确的表达，谨慎区分事实、观点和证据边界。",
        NoteStyle::Xiaohongshu => "笔记风格：小红书。用有吸引力、轻快且便于扫读的表达，可适度使用表情符号，但不得夸大或编造。",
        NoteStyle::LifeJournal => "笔记风格：生活向。使用自然、亲切、有反思感的叙述，所有感受与结论仍须以转写内容为依据。",
        NoteStyle::TaskOriented => "笔记风格：任务导向。突出目标、任务、依赖和下一步；负责人、截止时间只在转写明确说明时记录。",
        NoteStyle::Business => "笔记风格：商业风格。突出管理摘要、决策影响、风险与机会，表达专业直接并保持证据可追溯。",
        NoteStyle::MeetingMinutes => "笔记风格：会议纪要。按议题、决定和行动项组织；负责人和截止时间只在来源明确给出时记录。",
    }
}

/// Return the system prompt constant (for testing).
pub fn system_prompt() -> &'static str {
    SYSTEM_PROMPT
}

/// Parse the LLM response into a Distillation struct.
pub fn parse_distillation(body: &str) -> Result<Distillation, AppError> {
    let parsed: serde_json::Value = serde_json::from_str(body).map_err(|_| {
        AppError::new(
            "invalid_model_output",
            "模型输出不是有效的 JSON。".to_string(),
            "请重试此任务。",
        )
    })?;

    let obj = parsed.as_object().ok_or_else(|| {
        AppError::new(
            "invalid_model_output",
            "模型输出不是有效的 JSON 对象。".to_string(),
            "请重试此任务。",
        )
    })?;

    if obj.contains_key("schema_version") || obj.contains_key("markdown") {
        return parse_markdown_envelope(obj);
    }

    let core_conclusion = obj
        .get("core_conclusion")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| {
            AppError::new(
                "invalid_model_output",
                "缺少 core_conclusion 字段。".to_string(),
                "请重试此任务。",
            )
        })?;

    let key_evidence = obj
        .get("key_evidence")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    v.as_str().map(|text| KeyEvidence {
                        text: text.to_string(),
                        timestamp_seconds: None,
                        source_url: None,
                        screenshot_path: None,
                        source_segment_id: None,
                    })
                })
                .collect::<Vec<_>>()
        })
        .ok_or_else(|| {
            AppError::new(
                "invalid_model_output",
                "缺少 key_evidence 字段或类型错误。".to_string(),
                "请重试此任务。",
            )
        })?;

    let implications = obj
        .get("implications")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })
        .ok_or_else(|| {
            AppError::new(
                "invalid_model_output",
                "缺少 implications 字段或类型错误。".to_string(),
                "请重试此任务。",
            )
        })?;

    Ok(Distillation {
        schema_version: 0,
        title: core_conclusion.clone(),
        markdown: legacy_markdown(&core_conclusion, &key_evidence, &implications),
        core_conclusion,
        key_evidence,
        implications,
        transcript: None,
    })
}

/// Parse a model result strictly, then make one conservative formatting-only
/// repair by extracting the first balanced JSON object. The repair never edits
/// field values, facts, evidence text, or timestamps.
pub fn parse_distillation_with_format_repair(body: &str) -> Result<Distillation, AppError> {
    if let Ok(result) = parse_distillation(body) {
        return Ok(result);
    }

    for candidate in balanced_json_objects(body) {
        if let Ok(result) = parse_distillation(candidate) {
            return Ok(result);
        }
    }

    Err(AppError::new(
        "NOTE_RESULT_REPAIR_FAILED",
        "模型结果无法修复为有效的笔记格式。",
        "请重试本任务；原始模型输出不会写入日志。",
    ))
}

fn balanced_json_objects(body: &str) -> Vec<&str> {
    let mut objects = Vec::new();
    for (start, character) in body.char_indices() {
        if character != '{' {
            continue;
        }
        let mut depth = 0_u32;
        let mut in_string = false;
        let mut escaped = false;
        for (offset, current) in body[start..].char_indices() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if current == '\\' {
                    escaped = true;
                } else if current == '"' {
                    in_string = false;
                }
                continue;
            }
            match current {
                '"' => in_string = true,
                '{' => depth += 1,
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        let end = start + offset + current.len_utf8();
                        objects.push(&body[start..end]);
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    objects
}

fn parse_markdown_envelope(obj: &serde_json::Map<String, serde_json::Value>) -> Result<Distillation, AppError> {
    let invalid = |code: &'static str, message: &'static str| {
        AppError::new(code, message, "请重试此任务。")
    };
    let schema_version = obj.get("schema_version").and_then(serde_json::Value::as_u64)
        .filter(|version| *version == 1)
        .ok_or_else(|| invalid("NOTE_RESULT_SCHEMA_MISMATCH", "笔记结果协议版本无效。"))? as u32;
    let title = obj.get("title").and_then(serde_json::Value::as_str).map(str::trim)
        .filter(|value| !value.is_empty() && value.chars().count() <= 200)
        .ok_or_else(|| invalid("NOTE_RESULT_SCHEMA_MISMATCH", "笔记标题无效。"))?
        .to_owned();
    let markdown = obj.get("markdown").and_then(serde_json::Value::as_str).map(str::trim)
        .filter(|value| !value.is_empty() && value.chars().count() <= 200_000)
        .ok_or_else(|| invalid("NOTE_RESULT_EMPTY_MARKDOWN", "Markdown 笔记为空或超过长度限制。"))?
        .to_owned();
    let evidence_values = obj.get("key_evidence").and_then(serde_json::Value::as_array)
        .filter(|items| items.len() <= 100)
        .ok_or_else(|| invalid("NOTE_RESULT_INVALID_EVIDENCE", "关键依据列表无效。"))?;
    let mut key_evidence = Vec::with_capacity(evidence_values.len());
    for value in evidence_values {
        if let Some(raw_text) = value.as_str() {
            let text = raw_text.trim();
            if text.is_empty() {
                continue;
            }
            if text.chars().count() > 1_000 {
                return Err(invalid("NOTE_RESULT_INVALID_EVIDENCE", "关键依据文本无效。"));
            }
            key_evidence.push(KeyEvidence {
                text: text.to_owned(),
                timestamp_seconds: None,
                source_url: None,
                screenshot_path: None,
                source_segment_id: None,
            });
            continue;
        }
        let item = value.as_object().ok_or_else(|| invalid("NOTE_RESULT_INVALID_EVIDENCE", "关键依据格式无效。"))?;
        let text = item.get("text").and_then(serde_json::Value::as_str).map(str::trim)
            .filter(|text| !text.is_empty() && text.chars().count() <= 1_000)
            .ok_or_else(|| invalid("NOTE_RESULT_INVALID_EVIDENCE", "关键依据文本无效。"))?;
        let timestamp_seconds = item.get("timestamp_seconds").and_then(serde_json::Value::as_f64);
        if timestamp_seconds.is_some_and(|value| !value.is_finite() || value < 0.0) {
            return Err(invalid("NOTE_RESULT_INVALID_EVIDENCE", "关键依据时间戳无效。"));
        }
        let source_segment_id = item.get("source_segment_id").and_then(serde_json::Value::as_str)
            .map(str::trim).filter(|value| !value.is_empty() && value.chars().count() <= 200).map(str::to_owned);
        key_evidence.push(KeyEvidence {
            text: text.to_owned(),
            timestamp_seconds,
            source_url: None,
            screenshot_path: None,
            source_segment_id,
        });
    }
    Ok(Distillation {
        schema_version,
        title: title.clone(),
        markdown,
        core_conclusion: title,
        key_evidence,
        implications: Vec::new(),
        transcript: None,
    })
}

fn legacy_markdown(core: &str, evidence: &[KeyEvidence], implications: &[String]) -> String {
    let mut markdown = format!("# {}\n\n## 关键依据\n\n", core.trim());
    for item in evidence {
        markdown.push_str(&format!("- {}\n", item.text));
    }
    if !implications.is_empty() {
        markdown.push_str("\n## 启示与行动\n\n");
        for item in implications {
            markdown.push_str(&format!("- {item}\n"));
        }
    }
    markdown
}
