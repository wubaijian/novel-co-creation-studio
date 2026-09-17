use super::*;
use rusqlite::OptionalExtension;

// Subjective advice never enters summary, canon or manuscript storage.
pub fn init(db: &Connection) -> Result<(), String> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS cowrite_writing_advice(
        id TEXT PRIMARY KEY,project_id TEXT NOT NULL,artifact_id TEXT NOT NULL,
        content_snapshot TEXT NOT NULL,basis_json TEXT NOT NULL,status TEXT NOT NULL,
        result_json TEXT NOT NULL DEFAULT '{}',raw_text TEXT NOT NULL DEFAULT '',
        complete INTEGER NOT NULL DEFAULT 0,error TEXT NOT NULL DEFAULT '',
        provider TEXT NOT NULL DEFAULT '',model TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL,updated_at TEXT NOT NULL,
        FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
        CREATE INDEX IF NOT EXISTS cowrite_advice_artifact ON cowrite_writing_advice(project_id,artifact_id);")
        .map_err(|e| e.to_string())
}
fn basis(db: &Connection, project: &str, artifact: &str) -> Result<Value, String> {
    let mut rows = summary::basis(db, project, artifact)?.as_array().cloned().unwrap_or_default();
    let chapter: String = db.query_row("SELECT c.id FROM cowrite_chapters c JOIN cowrite_chapter_drafts d ON d.chapter_id=c.id WHERE c.project_id=?1 AND d.artifact_id=?2", params![project,artifact], |r| r.get(0)).optional().map_err(|e|e.to_string())?.unwrap_or_default();
    let voice = voice::writing_context(db, project, &chapter)?;
    rows.extend(voice::writing_sources(&voice).into_iter().filter(|r| r["kind"] == "active_voice"));
    rows.sort_by_key(|r| r["sourceKey"].as_str().unwrap_or("").to_string());
    Ok(json!(rows))
}
fn preview(db: &Connection, project: &str, artifact: &str) -> Result<Value, String> {
    let (title, content, _) = versions::read_draft(db, project, artifact)?;
    let basis = basis(db, project, artifact)?.to_string();
    let mut stmt = db.prepare("SELECT id,status,result_json,raw_text,complete,error,provider,model,created_at,content_snapshot,basis_json FROM cowrite_writing_advice WHERE project_id=?1 AND artifact_id=?2 ORDER BY rowid DESC").map_err(|e|e.to_string())?;
    let mut cursor = stmt.query(params![project, artifact]).map_err(|e| e.to_string())?;
    let mut advice = Value::Null;
    let mut attempts = Vec::new();
    while let Some(r) = cursor.next().map_err(|e| e.to_string())? {
        let id: String = r.get(0).map_err(|e| e.to_string())?;
        let status: String = r.get(1).map_err(|e| e.to_string())?;
        let stale_text = r.get::<_, String>(9).map_err(|e| e.to_string())? != content;
        let stale_basis = r.get::<_, String>(10).map_err(|e| e.to_string())? != basis;
        if status == "completed" && advice.is_null() {
            let raw: String = r.get(2).map_err(|e| e.to_string())?;
            let result: Value = serde_json::from_str(&raw).map_err(|_| "保存的写作建议无法读取")?;
            advice = json!({"id":id,"result":result,"staleText":stale_text,"staleBasis":stale_basis,"provider":r.get::<_,String>(6).map_err(|e|e.to_string())?,"model":r.get::<_,String>(7).map_err(|e|e.to_string())?});
        }
        if attempts.len() < 8 {
            let raw: String = r.get(3).map_err(|e| e.to_string())?;
            attempts.push(json!({"id":id,"status":status,"rawText":raw,"recoverable":status!="completed" && !raw.trim().is_empty() && r.get::<_,i64>(4).map_err(|e|e.to_string())?==1,"error":r.get::<_,String>(5).map_err(|e|e.to_string())?,"createdAt":r.get::<_,String>(8).map_err(|e|e.to_string())?,"staleText":stale_text,"staleBasis":stale_basis}));
        }
        if attempts.len() == 8 && !advice.is_null() { break; }
    }
    Ok(json!({"artifactId":artifact,"title":title,"content":content,"basis":basis,"advice":advice,"attempts":attempts,
        "coverage":"检查这版完整正文，参考正式设定、目前沿用的讨论要求、生成这稿时的历史要求、最近40条针对这稿或全书的已完成讨论，以及这章当前启用的文风。不发送参考作品原文；不等于看过全部旧对话，也不是跨章、全书或字数检查。未确认讨论仅作语境。"}))
}
fn short(v: &Value, key: &str, max: usize) -> Option<String> {
    v[key].as_str().filter(|s| !s.trim().is_empty() && s.chars().count() <= max).map(str::to_owned)
}
fn exact_quote(text: &str, quote: &str, max: usize) -> Option<String> {
    (!quote.trim().is_empty() && quote.chars().count() <= max && text.contains(quote)).then(|| quote.to_string())
}
fn validate(v: Value, content: &str, basis: &Value) -> Result<Value, String> {
    if v["completed"] != true { return Err("模型没有确认完成这次阅读，原回复已保留，正文未改动。".into()); }
    let rows = v["suggestions"].as_array().ok_or("没有收到可读取的建议列表，原回复已保留；这不代表正文没有问题。")?;
    let mut suggestions: Vec<Value> = Vec::new();
    let mut warnings = Vec::new();
    for row in rows.iter().take(12) {
        let checked = (|| -> Option<Value> {
            let kind = row["kind"].as_str()?;
            if !["clarity", "pacing", "character", "emotion", "expectation", "voice"].contains(&kind) { return None; }
            let title = short(row, "title", 60)?;
            let reason = short(row, "reason", 250)?;
            let suggestion = short(row, "suggestion", 250)?;
            let quotes = row["quotes"].as_array()?;
            if quotes.is_empty() || quotes.len() > 2 { return None; }
            let quotes: Vec<String> = quotes.iter().map(|q| exact_quote(content, q.as_str()?, 300)).collect::<Option<_>>()?;
            let mut checked = json!({"kind":kind,"title":title,"reason":reason,"suggestion":suggestion,"quotes":quotes});
            let key = row["sourceKey"].as_str().unwrap_or("");
            let source_quote = row["sourceQuote"].as_str().unwrap_or("");
            if !key.is_empty() || !source_quote.is_empty() || kind == "voice" {
                let source = basis.as_array()?.iter().find(|s| s["sourceKey"] == key)?;
                if kind == "voice" && source["kind"] != "active_voice" { return None; }
                let q = exact_quote(source["content"].as_str().unwrap_or(""), source_quote, 600)
                    .or_else(|| exact_quote(source["evidence"].as_str().unwrap_or(""), source_quote, 600))?;
                checked["source"] = json!({"key":key,"title":source["title"],"authority":source["authority"],"quote":q});
            }
            Some(checked)
        })();
        if let Some(mut item) = checked {
            if suggestions.iter().any(|s| s["quotes"] == item["quotes"] && s["title"] == item["title"]) { continue; }
            item["id"] = json!(format!("suggestion-{}", suggestions.len() + 1));
            suggestions.push(item);
            if suggestions.len() == 3 { break; }
        } else { warnings.push("一条建议的文字或原文依据无法核对，已略去；其他可用建议保留。".to_string()); }
    }
    if !rows.is_empty() && suggestions.is_empty() { return Err("收到的建议都缺少可核对的依据，不能当作‘没有问题’。原回复已保留，正文未改动。".into()); }
    if rows.len() > 3 { warnings.push("本次只展示最多三条可核对的建议，不要求全部修改。".into()); }
    warnings.sort(); warnings.dedup();
    Ok(json!({"schemaVersion":1,"suggestions":suggestions,"warnings":warnings}))
}
fn start(db: &Connection, project: &str, artifact: &str, id: &str, content: &str, basis: &str) -> Result<Option<Value>, String> {
    let p = preview(db, project, artifact)?;
    if p["content"] != content || p["basis"] != basis { return Err("正文、作者要求或文风已经变化，请重新载入后再看建议；不会分析过期内容。".into()); }
    let row: Option<(String,String,String,String,String,String)> = db.query_row("SELECT project_id,artifact_id,content_snapshot,basis_json,status,result_json FROM cowrite_writing_advice WHERE id=?1", [id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).optional().map_err(|e|e.to_string())?;
    if let Some((p,a,c,b,status,raw)) = row {
        if p != project || a != artifact || c != content || b != basis { return Err("这次请求不属于当前这版稿件。".into()); }
        if status == "completed" { return Ok(Some(serde_json::from_str(&raw).map_err(|_| "保存的建议无法读取")?)); }
        return Err("上次尝试已保留，请先重新载入，查看已有回复；不会自动重复调用模型。".into());
    }
    let now = chrono::Utc::now().to_rfc3339();
    db.execute("INSERT INTO cowrite_writing_advice(id,project_id,artifact_id,content_snapshot,basis_json,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,'running',?6,?6)", params![id,project,artifact,content,basis,now]).map_err(|e|e.to_string())?;
    Ok(None)
}
fn finish(db: &Connection, id: &str, result: &Value) -> Result<(), String> {
    let n = db.execute("UPDATE cowrite_writing_advice SET status='completed',result_json=?2,error='',updated_at=?3 WHERE id=?1 AND status='running'", params![id,result.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
    if n != 1 { return Err("建议状态已变化，请重新载入；正文未改动。".into()); } Ok(())
}
fn receive(db: &Connection, id: &str, data: &Value, provider: &str, model: &str, content: &str, basis: &Value) -> Result<Value, String> {
    db.execute("UPDATE cowrite_writing_advice SET raw_text=?2,provider=?3,model=?4 WHERE id=?1 AND status='running'", params![id,replies::visible_text(data),provider,model]).map_err(|e|e.to_string())?;
    let text = response_text(data)?;
    db.execute("UPDATE cowrite_writing_advice SET complete=1 WHERE id=?1 AND status='running'", [id]).map_err(|e|e.to_string())?;
    let checked = validate(replies::parse(&text)?, content, basis)?;
    finish(db, id, &checked)?; Ok(checked)
}
fn recover(db: &Connection, project: &str, artifact: &str, old_id: &str, new_id: &str) -> Result<Value, String> {
    versions::read_draft(db, project, artifact)?;
    let (content,basis,raw,provider,model,complete,status): (String,String,String,String,String,i64,String) = db.query_row("SELECT content_snapshot,basis_json,raw_text,provider,model,complete,status FROM cowrite_writing_advice WHERE id=?1 AND project_id=?2 AND artifact_id=?3", params![old_id,project,artifact], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?))).map_err(|_| "找不到当前稿件的原回复")?;
    if complete != 1 || status == "completed" { return Err("这份回复不需要恢复，或尚不能确认完整；请重新载入查看。".into()); }
    let existing: Option<String> = db.query_row("SELECT result_json FROM cowrite_writing_advice WHERE project_id=?1 AND artifact_id=?2 AND status='completed' AND json_extract(result_json,'$.recoveredFrom')=?3 ORDER BY rowid DESC LIMIT 1", params![project,artifact,old_id], |r| r.get(0)).optional().map_err(|e|e.to_string())?;
    if let Some(raw) = existing { return serde_json::from_str(&raw).map_err(|_| "恢复结果无法读取".into()); }
    let mut result = validate(replies::parse(&raw)?, &content, &serde_json::from_str(&basis).map_err(|_| "原对照资料无法读取")?)?;
    result["recoveredFrom"] = json!(old_id);
    let now = chrono::Utc::now().to_rfc3339();
    db.execute("INSERT INTO cowrite_writing_advice(id,project_id,artifact_id,content_snapshot,basis_json,status,result_json,raw_text,complete,provider,model,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,'completed',?6,?7,1,?8,?9,?10,?10)", params![new_id,project,artifact,content,basis,result.to_string(),raw,provider,model,now]).map_err(|e|e.to_string())?;
    Ok(result)
}
fn discussion(db: &Connection, project: &str, artifact: &str, advice_id: &str, item_id: &str) -> Result<String, String> {
    let p = preview(db, project, artifact)?;
    let a = &p["advice"];
    if a["id"] != advice_id || a["staleText"] != false || a["staleBasis"] != false { return Err("正文、资料或建议已经变化，请重新载入；旧建议不会带入当前讨论。".into()); }
    let current: String = db.query_row("SELECT current_id FROM cowrite_state WHERE project_id=?1", [project], |r| r.get(0)).map_err(|_| "请先回到当前正文")?;
    if current != artifact { return Err("当前已切换到另一版正文，请回到要讨论的稿件。".into()); }
    let item = a["result"]["suggestions"].as_array().and_then(|rows| rows.iter().find(|s| s["id"] == item_id)).ok_or("找不到这条建议，请重新载入")?;
    let quotes = item["quotes"].as_array().ok_or("这条建议的引文无法读取")?.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n");
    let source = if item["source"].is_object() { format!("\n对照资料：{}\n引文：{}",item["source"]["title"].as_str().unwrap_or("资料"),item["source"]["quote"].as_str().unwrap_or("")) } else { String::new() };
    Ok(format!("先讨论，不修改正文。请核对《{}》这版的以下AI写作建议是否有道理。我还没有采纳它，也没有确认新设定。\n建议：{}\n正文引文：{}\n可能的阅读影响：{}\n可选调整思路：{}{}\n请先说明它是否误读，以及保留原样和调整各有什么影响，由我再决定。不直接改稿，不把建议当成我已确认的写作要求。",p["title"].as_str().unwrap_or("本章"),item["title"].as_str().unwrap_or(""),quotes,item["reason"].as_str().unwrap_or(""),item["suggestion"].as_str().unwrap_or(""),source))
}
#[tauri::command]
pub fn load_writing_advice(app: AppHandle, project_id: String, artifact_id: String) -> Result<Value, String> { preview(&database(&app)?, &project_id, &artifact_id) }
#[tauri::command]
pub fn discuss_writing_advice(app: AppHandle, project_id: String, artifact_id: String, advice_id: String, item_id: String) -> Result<String, String> { discussion(&database(&app)?, &project_id, &artifact_id, &advice_id, &item_id) }
#[tauri::command]
pub fn recover_writing_advice(app: AppHandle, project_id: String, artifact_id: String, advice_id: String, request_id: String) -> Result<Value, String> {
    if Uuid::parse_str(&request_id).is_err() { return Err("恢复请求标识无效".into()); }
    let _guard = RequestGuard::acquire(&project_id)?;
    recover(&database(&app)?, &project_id, &artifact_id, &advice_id, &request_id)
}
#[tauri::command]
pub async fn generate_writing_advice(app: AppHandle, project_id: String, artifact_id: String, request_id: String, expected_content: String, expected_basis: String) -> Result<Value, String> {
    if Uuid::parse_str(&request_id).is_err() { return Err("建议请求标识无效".into()); }
    let _guard = RequestGuard::acquire(&project_id)?;
    if expected_content.trim().is_empty() { return Err("先有正文，再看看哪里可以更好。".into()); }
    if expected_content.chars().count() + expected_basis.chars().count() > 150000 { return Err("正文和对照资料超过15万字，暂不能完整检查；没有截取部分冒充全章。".into()); }
    let db = database(&app)?;
    if let Some(r) = start(&db,&project_id,&artifact_id,&request_id,&expected_content,&expected_basis)? { return Ok(r); }
    drop(db);
    let result = async {
        let provider = { let db = database(&app)?; selected_task_provider(&app,&db,"drafting")?.ok_or("请先配置写作模型；正文保持不变")? };
        let key = credential(&provider.id)?.get_password().map_err(|_| "无法读取模型密钥，请检查模型设置")?;
        let basis: Value = serde_json::from_str(&expected_basis).map_err(|_| "建议依据无法读取")?;
        let data = provider_response(&provider,&key,include_str!("advice_prompt.txt"),&json!({"draft":{"id":artifact_id,"content":expected_content},"basis":basis})).await?;
        receive(&database(&app)?,&request_id,&data,&provider.label,&provider.model,&expected_content,&basis)
    }.await;
    if let Err(error) = &result { database(&app)?.execute("UPDATE cowrite_writing_advice SET status='failed',error=?2,updated_at=?3 WHERE id=?1 AND status='running'",params![request_id,error,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?; }
    result
}

#[cfg(test)] mod tests;
