use super::*;
use rusqlite::OptionalExtension;
use std::collections::BTreeSet;

const RECENT_FULL: usize = 2;
pub(super) const OPTIONAL_BUDGET: usize = 24000;
pub(super) const REQUEST_LIMIT: usize = 150000;

fn fact(value: &Value, content: &str) -> Option<Value> {
    let text = value["text"].as_str()?;
    let quote = value["quote"].as_str()?;
    if text.trim().is_empty() || text.chars().count() > 250 || quote.trim().is_empty()
        || quote.chars().count() > 300 || !content.contains(quote) { return None; }
    Some(json!({"text":text,"quote":quote}))
}

// Only factual fields tied to the exact adopted text are reusable. Alignment with
// old settings is deliberately NOT carried forward as a current verdict.
fn summary(db: &Connection, project: &str, chapter: &Value) -> Result<Option<Value>, String> {
    let row: Option<(String,String,String)> = db.query_row(
        "SELECT id,content_snapshot,result_json FROM cowrite_chapter_summaries WHERE project_id=?1 AND artifact_id=?2 AND status='completed' ORDER BY rowid DESC LIMIT 1",
        params![project, chapter["artifactId"].as_str().unwrap_or("")],
        |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|e|e.to_string())?;
    let Some((id, snapshot, raw)) = row else { return Ok(None); };
    let content = chapter["content"].as_str().unwrap_or("");
    if snapshot != content { return Ok(None); }
    let Ok(result) = serde_json::from_str::<Value>(&raw) else { return Ok(None); };
    if result["schemaVersion"] != 2 { return Ok(None); }
    let Some(overview) = result["overview"].as_str().filter(|s| !s.trim().is_empty() && s.chars().count() <= 500) else { return Ok(None); };
    let Some(events) = result["events"].as_array().filter(|a| !a.is_empty() && a.len() <= 4) else { return Ok(None); };
    let Some(events) = events.iter().map(|e|fact(e,content)).collect::<Option<Vec<_>>>() else { return Ok(None); };
    let (Some(goal),Some(change)) = (fact(&result["goal"],content),fact(&result["change"],content)) else { return Ok(None); };
    let mysteries: Vec<_> = result["mysteries"].as_array().into_iter().flatten().take(3).filter_map(|e|fact(e,content)).collect();
    Ok(Some(json!({"summaryId":id,"overview":overview,"events":events,"goal":goal,"change":change,"mysteries":mysteries,
        "authority":"AI对该采用稿的压缩概括，非正式设定；引用匹配不代表概括无误，未提及不代表未发生。旧跑偏判断不沿用。"})))
}

fn terms(input: &str) -> BTreeSet<String> {
    input.split(|c:char|!c.is_alphanumeric()).flat_map(|part| {
        let chars:Vec<_> = part.chars().collect();
        chars.windows(2).map(|w|w.iter().collect::<String>()).collect::<Vec<_>>()
    }).take(2000).collect()
}

pub(super) fn relevance(input: &str, content: &str) -> usize {
    terms(input).iter().filter(|t|content.contains(t.as_str())).count()
}

// Exact contiguous excerpts, never stitched sentences. Always include the end
// of a compressed chapter; lexical matches supplement it, not a complete search.
fn excerpts(content: &str, query: &str) -> Vec<Value> {
    let chars:Vec<_> = content.chars().collect();
    let keys=terms(query);
    let chunks:Vec<_> = chars.chunks(400).enumerate().map(|(i,c)|(i,c.iter().collect::<String>())).collect();
    let mut ranked:Vec<_> = chunks.iter().map(|(i,s)|(*i,keys.iter().filter(|k|s.contains(k.as_str())).count())).filter(|(_,score)|*score>0).collect();
    ranked.sort_by_key(|(i,score)|(std::cmp::Reverse(*score),*i));
    let tail=chars.len().saturating_sub(400);
    let mut ranges=vec![(tail,chars.len(),"章末原文")];
    for (i,_) in ranked.into_iter().take(2) {
        let start=i*400;let end=(start+400).min(chars.len());
        if end>tail {continue;}
        ranges.push((start,end,"按本次想法或当前稿末尾关键词找回的原文"));
    }
    ranges.sort_by_key(|r|r.0);
    ranges.into_iter().filter(|(a,b,_)|a<b).map(|(a,b,reason)|json!({"startCharacter":a,"endCharacter":b,"content":chars[a..b].iter().collect::<String>(),"reason":reason})).collect()
}

pub(super) fn pack(db: &Connection, project: &str, chapter: &Value, query: &str) -> Result<(Value,Value),String> {
    let originals=chapter["precedingChapters"].as_array().cloned().unwrap_or_default();
    let mut packed=Vec::new();let mut rows=Vec::new();
    for (i,c) in originals.iter().enumerate() {
        let full_size=c.to_string().chars().count();
        let recent=i+RECENT_FULL>=originals.len();
        let mut sent=c.clone();let mut mode="full";
        let mut reason=if recent {"最近两章保留全文"} else {"缺少与采用稿一致且有足够原文依据的总结，保留全文"};
        if !recent {
            if let Some(summary)=summary(db,project,c)? {
                let mut compact=c.clone();compact.as_object_mut().unwrap().remove("content");
                compact["summary"]=summary;
                compact["excerpts"]=json!(excerpts(c["content"].as_str().unwrap_or(""),query));
                compact["readingMode"]=json!("summary_and_excerpts");
                if compact.to_string().chars().count()<full_size {
                    sent=compact;mode="summary";reason="采用稿对应的AI总结＋章末原文＋关键词相关片段；不是全文";
                } else {reason="全文比总结和片段更短，保留全文";}
            }
        }
        if mode=="full" {sent["readingMode"]=json!("full");}
        rows.push(json!({"number":c["number"],"title":c["title"],"artifactId":c["artifactId"],"chapterId":c["chapterId"],"mode":mode,"reason":reason,
            "originalCharacters":full_size,"sentCharacters":sent.to_string().chars().count(),"canPrepareSummary":!recent&&mode=="full",
            "summaryId":sent["summary"]["summaryId"],"excerptCount":sent["excerpts"].as_array().map_or(0,Vec::len)}));
        packed.push(sent);
    }
    let mut chapter=chapter.clone();if chapter.is_object(){chapter["precedingChapters"]=json!(packed);}
    let report=json!({"chapters":rows,"originalCharacters":json!(originals).to_string().chars().count(),"sentCharacters":json!(packed).to_string().chars().count(),
        "policy":"只承接前面各章明确采用的版本；最近两章全文，较早章节优先用同版总结和原文片段。缺少可靠总结保留全文。不自动生成总结，不调用额外模型。",
        "limitation":"压缩可能遗漏细节，关键词找回不等于完整检索。没有提到不代表不存在；人物、物品或伏笔拿不准时须核对原文，不能编造或要求提前解释后续剧情。"});
    Ok((chapter,report))
}

pub(super) fn prepare(db: &Connection, project: &str, context: &mut Value) -> Result<(),String> {
    let query=retrieval_query(context["latestAuthorRequest"].as_str().unwrap_or(""),&context["editScope"],context["currentDraft"]["content"].as_str().unwrap_or(""));
    let (chapter,report)=pack(db,project,&context["editScope"]["chapter"],&query)?;
    context["editScope"]["chapter"]=chapter;context["longMemory"]=report;
    context["memorySchemaVersion"]=json!(1);
    Ok(())
}

pub(super) fn retrieval_query(input:&str,scope:&Value,content:&str)->String{
    let tail:String=content.chars().rev().take(1200).collect::<Vec<_>>().into_iter().rev().collect();
    let feedback=scope["revisionFeedback"].as_array().into_iter().flatten().filter_map(|f|f["input"].as_str()).collect::<Vec<_>>().join("\n");
    format!("{input}\n{feedback}\n{tail}")
}

// A later adopted chapter must not leak its events into an earlier chapter's
// rewrite through the separate prose-record catalogue.
pub(super) fn narrow_prose_sources(rows:&mut Vec<Value>,chapter:&Value,base:&str){
    if !chapter.is_object(){return;}
    let allowed:BTreeSet<_>=chapter["precedingChapters"].as_array().into_iter().flatten().filter_map(|c|c["artifactId"].as_str()).chain(std::iter::once(base)).filter(|s|!s.is_empty()).collect();
    for row in rows.iter_mut().filter(|r|r["kind"]=="prose_record") {
        let facts:Vec<_>=row["facts"].as_array().into_iter().flatten().filter(|f|f["artifactId"].as_str().is_some_and(|a|allowed.contains(a))).cloned().collect();
        let mut content=String::new();
        for f in &facts {let line=format!("{}：{}（来源《{}》；{}）\n",f["field"].as_str().unwrap_or(""),f["value"].as_str().unwrap_or(""),f["sourceTitle"].as_str().unwrap_or(""),if f["decision"]=="confirmed"{"作者核对"}else{"AI提取，未逐条核对"});if !content.contains(&line){content.push_str(&line);}}
        row["content"]=json!(content);row["facts"]=json!(facts);
    }
    rows.retain(|r|r["kind"]!="prose_record"||r["facts"].as_array().is_some_and(|a|!a.is_empty()));
}

// These duplicate snapshots are kept locally for stale-result protection, but
// not sent twice as if they were independent creative instructions. Legacy
// requests keep their exact payload when retried.
pub(super) fn model_payload(snapshot: &Value) -> Value {
    let mut result=snapshot.clone();
    if let Some(guide)=result.get_mut("writingGuide").and_then(Value::as_object_mut){guide.remove("systemPrompt");}
    if result["memorySchemaVersion"]==1 {
        if let Some(o)=result.as_object_mut(){o.remove("formalBasis");o.remove("voiceBasis");o.remove("sourceReadBasis");}
        if let Some(o)=result.get_mut("editScope").and_then(|v|v.get_mut("revisionConfirmation")).and_then(Value::as_object_mut){o.remove("baseContent");}
        for source in result.get_mut("sources").and_then(Value::as_array_mut).into_iter().flatten(){
            for fact in source.get_mut("facts").and_then(Value::as_array_mut).into_iter().flatten(){if let Some(o)=fact.as_object_mut(){o.remove("basis");o.remove("extractedValue");}}
        }
        for fact in result.get_mut("currentProseRecords").and_then(Value::as_array_mut).into_iter().flatten(){if let Some(o)=fact.as_object_mut(){o.remove("basis");o.remove("extractedValue");}}
    }
    result
}

pub(super) fn check_size(context:&Value)->Result<(),String>{
    if model_payload(context).to_string().chars().count()<=REQUEST_LIMIT {return Ok(());}
    let missing:Vec<_>=context["longMemory"]["chapters"].as_array().into_iter().flatten().filter(|c|c["canPrepareSummary"]==true).filter_map(|c|c["number"].as_i64()).collect();
    let hint=if missing.is_empty(){"请缩小本次处理范围，或检查过长的正式设定、文风参考和当前稿。".to_string()}else{format!("可先打开“前文记忆”，为第{}章查看或生成采用稿总结，再按最新要求重试。",missing.iter().take(12).map(ToString::to_string).collect::<Vec<_>>().join("、"))};
    Err(format!("本次发送材料仍超过15万字符（不是模型token额度）。{}输入与原稿已保留，没有截断正文或正式设定，也没有调用模型。",hint))
}

#[tauri::command]
pub fn preview_cowrite_long_memory(app:AppHandle,project_id:String,input:String)->Result<Value,String>{
    if input.chars().count()>20000{return Err("这次想法太长，请分段查看".into());}
    let db=database(&app)?;let chapter=chapters::context(&db,&project_id)?;
    let base:Option<String>=db.query_row("SELECT a.content FROM cowrite_state s JOIN artifacts a ON a.id=s.current_id AND a.project_id=s.project_id WHERE s.project_id=?1",[&project_id],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
    let tail:String=base.unwrap_or_default().chars().rev().take(1200).collect::<Vec<_>>().into_iter().rev().collect();
    let (_,mut report)=pack(&db,&project_id,&chapter,&format!("{input}\n{tail}"))?;
    report["currentChapter"]=chapter["number"].clone();
    report["previewNotice"]=json!("按当前输入和稿末预览，仅统计前文章节，不是整次请求或模型token用量。发送时会重新核对版本；改稿勾选意见也会参与找回。查看不调用模型。第一章或独立片段没有前文。" );
    Ok(report)
}

#[cfg(test)] mod tests;
