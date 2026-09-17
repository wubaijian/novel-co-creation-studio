//! Provider-neutral, stage-scoped guidance. Only our request builder creates
//! this local snapshot; model replies and imported sources cannot supply it.
use super::*;

const BASE: &str = include_str!("prompt.txt");
const METHODS: &str = include_str!("writing_methods.txt");
const VERSION: &str = "0.26.4";

fn stage(scope: &Value) -> Result<(&'static str, &'static str), String> {
    if scope["discussionArea"] == "book" || scope["mode"] == "talk" {
        return Ok(("discussion", "本轮只讨论：回答作者眼前的问题；仅当作者要方案时提供简短候选方案，不生成或修改正文，不因为写作指导主动扩展话题。"));
    }
    match scope["mode"].as_str() {
        Some("new" | "whole") => Ok(("draft", "本轮为初稿或已获准的整稿候选：在既有方向内安排具体行动、变化和收束，直接交付完整正文候选，不增加写前必填表或确认卡。")),
        Some("range" | "auto") => Ok(("local", "本轮只按反馈处理局部：先满足作者指定的变化，不重新设计整章剧情。range仅改选区；auto仅使用唯一原文锚点。未获准的内容必须保持原样。")),
        Some("append") => Ok(("append", "本轮仅向本章末尾续写：承接当前稿未完成的行动，不重复原文、不改开头、不另起下一章。若原章已有自然收束且下一步只能另起一章，说明情况，不硬加悬念。")),
        _ => Err("本轮写作范围无法识别，请重新核对；没有调用模型。".into()),
    }
}

/// Called only for freshly assembled context, BEFORE restoring an original
/// retry's frozen context. Never enrich a saved legacy retry retroactively.
pub(super) fn prepare(context: &mut Value) -> Result<(), String> {
    let (stage, boundary) = stage(&context["editScope"])?;
    context["writingGuide"] = json!({
        "schemaVersion": 1, "version": VERSION, "stage": stage,
        "systemPrompt": format!("{BASE}\n\n{METHODS}\n\n【本轮方法范围】\n{boundary}"),
    });
    Ok(())
}

/// The instructions are frozen locally alongside sources, not duplicated in
/// user data. Requests predating this feature retain the 0.26.3 base contract.
pub(super) fn system(context: &Value) -> Result<&str, String> {
    let Some(guide) = context.get("writingGuide") else { return Ok(BASE); };
    if guide["schemaVersion"] != 1 {
        return Err("这条请求的写作指导版本无法读取，请按最新要求重试；原稿已保留。".into());
    }
    guide["systemPrompt"].as_str()
        .filter(|s| !s.trim().is_empty() && s.chars().count() <= 40000)
        .ok_or_else(|| "这条请求的写作指导快照不完整，请按最新要求重试；没有调用模型。".into())
}

pub(super) fn metadata(context: &Value) -> Value {
    let guide = &context["writingGuide"];
    if guide["schemaVersion"] != 1 { return Value::Null; }
    json!({"schemaVersion":1,"version":guide["version"],"stage":guide["stage"]})
}

pub(super) fn restore_original(context: &mut Value, saved_scope: &Value) {
    if saved_scope["contextSnapshot"].is_object() {
        *context = saved_scope["contextSnapshot"].clone();
    }
}

#[cfg(test)]
mod tests;
