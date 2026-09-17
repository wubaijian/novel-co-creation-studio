use super::*;
mod editing;
pub mod context;
pub mod voice;
pub mod history;
pub mod versions;
pub mod memory;
pub mod chapters;
pub mod naming;
pub mod length;
pub mod revision;
pub mod replies;
pub mod recovery;
pub mod summary;
pub mod advice;
pub mod stage;
pub mod prose;
pub mod long_memory;
pub mod brainstorm;
pub mod conflicts;
mod intent;
mod retry;
mod writing;
#[cfg(test)]
mod workflow_tests;

pub fn init(db: &Connection) -> Result<(), String> {
    conflicts::init(db)?;
    versions::init(db)?;memory::init(db)?;chapters::init(db)?;history::init(db)?;voice::init(db)?;naming::init(db)?;length::init(db)?;replies::init(db)?;summary::init(db)?;advice::init(db)?;stage::init(db)?;prose::init(db)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS cowrite_state(project_id TEXT PRIMARY KEY,current_id TEXT NOT NULL DEFAULT '',revision INTEGER NOT NULL DEFAULT 0,focus_id TEXT NOT NULL DEFAULT '',updated_at TEXT NOT NULL,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
        CREATE TABLE IF NOT EXISTS cowrite_turns(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,input TEXT NOT NULL,status TEXT NOT NULL,response_json TEXT NOT NULL DEFAULT '{}',error TEXT NOT NULL DEFAULT '',base_revision INTEGER NOT NULL,created_at TEXT NOT NULL,updated_at TEXT NOT NULL,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
        CREATE INDEX IF NOT EXISTS cowrite_turns_project_idx ON cowrite_turns(project_id,created_at);")
        .map_err(|e| e.to_string())
}

static RUNNING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
pub(crate) struct RequestGuard(String);
impl RequestGuard {
    pub(crate) fn acquire(project: &str) -> Result<Self,String> {
        let mut active=RUNNING.lock().map_err(|_|"暂时无法读取请求状态")?;
        if active.iter().any(|p|p==project){return Err("这个故事正在生成，请等待这次完成".into());}
        active.push(project.into());Ok(Self(project.into()))
    }
}
impl Drop for RequestGuard {fn drop(&mut self){if let Ok(mut active)=RUNNING.lock(){active.retain(|p|p!=&self.0);}}}

fn ensure_state(db:&Connection,project:&str)->Result<(),String>{
    let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",[project],|r|r.get(0)).map_err(|e|e.to_string())?;
    if !exists {return Err("这个故事不存在".into());}
    db.execute("INSERT OR IGNORE INTO cowrite_state(project_id,current_id,updated_at) VALUES(?1,COALESCE((SELECT id FROM artifacts WHERE project_id=?1 AND kind='chapter' AND status NOT IN ('trashed','rejected','deprecated') ORDER BY updated_at DESC LIMIT 1),''),?2)",params![project,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
    Ok(())
}

fn sources(db:&Connection,project:&str)->Result<Vec<Value>,String>{context::catalogue(db,project)}
fn selected_sources(all:&[Value],input:&str)->Vec<Value>{context::select(all,input)}
#[cfg(test)]
fn turns(db:&Connection,project:&str)->Result<Vec<Value>,String>{Ok(history::page(db,project,None,"",None)?["turns"].as_array().cloned().unwrap_or_default())}

#[tauri::command]
pub fn load_story_catalogue(app:AppHandle,project_id:String)->Result<Vec<Value>,String>{
    context::catalogue(&database(&app)?,&project_id)
}
#[tauri::command]
pub fn load_cowrite(app:AppHandle,project_id:String)->Result<Value,String>{
    let db=database(&app)?;ensure_state(&db,&project_id)?;
    let (current_id,revision,focus):(String,i64,String)=db.query_row("SELECT current_id,revision,focus_id FROM cowrite_state WHERE project_id=?1",[&project_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|e|e.to_string())?;
    let all=sources(&db,&project_id)?;let active=chapters::active(&db,&project_id)?;let chapter=active.as_ref().and_then(|c|c["id"].as_str()).unwrap_or("");let history_page=history::page(&db,&project_id,Some(chapter),"",None)?;let mut history=history_page["turns"].clone();
    let names=json!(naming::list(&db,&project_id)?);
    let memory_alerts=memory::alerts(&db,&project_id)?;
    for turn in history.as_array_mut().into_iter().flatten(){let r=&mut turn["response"];if r["action"]=="write"&&!r["changeCheck"].is_object(){if let Some(base)=r["changes"][0]["before"].as_str().map(str::to_owned){revision::honest_result(&base,&json!({"characterNames":names}),r);}}revision::apply_length_status(r);}
    let drafts:Vec<_>=list_artifacts(app.clone(),project_id.clone(),Some("chapter".into()))?.into_iter().filter(|a|!matches!(a.status.as_str(),"trashed"|"rejected"|"deprecated")).collect();
    let current=drafts.iter().find(|a|a.id==current_id);
    let recent=all.iter().find(|s|s["kind"]=="setting_draft").or_else(||all.iter().find(|s|s["kind"]=="author_note"));
    let provider=selected_task_provider(&app,&db,"drafting")?;
    let voice=voice::writing_context(&db,&project_id,chapter)?;
    Ok(json!({"memoryAlerts":memory_alerts,"length":length::summary(&db,&project_id,chapter,&current_id,current.map(|d|d.content.as_str()).unwrap_or(""))?,"voiceSummary":{"title":voice["rule"]["title"],"scope":voice["scope"]},"revision":revision,"focusId":focus,"current":current,"drafts":drafts,"turns":history,"historyCursor":history_page["nextCursor"],"discussionNotes":history::notes(&db,&project_id)?,"sources":all,"recent":recent,"chapters":chapters::list(&db,&project_id)?,"activeChapter":chapters::active(&db,&project_id)?,"versions":versions::list(&db,&project_id)?,"memoryChanges":memory::list(&db,&project_id)?,"provider":provider.map(|p|json!({"label":p.label,"model":p.model}))}))
}

#[tauri::command]
pub fn select_cowrite_draft(app:AppHandle,project_id:String,artifact_id:String)->Result<(),String>{
    let mut db=database(&app)?;ensure_state(&db,&project_id)?;
    let tx=db.transaction().map_err(|e|e.to_string())?;
    if !artifact_id.is_empty(){let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM artifacts WHERE id=?1 AND project_id=?2 AND kind='chapter' AND status NOT IN ('trashed','rejected','deprecated'))",params![artifact_id,project_id],|r|r.get(0)).map_err(|e|e.to_string())?;if !valid{return Err("这份稿子不在当前故事中".into());}}
    chapters::select_version(&tx,&project_id,&artifact_id)?;
    tx.execute("UPDATE cowrite_state SET current_id=?2,revision=revision+1,updated_at=?3 WHERE project_id=?1",params![project_id,artifact_id,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())
}

fn explicit_intent(input:&str)->&'static str{intent::explicit(input)}

pub(crate) fn response_text(data:&Value)->Result<String,String>{
    if data["status"]=="incomplete"||data["status"]=="failed"||data.pointer("/choices/0/finish_reason").and_then(Value::as_str)==Some("length"){return Err("模型这次没有完整生成，请重试或缩短本次篇幅".into());}
    if let Some(s)=data.get("output_text").and_then(Value::as_str).or_else(||data.pointer("/choices/0/message/content").and_then(Value::as_str)){if !s.trim().is_empty(){return Ok(s.into());}}
    let text=data["output"].as_array().into_iter().flatten().filter(|item|item["type"]=="message").flat_map(|item|item["content"].as_array().into_iter().flatten()).filter(|part|part["type"]=="output_text").filter_map(|part|part["text"].as_str()).collect::<Vec<_>>().join("\n");
    if text.trim().is_empty(){Err("模型没有返回可用内容，原稿已保留".into())}else{Ok(text)}
}

fn validate_reply(mut value:Value,intent:&str)->Result<Value,String>{
    replies::prepare(&mut value, "");
    let action=value["action"].as_str().ok_or("模型未说明这次是讨论还是修改。收到的原文已保留，没有改稿，可查看收到的回复。")?;
    if !matches!(action,"talk"|"write"|"edit"|"append"|"clarify")||!value["reply"].is_string()||!value["nextStep"].is_string(){return Err("模型的回复类型或说明无法识别。收到的原文已保留，没有改动正文。".into());}
    if intent=="talk"&&matches!(action,"write"|"edit"|"append"){return Err("你要求先讨论，模型却返回了正文；本次正文没有写入，可重试".into());}
    if action=="write"&&(value["draft"].as_str().unwrap_or("").trim().is_empty()||value["title"].as_str().unwrap_or("").trim().is_empty()){return Err("模型没有返回完整稿子，请重试".into());}
    if intent=="write"&&action=="talk"{return Err("你要求试写，但模型只返回了讨论；可以重试，已有内容已保留".into());}
    if value.get("assumptions").is_none()||value["assumptions"].is_null(){value["assumptions"]=json!([]);}
    if !value["assumptions"].as_array().is_some_and(|items|items.iter().all(Value::is_string)){return Err("模型的试写补充格式不完整，请重试；原稿已保留".into());}
    Ok(value)
}

async fn call_json_provider(provider:&Provider,key:&str,system:&str,context:&Value)->Result<Value,String>{
    let data=provider_response(provider,key,system,context).await?;
    parse_model_json(&response_text(&data)?)
}

pub(crate) async fn provider_response(provider:&Provider,key:&str,system:&str,context:&Value)->Result<Value,String>{
    let client=reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(20)).timeout(std::time::Duration::from_secs(150)).build().map_err(|e|e.to_string())?;
    let (path,body)=if provider.protocol=="responses"{("responses",json!({"model":provider.model,"instructions":system,"input":context.to_string(),"store":false,"text":{"format":{"type":"json_object"}}}))}else{("chat/completions",json!({"model":provider.model,"messages":[{"role":"system","content":system},{"role":"user","content":context.to_string()}],"response_format":{"type":"json_object"}}))};
    let response=client.post(format!("{}/{path}",provider.base_url.trim_end_matches('/'))).bearer_auth(key).json(&body).send().await.map_err(|e|if e.is_timeout(){"生成等待超时，输入与原稿都已保留，可重试".to_string()}else{"模型连接失败，请检查模型设置后重试".into()})?;
    if !response.status().is_success(){return Err(format!("模型接口返回 {}，输入和原稿已保留",response.status()));}
    let data:Value=response.json().await.map_err(|_|"模型返回的数据无法读取")?;
    Ok(data)
}

async fn cowrite_response(provider:&Provider,key:&str,context:&Value)->Result<Value,String>{
    provider_response(provider,key,writing::system(context)?,&long_memory::model_payload(context)).await
}

fn complete_turn(db:&mut Connection,project:&str,request:&str,expected:i64,focus:&str,mut reply:Value)->Result<Value,String>{
    let now=chrono::Utc::now().to_rfc3339();let tx=db.transaction().map_err(|e|e.to_string())?;
    let status:String=tx.query_row("SELECT status FROM cowrite_turns WHERE id=?1 AND project_id=?2",params![request,project],|r|r.get(0)).map_err(|e|e.to_string())?;
    if status=="completed" {let raw:String=tx.query_row("SELECT response_json FROM cowrite_turns WHERE id=?1",[request],|r|r.get(0)).map_err(|e|e.to_string())?;return serde_json::from_str(&raw).map_err(|e|e.to_string());}
    let current_revision:i64=tx.query_row("SELECT revision FROM cowrite_state WHERE project_id=?1",[project],|r|r.get(0)).map_err(|e|e.to_string())?;
    let (base_id,base_content):(String,String)=tx.query_row("SELECT base_id,base_content FROM cowrite_requests WHERE id=?1",[request],|r|Ok((r.get(0)?,r.get(1)?))).unwrap_or_default();
    let raw_scope:String=tx.query_row("SELECT scope_json FROM cowrite_requests WHERE id=?1",[request],|r|r.get(0)).unwrap_or_else(|_|"{}".into());
    let frozen_scope:Value=serde_json::from_str(&raw_scope).map_err(|_|"无法读取本次生成的章节范围")?;
    reply["chapterId"]=frozen_scope["chapter"]["id"].clone();
    reply["chapterSources"]=json!(frozen_scope["chapter"]["precedingChapters"].as_array().into_iter().flatten().map(|c|json!({"number":c["number"],"title":c["title"],"artifactId":c["artifactId"]})).collect::<Vec<_>>());
    reply["longMemory"]=frozen_scope["contextSnapshot"]["longMemory"].clone();
    reply["writingGuide"]=writing::metadata(&frozen_scope["contextSnapshot"]);
    let preceding_unchanged=chapters::unchanged(&tx,project,&frozen_scope["chapter"])?;
    let sources_unchanged=context::still_current(&tx,project,&frozen_scope["contextSnapshot"])?;
    reply["sourceSnapshotStale"]=json!(!sources_unchanged||!preceding_unchanged);
    let base_unchanged=sources_unchanged&&preceding_unchanged&&(base_id.is_empty()||versions::read_draft(&tx,project,&base_id).map(|(_,content,_)|content==base_content).unwrap_or(false));
    if reply["action"]=="write" {
        let id=Uuid::new_v4().to_string();
        let raw:String=tx.query_row("SELECT metadata_json FROM artifacts WHERE id=?1 AND project_id=?2",params![base_id,project],|r|r.get(0)).unwrap_or_else(|_|"{}".into());
        let old:Value=serde_json::from_str(&raw).unwrap_or(json!({}));
        let mut metadata=json!({"cowrite":true,"requestId":request,"unplaced":true,"characterIds":if focus.is_empty(){vec![]}else{vec![focus]},"assumptions":reply["assumptions"]});
        if frozen_scope["chapter"]["id"].is_string(){metadata["cowriteChapterId"]=frozen_scope["chapter"]["id"].clone();metadata["chapterNumber"]=frozen_scope["chapter"]["number"].clone();metadata["unplaced"]=json!(false);}
        for field in ["sourceOutlineId","storylineIds","positionId","volumeId"]{if let Some(value)=old.get(field){metadata[field]=value.clone();}}
        if metadata["sourceOutlineId"].as_str().is_some_and(|s|!s.is_empty()){metadata["unplaced"]=json!(false);}
        if focus.is_empty(){if let Some(ids)=old.get("characterIds"){metadata["characterIds"]=ids.clone();}}
        tx.execute("INSERT INTO artifacts(id,project_id,kind,title,content,status,metadata_json,created_at,updated_at) VALUES(?1,?2,'chapter',?3,?4,'draft',?5,?6,?6)",params![id,project,reply["title"].as_str().unwrap_or("共创片段"),reply["draft"].as_str().unwrap_or(""),metadata.to_string(),now]).map_err(|e|e.to_string())?;
        reply["artifactId"]=json!(id);
        versions::register(&tx,project,&id,&base_id,&base_content,&reply)?;
        chapters::register(&tx,project,&id,&frozen_scope,current_revision==expected&&base_unchanged,reply["title"].as_str().unwrap_or(""))?;
        if current_revision==expected&&base_unchanged{tx.execute("UPDATE cowrite_state SET current_id=?2,focus_id=?3,revision=revision+1,updated_at=?4 WHERE project_id=?1",params![project,id,focus,now]).map_err(|e|e.to_string())?;}else{reply["savedAsAlternate"]=json!(true);}
        record_creation_event(&tx,project,"artifact_created",reply["title"].as_str().unwrap_or("共创片段"),"共创试写稿已保存，可继续讨论；尚未定稿","chapter",&id,"draft",&metadata.to_string())?;
    } else if current_revision==expected {
        tx.execute("UPDATE cowrite_state SET focus_id=?2,revision=revision+1,updated_at=?3 WHERE project_id=?1",params![project,focus,now]).map_err(|e|e.to_string())?;
    }
    let input:String=tx.query_row("SELECT input FROM cowrite_turns WHERE id=?1",[request],|r|r.get(0)).map_err(|e|e.to_string())?;
    history::extract(&tx,project,request,&input,&frozen_scope,&mut reply)?;
    memory::extract(&tx,project,request,&input,&mut reply)?;
    tx.execute("UPDATE cowrite_turns SET status='completed',response_json=?3,error='',updated_at=?4 WHERE id=?1 AND project_id=?2",params![request,project,reply.to_string(),now]).map_err(|e|e.to_string())?;
    tx.execute("UPDATE projects SET updated_at=?2 WHERE id=?1",params![project,now]).map_err(|e|e.to_string())?;
    tx.commit().map_err(|e|e.to_string())?;Ok(reply)
}

// Freeze the request and version snapshot together; an interrupted preparation
// must never leave a retry without its original edit boundaries.
fn begin_turn(db:&mut Connection,project:&str,request:&str,input:&str,expected:i64,base_id:&str,base_content:&str,scope:&Value)->Result<(),String>{
    let tx=db.transaction().map_err(|e|e.to_string())?;
    let revision:i64=tx.query_row("SELECT revision FROM cowrite_state WHERE project_id=?1",[project],|r|r.get(0)).map_err(|e|e.to_string())?;
    if revision!=expected{return Err("当前稿件已变化，请查看最新内容后再发送".into());}
    let now=chrono::Utc::now().to_rfc3339();
    let changed=tx.execute("INSERT INTO cowrite_turns(id,project_id,input,status,base_revision,created_at,updated_at) VALUES(?1,?2,?3,'running',?4,?5,?5) ON CONFLICT(id) DO UPDATE SET status='running',error='',base_revision=excluded.base_revision,updated_at=excluded.updated_at WHERE cowrite_turns.project_id=excluded.project_id AND cowrite_turns.input=excluded.input AND cowrite_turns.status<>'completed'",params![request,project,input,expected,now]).map_err(|e|e.to_string())?;
    if changed!=1{return Err("请求标识已经使用，请重新载入已保存结果".into());}
    tx.execute("INSERT OR IGNORE INTO cowrite_requests(id,base_id,base_content,scope_json) VALUES(?1,?2,?3,?4)",params![request,base_id,base_content,scope.to_string()]).map_err(|e|e.to_string())?;
    if !base_id.is_empty(){versions::ensure_version(&tx,project,base_id)?;}
    tx.commit().map_err(|e|e.to_string())
}

#[tauri::command]
pub async fn send_cowrite(app:AppHandle,project_id:String,request_id:String,input:String,expected_revision:i64,selection:Option<editing::Selection>,discussion_area:Option<String>,requirement_scope:Option<String>,rewrite_confirmation:Option<revision::Confirmation>,retry_from:Option<String>)->Result<Value,String>{
    if Uuid::parse_str(&request_id).is_err(){return Err("请求标识无效，请重新发送".into());}
    if input.trim().is_empty(){return Err("先说说你想写什么".into());}
    if input.chars().count()>20000{return Err("这次想法太长，请先分成几段发送".into());}
    let _guard=RequestGuard::acquire(&project_id)?;
    let state=load_cowrite(app.clone(),project_id.clone())?;
    let mut db=database(&app)?;
    let existing=db.query_row("SELECT input,status,response_json FROM cowrite_turns WHERE id=?1 AND project_id=?2",params![request_id,project_id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).ok();
    if let Some((old,status,raw))=existing {if old!=input{return Err("这次重试的输入已改变，请重新发送".into());}if status=="completed"{return serde_json::from_str(&raw).map_err(|e|e.to_string());}}
    if state["revision"].as_i64()!=Some(expected_revision){return Err("当前稿件已变化，请查看最新内容后再发送".into());}
    ensure_character_profiles(&db,&project_id)?;
    if discussion_area.as_deref()!=Some("book") && explicit_intent(&input)=="write" && naming::needs_review(&naming::list(&db,&project_id)?){return Err("NAMING_REQUIRED:人物还没有确认姓名。可以现在取名，也可以暂用称呼继续写；本次未调用模型。".into());}
    let mut base_id=state["current"]["id"].as_str().unwrap_or("").to_string();
    let mut base_content=state["current"]["content"].as_str().unwrap_or("").to_string();
    let mut scope=editing::scope(&input,&base_content,selection.as_ref())?;
    let book=discussion_area.as_deref()==Some("book");
    if discussion_area.as_deref().is_some_and(|a|!matches!(a,"book"|"chapter")){return Err("未知讨论位置".into());}
    if book{scope=json!({"mode":"talk","label":"本书讨论"});base_id.clear();base_content.clear();}
    scope["chapter"]=if book{Value::Null}else{chapters::context(&db,&project_id)?};
    scope["discussionArea"]=json!(if book{"book"}else{"chapter"});
    scope["lengthTarget"]=length::target(&db,&project_id,scope["chapter"]["id"].as_str().unwrap_or(""))?;
    if let Some(c)=rewrite_confirmation.as_ref(){if selection.is_some(){return Err("整章改稿和选区修改不能同时进行，请重新核对范围".into());}revision::authorize(&db,&project_id,&base_id,&base_content,&mut scope,c)?;}
    scope["requirementScope"]=json!(history::requirement(&input,!scope["chapter"].is_null(),requirement_scope.as_deref())?);
    if let Some(from)=retry_from.as_deref(){
        if from==request_id||selection.is_some()||rewrite_confirmation.is_some(){return Err("最新要求重试不能混用另一个修改范围，请重新核对".into());}
        scope=retry::scope(&db,&project_id,from,&input,&base_id,&base_content,&scope,true)?;
    }else if db.query_row("SELECT EXISTS(SELECT 1 FROM cowrite_requests WHERE id=?1)",[&request_id],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())?{
        scope=retry::scope(&db,&project_id,&request_id,&input,&base_id,&base_content,&scope,false)?;
    }
    if scope["mode"]=="new"{base_id.clear();base_content.clear();}
    begin_turn(&mut db,&project_id,&request_id,&input,expected_revision,&base_id,&base_content,&scope)?;
    drop(db);
    let received_id=Uuid::new_v4().to_string();
    let result=async {
        if scope["mode"]=="clarify"{let mut db=database(&app)?;return complete_turn(&mut db,&project_id,&request_id,expected_revision,state["focusId"].as_str().unwrap_or(""),json!({"action":"clarify","reply":scope["question"],"nextStep":if input.contains("下一章"){"打开顶部“章节目录”，再选择“开始下一章”。"}else{"选中文字后，说说你希望怎么改。"},"assumptions":[]}));}
        let provider={let db=database(&app)?;selected_task_provider(&app,&db,"drafting")?.ok_or("请先在“模型与数据”配置一个模型，输入已保存；不会用演示文本冒充试写稿")?};
        let profiles=list_character_profiles(app.clone(),project_id.clone())?;
        // Never carry a stale focus forward as an exclusion filter. Ambiguous names/kinship remain visible.
        let named:Vec<_>=profiles.iter().filter(|p|input.contains(&p.name)||p.aliases.iter().any(|a|input.contains(a))).collect();
        let focus=if named.len()==1{named[0].id.clone()}else{String::new()};
        let db=database(&app)?;let all=sources(&db,&project_id)?;
        let area=if book{"__book__"}else{scope["chapter"]["id"].as_str().unwrap_or("")};
        let page=history::page(&db,&project_id,Some(area),"",None)?;
        let history:Vec<_>=page["turns"].as_array().into_iter().flatten().filter(|t|t["status"]=="completed").rev().take(12).map(|t|json!({"turnId":t["id"],"author":t["input"],"assistant":t["response"]["reply"],"action":t["response"]["action"],"artifactId":t["response"]["artifactId"],"requirementScope":t["requirementScope"]})).collect();
        let notes=history::active_notes(&db,&project_id,scope["chapter"]["id"].as_str().unwrap_or(""))?;
        let note_history:Vec<_>=history::notes(&db,&project_id)?.into_iter().filter(|n|n["status"]=="withdrawn"||n["revision"].as_i64().unwrap_or(1)>1).collect();
        let studio=load_studio(app.clone(),project_id.clone())?;
        let voice_config=voice::writing_context(&db,&project_id,scope["chapter"]["id"].as_str().unwrap_or(""))?;
        let query=long_memory::retrieval_query(&input,&scope,&base_content);
        let mut chosen=selected_sources(&all,&query);chosen.extend(voice::writing_sources(&voice_config));
        let source_read_basis=context::manifest(&chosen);
        long_memory::narrow_prose_sources(&mut chosen,&scope["chapter"],&base_id);
        let report=json!({"catalogueCount":all.len(),"sentCount":chosen.len(),"omittedAuthorNotes":all.iter().filter(|s|s["kind"]=="author_note"&&!chosen.iter().any(|c|c["sourceKey"]==s["sourceKey"])).count(),"omittedOptional":all.iter().filter(|s|matches!(context::authority(s),"candidate"|"pending"|"history"|"decision_record")&&!matches!(s["kind"].as_str(),Some("voice"|"voice_sample"|"reference"))&&!chosen.iter().any(|c|c["sourceKey"]==s["sourceKey"])).count(),"policy":"正式规则、人物身份和采用稿资料不按数量裁剪；候选、历史和旧原话按本轮相关性、近期顺序及字符预算选取。未选入仍可在故事资料查找，未采用方向不当作事实。"});
        let mut context=json!({"storySeed":studio.project.initial_idea,"latestAuthorRequest":input,"intent":if book{"talk"}else{explicit_intent(&input)},"currentDraft":{"id":base_id,"title":state["current"]["title"],"content":base_content},"editScope":scope,"focusCharacterId":focus,"characterIndex":profiles,"sources":chosen,"discussionNotes":notes,"discussionNoteCorrections":note_history,"sourceSelection":report,"voiceBasis":voice_config,"formalBasis":context::formal_basis(&all),"recentConversationNewestFirst":history});
        context["characterNames"]=json!(naming::list(&db,&project_id)?);
        context["sourceReadBasis"]=source_read_basis;
        context["currentProseRecords"]=prose::current_candidates(&db,&project_id,&base_id)?;
        if scope["revisionConfirmation"].is_object(){context["intent"]=json!("write");}
        long_memory::prepare(&db,&project_id,&mut context)?;
        writing::prepare(&mut context)?;
        // Freeze exactly what is sent. A retry reuses this snapshot, not freshly changed sources.
        let saved:Option<String>=db.query_row("SELECT scope_json FROM cowrite_requests WHERE id=?1",[&request_id],|r|r.get(0)).ok();
        if let Some(raw)=saved {let frozen:Value=serde_json::from_str(&raw).map_err(|_|"无法读取请求材料快照")?;writing::restore_original(&mut context,&frozen);}
        long_memory::check_size(&context)?;
        writing::system(&context)?;
        let mut frozen=scope.clone();frozen["contextSnapshot"]=context.clone();
        db.execute("UPDATE cowrite_requests SET scope_json=?2 WHERE id=?1",params![request_id,frozen.to_string()]).map_err(|e|e.to_string())?;
        drop(db);
        let key=credential(&provider.id)?.get_password().map_err(|_|"无法读取模型密钥，请检查模型配置")?;
        let data=cowrite_response(&provider,&key,&context).await?;
        {let db=database(&app)?;replies::record(&db,&received_id,&project_id,&request_id,&provider,&data)?;}
        let mut raw_reply=replies::parse(&response_text(&data)?)?;
        replies::prepare(&mut raw_reply,context["currentDraft"]["title"].as_str().unwrap_or(""));
        revision::prepare_reply(&scope,&base_content,&mut raw_reply);
        let mut reply=validate_reply(raw_reply,if book{"talk"}else if scope["revisionConfirmation"].is_object(){"write"}else{explicit_intent(&input)})?;
        if matches!(reply["action"].as_str(),Some("write"|"edit"|"append"))&&naming::needs_review(context["characterNames"].as_array().unwrap()){
            reply=json!({"action":"clarify","reply":"准备写正文时发现人物还没取名。请在“人物取名”确认姓名，或选择暂用原称呼；这次没有保存正文。","nextStep":"取名或暂缓后，回到这里再次发送原想法。","namingRequired":true,"assumptions":[]});
        }
        editing::assemble(&base_content,&scope,&mut reply)?;
        revision::honest_result(&base_content,&context,&mut reply);
        reply["editScope"]=scope.clone();
        if reply["action"]=="write"&&reply["title"].as_str().unwrap_or("").trim().is_empty(){reply["title"]=json!(state["current"]["title"].as_str().unwrap_or("共创片段"));}
        reply["provider"]=json!(provider.label);reply["model"]=json!(provider.model);
        reply["sourceManifest"]=context::manifest(context["sources"].as_array().unwrap());reply["sourceSelection"]=context["sourceSelection"].clone();reply["discussionNotesUsed"]=context["discussionNotes"].clone();reply["requirementScope"]=context["editScope"]["requirementScope"].clone();
        reply["sourceIds"]=json!(context["sources"].as_array().unwrap().iter().map(|s|s["id"].clone()).collect::<Vec<_>>());
        let mut db=database(&app)?;complete_turn(&mut db,&project_id,&request_id,expected_revision,&focus,reply)
    }.await;
    if let Err(error)=&result{let db=database(&app)?;db.execute("UPDATE cowrite_received SET error=?2 WHERE id=?1",params![received_id,error]).map_err(|e|e.to_string())?;db.execute("UPDATE cowrite_turns SET status='failed',error=?3,updated_at=?4 WHERE id=?1 AND project_id=?2 AND status<>'completed'",params![request_id,project_id,error,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;}
    if let Ok(ref reply)=result {if let Some(id)=reply["artifactId"].as_str(){prose::after_save(&app,&project_id,id);}}
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn test_db()->Connection{let db=Connection::open_in_memory().unwrap();db.execute_batch("CREATE TABLE projects(id TEXT PRIMARY KEY,updated_at TEXT);INSERT INTO projects VALUES('p','now');CREATE TABLE artifacts(id TEXT PRIMARY KEY,project_id TEXT,kind TEXT,title TEXT,content TEXT,status TEXT,metadata_json TEXT,created_at TEXT,updated_at TEXT);CREATE TABLE creation_events(id TEXT PRIMARY KEY,project_id TEXT,event_type TEXT,title TEXT,summary TEXT,source_kind TEXT,source_id TEXT,status TEXT,metadata_json TEXT,dedupe_key TEXT UNIQUE,created_at TEXT);CREATE TABLE memory_items(id TEXT PRIMARY KEY,project_id TEXT,category TEXT,title TEXT,content TEXT,status TEXT,source_text TEXT,reason TEXT,created_at TEXT,updated_at TEXT);").unwrap();init(&db).unwrap();db}
    #[test] fn invalid_assumptions_never_reach_the_ui(){let reply=json!({"action":"talk","reply":"聊聊","nextStep":"继续","assumptions":"错误格式"});assert!(validate_reply(reply,"talk").is_err());let reply=json!({"action":"talk","reply":"聊聊","nextStep":"继续"});assert_eq!(validate_reply(reply,"talk").unwrap()["assumptions"],json!([]));}
    #[test] fn external_edit_during_generation_keeps_late_version_separate(){
        let mut db=test_db();ensure_state(&db,"p").unwrap();
        db.execute("INSERT INTO artifacts VALUES('base','p','chapter','稿','原稿','final','{\"sourceOutlineId\":\"chapter-outline\"}','now','now')",[]).unwrap();
        db.execute("UPDATE cowrite_state SET current_id='base' WHERE project_id='p'",[]).unwrap();versions::ensure_version(&db,"p","base").unwrap();
        db.execute("INSERT INTO cowrite_turns(id,project_id,input,status,base_revision,created_at,updated_at) VALUES('r','p','改稿','running',0,'now','now')",[]).unwrap();
        db.execute("INSERT INTO cowrite_requests VALUES('r','base','原稿','{}')",[]).unwrap();
        db.execute("UPDATE artifacts SET content='作者已另行修改' WHERE id='base'",[]).unwrap();
        let r=complete_turn(&mut db,"p","r",0,"",json!({"action":"write","title":"新版本","draft":"迟到的稿子","reply":"已写","nextStep":"查看"})).unwrap();
        assert_eq!(r["savedAsAlternate"],true);
        assert_eq!(db.query_row("SELECT current_id FROM cowrite_state WHERE project_id='p'",[],|r|r.get::<_,String>(0)).unwrap(),"base");
        let list=versions::list(&db,"p").unwrap();let new=list.iter().find(|v|v["id"]==r["artifactId"]).unwrap();assert_eq!(new["rootId"],"base");assert_eq!(new["comparison"]["baseContent"],"原稿");
        let raw:String=db.query_row("SELECT metadata_json FROM artifacts WHERE id=?1",[r["artifactId"].as_str().unwrap()],|r|r.get(0)).unwrap();assert_eq!(serde_json::from_str::<Value>(&raw).unwrap()["sourceOutlineId"],"chapter-outline");
    }
    #[test] fn talking_never_saves_model_prose(){let r=json!({"action":"write","reply":"写好了","nextStep":"继续","title":"稿","draft":"正文"});assert!(validate_reply(r,explicit_intent("先聊聊，不写正文")).is_err());}
    #[test] fn response_parser_handles_reasoning_before_text(){let value=json!({"status":"completed","output":[{"type":"reasoning","summary":[]},{"type":"message","content":[{"type":"output_text","text":"正文"}]}]});assert_eq!(response_text(&value).unwrap(),"正文");assert!(response_text(&json!({"status":"incomplete","output_text":"残稿"})).is_err());}
    #[test] fn context_keeps_formal_rules_and_matching_discussion(){let all=vec![json!({"kind":"memory","id":"formal"}),json!({"kind":"setting_draft","id":"new","section":"character_profile__hero"}),json!({"kind":"author_note","id":"other","section":"character_profile__villain"})];let result=selected_sources(&all,"hero");assert_eq!(result.len(),3);assert!(result.iter().any(|s|s["id"]=="other"));}
    #[test] fn failed_and_repeated_requests_do_not_duplicate_drafts(){
        let mut db=Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE projects(id TEXT PRIMARY KEY,updated_at TEXT);INSERT INTO projects VALUES('p','now');CREATE TABLE artifacts(id TEXT PRIMARY KEY,project_id TEXT,kind TEXT,title TEXT,content TEXT,status TEXT,metadata_json TEXT,created_at TEXT,updated_at TEXT);CREATE TABLE creation_events(id TEXT PRIMARY KEY,project_id TEXT,event_type TEXT,title TEXT,summary TEXT,source_kind TEXT,source_id TEXT,status TEXT,metadata_json TEXT,dedupe_key TEXT UNIQUE,created_at TEXT);").unwrap();init(&db).unwrap();ensure_state(&db,"p").unwrap();
        db.execute("INSERT INTO cowrite_turns(id,project_id,input,status,base_revision,created_at,updated_at) VALUES('r','p','写一段','running',0,'now','now')",[]).unwrap();
        let reply=json!({"action":"write","title":"片段","draft":"独立试写","reply":"已写","nextStep":"继续"});
        let first=complete_turn(&mut db,"p","r",0,"",reply.clone()).unwrap();let second=complete_turn(&mut db,"p","r",0,"",reply.clone()).unwrap();assert_eq!(first["artifactId"],second["artifactId"]);
        db.execute("INSERT INTO cowrite_turns(id,project_id,input,status,base_revision,created_at,updated_at) VALUES('late','p','写一段','running',0,'now','now')",[]).unwrap();let late=complete_turn(&mut db,"p","late",0,"",reply).unwrap();assert_eq!(late["savedAsAlternate"],true);
        let active:String=db.query_row("SELECT current_id FROM cowrite_state WHERE project_id='p'",[],|r|r.get(0)).unwrap();assert_eq!(first["artifactId"],active);
        assert_eq!(db.query_row("SELECT COUNT(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),2);
    }
}
