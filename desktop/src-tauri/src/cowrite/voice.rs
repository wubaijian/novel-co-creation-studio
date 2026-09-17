use super::*;
use rusqlite::OptionalExtension;

fn brief(r:&Value)->Value{json!({"id":r["id"],"title":r["title"],"content":r["content"],"updatedAt":r["updatedAt"]})}

pub(super) fn init(db:&Connection)->Result<(),String>{db.execute_batch("CREATE TABLE IF NOT EXISTS cowrite_voice_choices(project_id TEXT NOT NULL,scope TEXT NOT NULL,artifact_id TEXT NOT NULL,snapshot_json TEXT NOT NULL,updated_at TEXT NOT NULL,PRIMARY KEY(project_id,scope));
 CREATE TABLE IF NOT EXISTS cowrite_voice_references(project_id TEXT NOT NULL,artifact_id TEXT NOT NULL,snapshot_json TEXT NOT NULL,PRIMARY KEY(project_id,artifact_id));
 CREATE TABLE IF NOT EXISTS cowrite_voice_runs(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,kind TEXT NOT NULL,args_json TEXT NOT NULL,snapshot_json TEXT NOT NULL,status TEXT NOT NULL,result_id TEXT NOT NULL DEFAULT '',error TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL);").map_err(|e|e.to_string())}

fn read(db:&Connection,project:&str,id:&str)->Result<Value,String>{
 db.query_row("SELECT id,kind,title,content,status,metadata_json,updated_at FROM artifacts WHERE id=?1 AND project_id=?2 AND kind IN ('voice','voice_sample','reference','voice_trial') AND status NOT IN ('trashed','rejected','deprecated')",params![id,project],|r|{let raw:String=r.get(5)?;Ok(json!({"id":r.get::<_,String>(0)?,"kind":r.get::<_,String>(1)?,"title":r.get::<_,String>(2)?,"content":r.get::<_,String>(3)?,"status":r.get::<_,String>(4)?,"metadata":serde_json::from_str::<Value>(&raw).unwrap_or(json!({})),"updatedAt":r.get::<_,String>(6)?}))}).map_err(|_|"找不到当前故事中的这份文风材料，可能已移入回收站".into())
}
fn list(db:&Connection,project:&str)->Result<Vec<Value>,String>{let mut s=db.prepare("SELECT id FROM artifacts WHERE project_id=?1 AND kind IN ('voice','voice_sample','reference','voice_trial') AND status NOT IN ('trashed','rejected','deprecated') ORDER BY created_at DESC,rowid DESC").map_err(|e|e.to_string())?;let ids=s.query_map([project],|r|r.get::<_,String>(0)).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;ids.iter().map(|id|read(db,project,id)).collect()}
fn choice(db:&Connection,project:&str,scope:&str)->Result<Option<Value>,String>{let raw:Option<String>=db.query_row("SELECT snapshot_json FROM cowrite_voice_choices WHERE project_id=?1 AND scope=?2",params![project,scope],|r|r.get(0)).optional().map_err(|e|e.to_string())?;raw.map(|r|serde_json::from_str(&r).map_err(|e|format!("文风快照损坏：{e}"))).transpose()}
fn references(db:&Connection,project:&str)->Result<Vec<Value>,String>{let mut s=db.prepare("SELECT snapshot_json FROM cowrite_voice_references WHERE project_id=?1 ORDER BY artifact_id").map_err(|e|e.to_string())?;let rows=s.query_map([project],|r|r.get::<_,String>(0)).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;rows.iter().map(|r|serde_json::from_str(r).map_err(|_|"参考快照无法读取".into())).collect()}
pub(super) fn writing_context(db:&Connection,project:&str,chapter:&str)->Result<Value,String>{let local=if chapter.is_empty(){None}else{choice(db,project,chapter)?};let book=choice(db,project,"")?;Ok(json!({"rule":local.as_ref().or(book.as_ref()),"scope":if local.is_some(){"chapter"}else{"book"},"chapterId":chapter,"references":references(db,project)?}))}
pub(super) fn writing_sources(config:&Value)->Vec<Value>{let mut sources=Vec::new();if config["rule"].is_object(){let r=&config["rule"];sources.push(json!({"id":r["id"],"sourceKey":format!("active_voice:{}",config["scope"].as_str().unwrap_or("book")),"kind":"active_voice","title":r["title"],"content":r["content"],"status":"selected","authority":"confirmed","updatedAt":r["updatedAt"],"section":"","scope":config["scope"]}));}for r in config["references"].as_array().into_iter().flatten(){sources.push(json!({"id":r["id"],"sourceKey":format!("selected_reference:{}",r["id"].as_str().unwrap_or("")),"kind":"selected_reference","title":r["title"],"content":r["content"],"status":"selected","authority":"reference","updatedAt":r["updatedAt"],"section":"","purpose":"research"}));}sources}

fn validate_scope(db:&Connection,project:&str,scope:&str)->Result<(),String>{if !scope.is_empty(){let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM cowrite_chapters WHERE id=?1 AND project_id=?2)",params![scope,project],|r|r.get(0)).map_err(|e|e.to_string())?;if !exists{return Err("这章不属于当前故事".into());}}Ok(())}

// Adopt what produced the viewed trial, not whichever rule is now in the editor.
fn trial_rule(trial:&Value)->Result<Value,String>{
 if trial["kind"]!="voice_trial"{return Err("请选择一段文风试写".into());}
 let saved=&trial["metadata"]["requestSnapshot"]["rules"];
 for key in ["id","title","content"]{
  if saved[key].as_str().map_or(true,|s|s.trim().is_empty()){return Err("这段旧试写缺少完整文风记录，请重新试写后选用".into());}
 }
 Ok(json!({"id":saved["id"],"title":saved["title"],"content":saved["content"]}))
}

fn select_trial(db:&mut Connection,project:&str,trial_id:&str,scope:&str,expected:i64,expected_rules:&Value)->Result<(),String>{
 ensure_state(db,project)?;
 let tx=db.transaction().map_err(|e|e.to_string())?;
 validate_scope(&tx,project,scope)?;
 let trial=read(&tx,project,trial_id)?;
 let rules=trial_rule(&trial)?;
 if &rules!=expected_rules{return Err("这段试写的文风记录已变化，请重新打开确认，不会选用另一份规则".into());}
 let rev:i64=tx.query_row("SELECT revision FROM cowrite_state WHERE project_id=?1",[project],|r|r.get(0)).map_err(|e|e.to_string())?;
 if rev!=expected{return Err("资料已变化，请重新载入后确认".into());}
 let snapshot=json!({"id":rules["id"],"title":rules["title"],"content":rules["content"],"updatedAt":trial["updatedAt"],"trialId":trial_id});
 tx.execute("INSERT INTO cowrite_voice_choices VALUES(?1,?2,?3,?4,?5) ON CONFLICT(project_id,scope) DO UPDATE SET artifact_id=excluded.artifact_id,snapshot_json=excluded.snapshot_json,updated_at=excluded.updated_at",params![project,scope,rules["id"].as_str().unwrap(),snapshot.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
 tx.execute("UPDATE cowrite_state SET revision=revision+1 WHERE project_id=?1",[project]).map_err(|e|e.to_string())?;
 tx.commit().map_err(|e|e.to_string())
}

#[tauri::command]
pub fn select_voice_trial(app:AppHandle,project_id:String,trial_id:String,scope:String,expected_revision:i64,expected_rules:Value)->Result<(),String>{
 let mut db=database(&app)?;select_trial(&mut db,&project_id,&trial_id,&scope,expected_revision,&expected_rules)
}
pub(super) fn select(db:&mut Connection,project:&str,id:&str,scope:&str,expected:i64)->Result<(),String>{ensure_state(db,project)?;let tx=db.transaction().map_err(|e|e.to_string())?;validate_scope(&tx,project,scope)?;let rev:i64=tx.query_row("SELECT revision FROM cowrite_state WHERE project_id=?1",[project],|r|r.get(0)).map_err(|e|e.to_string())?;if rev!=expected{return Err("资料已变化，请重新载入再选用".into());}if id.is_empty(){tx.execute("DELETE FROM cowrite_voice_choices WHERE project_id=?1 AND scope=?2",params![project,scope]).map_err(|e|e.to_string())?;}else{let r=read(&tx,project,id)?;if r["kind"]!="voice"||r["content"].as_str().unwrap_or("").trim().is_empty(){return Err("请选择一份非空文风规则，不能把样文或试写当成规则".into());}tx.execute("INSERT INTO cowrite_voice_choices VALUES(?1,?2,?3,?4,?5) ON CONFLICT(project_id,scope) DO UPDATE SET artifact_id=excluded.artifact_id,snapshot_json=excluded.snapshot_json,updated_at=excluded.updated_at",params![project,scope,id,brief(&r).to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;}tx.execute("UPDATE cowrite_state SET revision=revision+1 WHERE project_id=?1",[project]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())}

#[derive(Deserialize,Serialize)]#[serde(rename_all="camelCase")]pub struct Asset{operation_id:String,kind:String,title:String,content:String,purpose:String,parent_id:String}
pub(super) fn save(db:&mut Connection,project:&str,a:&Asset)->Result<Value,String>{
 if Uuid::parse_str(&a.operation_id).is_err()||!matches!(a.kind.as_str(),"voice"|"voice_sample"|"reference")||!matches!(a.purpose.as_str(),"own"|"expression"|"research"|"rules"){return Err("材料类型或请求标识无效".into());}
 if a.kind=="voice"&&a.purpose!="rules"||a.kind!="voice"&&a.purpose=="rules"{return Err("规则和样文的用途不能混用".into());}
 if a.title.trim().is_empty()||a.title.chars().count()>120||a.content.trim().is_empty()||a.content.chars().count()>200000||a.content.contains('\0'){return Err("请填写标题和有效文字，单份最多20万字；规则建议精简".into());}
 ensure_state(db,project)?;let tx=db.transaction().map_err(|e|e.to_string())?;
 let metadata=json!({"voiceStudio":true,"purpose":a.purpose,"parentVersionId":a.parent_id,"saveRequest":a});
 let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM artifacts WHERE id=?1)",[&a.operation_id],|r|r.get(0)).map_err(|e|e.to_string())?;
 if exists{let old=read(&tx,project,&a.operation_id)?;if old["metadata"]["saveRequest"]!=json!(a){return Err("这个保存编号已使用，不能用重试覆盖另一份材料".into());}return Ok(old);}
 if !a.parent_id.is_empty(){let parent=read(&tx,project,&a.parent_id)?;if a.kind!="voice"||parent["kind"]!="voice"{return Err("修改规则必须来自本书的一份文风规则".into());}}
 insert(&tx,project,&a.operation_id,&a.kind,a.title.trim(),&a.content,&metadata)?;let saved=read(&tx,project,&a.operation_id)?;tx.commit().map_err(|e|e.to_string())?;Ok(saved)
}
fn insert(db:&Connection,project:&str,id:&str,kind:&str,title:&str,content:&str,metadata:&Value)->Result<(),String>{let now=chrono::Utc::now().to_rfc3339();db.execute("INSERT INTO artifacts(id,project_id,kind,title,content,status,metadata_json,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?8)",params![id,project,kind,title,content,if kind=="voice_sample"||kind=="reference"{"source"}else{"candidate"},metadata.to_string(),now]).map_err(|e|e.to_string())?;Ok(())}

#[tauri::command]pub fn load_voice_studio(app:AppHandle,project_id:String,chapter_id:String)->Result<Value,String>{let db=database(&app)?;validate_scope(&db,&project_id,&chapter_id)?;let provider=|task:&str|->Result<Value,String>{Ok(selected_task_provider(&app,&db,task)?.map(|p|json!({"id":p.id,"label":p.label,"model":p.model})).unwrap_or(Value::Null))};let mut stmt=db.prepare("SELECT id,args_json,status,error,result_id FROM cowrite_voice_runs WHERE project_id=?1 ORDER BY rowid DESC LIMIT 20").map_err(|e|e.to_string())?;let runs=stmt.query_map([&project_id],|r|{let raw:String=r.get(1)?;Ok(json!({"id":r.get::<_,String>(0)?,"args":serde_json::from_str::<Value>(&raw).unwrap_or(json!({})),"status":r.get::<_,String>(2)?,"error":r.get::<_,String>(3)?,"resultId":r.get::<_,String>(4)?}))}).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;Ok(json!({"assets":list(&db,&project_id)?,"book":choice(&db,&project_id,"")?,"effective":writing_context(&db,&project_id,&chapter_id)?,"analysisProvider":provider("voice")?,"trialProvider":provider("drafting")?,"runs":runs}))}
#[tauri::command]pub fn save_voice_asset(app:AppHandle,project_id:String,asset:Asset)->Result<Value,String>{let mut db=database(&app)?;save(&mut db,&project_id,&asset)}
#[tauri::command]pub fn select_voice_rule(app:AppHandle,project_id:String,artifact_id:String,scope:String,expected_revision:i64)->Result<(),String>{let mut db=database(&app)?;select(&mut db,&project_id,&artifact_id,&scope,expected_revision)}
#[tauri::command]pub fn use_voice_reference(app:AppHandle,project_id:String,artifact_id:String,enabled:bool)->Result<(),String>{let mut db=database(&app)?;set_reference(&mut db,&project_id,&artifact_id,enabled)}
fn set_reference(db:&mut Connection,project_id:&str,artifact_id:&str,enabled:bool)->Result<(),String>{ensure_state(db,project_id)?;let tx=db.transaction().map_err(|e|e.to_string())?;if enabled{let r=read(&tx,&project_id,&artifact_id)?;let purpose=r["metadata"]["purpose"].as_str().unwrap_or(if r["kind"]=="reference"{"research"}else{"own"});if purpose!="research"||!matches!(r["kind"].as_str(),Some("voice_sample"|"reference")){return Err("作者旧作与表达样文仅供分析，不直接带入本书；只有剧情/知识参考可明确启用".into());}tx.execute("INSERT INTO cowrite_voice_references VALUES(?1,?2,?3) ON CONFLICT(project_id,artifact_id) DO UPDATE SET snapshot_json=excluded.snapshot_json",params![project_id,artifact_id,brief(&r).to_string()]).map_err(|e|e.to_string())?;}else{tx.execute("DELETE FROM cowrite_voice_references WHERE project_id=?1 AND artifact_id=?2",params![project_id,artifact_id]).map_err(|e|e.to_string())?;}tx.execute("UPDATE cowrite_state SET revision=revision+1 WHERE project_id=?1",[&project_id]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())}

#[derive(Deserialize,Serialize,Clone)]#[serde(rename_all="camelCase")]pub struct Request{request_id:String,kind:String,sample_ids:Vec<String>,preferences:String,rule_id:String,scenario:String,feedback:String,previous_trial_id:String,provider_id:String}
fn prepare(db:&Connection,project:&str,r:&Request)->Result<Value,String>{
 if !matches!(r.kind.as_str(),"analysis"|"trial")||Uuid::parse_str(&r.request_id).is_err(){return Err("未知文风任务或请求标识".into());}
 let mut samples=Vec::new();if r.kind=="analysis"{for id in &r.sample_ids{let s=read(db,project,id)?;let purpose=s["metadata"]["purpose"].as_str().unwrap_or("own");if s["kind"]!="voice_sample"||!matches!(purpose,"own"|"expression"){return Err("只能选择作者旧作或表达参考来提取文风".into());}samples.push(json!({"id":s["id"],"title":s["title"],"content":s["content"],"purpose":purpose}));}}
 let rule=if r.rule_id.is_empty(){Value::Null}else{let s=read(db,project,&r.rule_id)?;if s["kind"]!="voice"{return Err("试写依据必须是文风规则".into());}s};
 let trial=if r.previous_trial_id.is_empty(){Value::Null}else{let s=read(db,project,&r.previous_trial_id)?;if s["kind"]!="voice_trial"{return Err("反馈必须对应一段文风试写".into());}s};
 if r.kind=="analysis"&&samples.is_empty()&&r.preferences.trim().is_empty()&&!(rule.is_object()&&!r.feedback.trim().is_empty()){return Err("先放入样文，或说说你喜欢的写法；也可以对已有试写提出反馈".into());}
 if r.kind=="trial"&&(!rule.is_object()||r.scenario.trim().is_empty()){return Err("先保存一份文风规则，再给试写一个小场景".into());}
 // Trial never receives raw samples, project canon, or stored manuscript candidates.
 let context=if r.kind=="analysis"{json!({"task":"analysis","samples":samples,"preferences":r.preferences,"baseRule":if rule.is_object(){brief(&rule)}else{Value::Null},"previousTrial":if trial.is_object(){brief(&trial)}else{Value::Null},"feedback":r.feedback})}else{json!({"task":"trial","rules":{"id":rule["id"],"title":rule["title"],"content":rule["content"]},"scenario":r.scenario,"previousTrial":if trial.is_object(){brief(&trial)}else{Value::Null},"feedback":r.feedback})};
 if context.to_string().chars().count()>80000{return Err("本次材料超过8万字，请选较短样文或摘取代表性片段；没有截断后发送".into());}Ok(context)
}

// Explanatory quotes are validated against the frozen selected samples, never the live catalogue.
fn analysis_evidence(result:&Value,context:&Value)->Value {
 let mut analysis=result.clone();
 let mut examples=Vec::new();
 let mut invalid=false;
 for e in result["examples"].as_array().into_iter().flatten().take(6) {
  let quote=e["quote"].as_str().unwrap_or("").trim();
  let explanation=e["explanation"].as_str().unwrap_or("").trim();
  let sample=context["samples"].as_array().into_iter().flatten().find(|s|s["id"].as_str().is_some()&&s["id"]==e["sampleId"]);
  if quote.is_empty()||quote.chars().count()>160||explanation.is_empty()||explanation.chars().count()>600 {invalid=true;continue;}
  if let Some(s)=sample.filter(|s|s["content"].as_str().unwrap_or("").contains(quote)) {
   examples.push(json!({"sampleId":s["id"],"sampleTitle":s["title"],"quote":quote,"explanation":explanation}));
  } else {invalid=true;}
 }
 let has_samples=context["samples"].as_array().is_some_and(|s|!s.is_empty());
 let note=if !has_samples {"本次没有样文，以下是按偏好或反馈给出的建议，不是从旧作中观察到的结论。"}else if examples.is_empty() {"这次未返回可核对的原文例子；先把分析当作建议，可以重新分析。"}else if invalid {"部分引用未能在当时勾选的原文中核对，已隐藏；以下仅保留匹配的引用。"}else {""};
 analysis["examples"]=json!(examples);
 analysis["evidenceNote"]=json!(note);
 analysis
}

fn finish(db:&mut Connection,project:&str,r:&Request,context:&Value,provider:&Value,result:Value)->Result<Value,String>{
 let (kind,title,content)=if r.kind=="analysis"{let rules=result["rules"].as_str().unwrap_or("").trim();if rules.is_empty()||rules.chars().count()>12000{return Err("模型未返回可编辑的文风规则，原始样文未改变，可重试".into());}for key in ["keep","improve","avoid"]{if !result[key].as_array().is_some_and(|a|a.len()<=30&&a.iter().all(Value::is_string)){return Err("文风分析缺少清晰的保留/优化/修正分组，请重试".into());}}("voice",result["title"].as_str().filter(|s|!s.trim().is_empty()).unwrap_or("文风候选"),rules)}else{let prose=result["prose"].as_str().unwrap_or("").trim();if prose.is_empty()||prose.chars().count()>5000{return Err("模型没有返回完整短篇试写，原文未改变，可重试".into());}("voice_trial","文风试写 · 不计入正文章节",prose)};
 let tx=db.transaction().map_err(|e|e.to_string())?;let existing:String=tx.query_row("SELECT result_id FROM cowrite_voice_runs WHERE id=?1 AND project_id=?2",params![r.request_id,project],|row|row.get(0)).map_err(|e|e.to_string())?;if !existing.is_empty(){return read(&tx,project,&existing);}
 let id=Uuid::new_v4().to_string();let metadata=json!({"voiceStudio":true,"purpose":if kind=="voice"{"rules"}else{"trial"},"requestId":r.request_id,"parentVersionId":r.rule_id,"sampleIds":r.sample_ids,"analysis":if kind=="voice"{analysis_evidence(&result,context)}else{Value::Null},"requestSnapshot":context,"provider":provider});insert(&tx,project,&id,kind,title,content,&metadata)?;
 tx.execute("UPDATE cowrite_voice_runs SET status='completed',result_id=?3,error='',updated_at=?4 WHERE id=?1 AND project_id=?2",params![r.request_id,project,id,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;let saved=read(&tx,project,&id)?;tx.commit().map_err(|e|e.to_string())?;Ok(saved)
}

#[tauri::command]pub async fn generate_voice(app:AppHandle,project_id:String,request:Request)->Result<Value,String>{
 let _guard=RequestGuard::acquire(&project_id)?;
 let (snapshot,provider)={let db=database(&app)?;ensure_state(&db,&project_id)?;
  let old:Option<(String,String,String)>=db.query_row("SELECT args_json,snapshot_json,result_id FROM cowrite_voice_runs WHERE id=?1 AND project_id=?2",params![request.request_id,project_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|e|e.to_string())?;
  let args=serde_json::to_string(&request).map_err(|e|e.to_string())?;
  if let Some((old_args,_,id))=&old{if old_args!=&args{return Err("重试内容已改变，请发起新的文风任务".into());}if !id.is_empty(){return read(&db,&project_id,id);}}
  let provider=selected_task_provider(&app,&db,if request.kind=="analysis"{"voice"}else{"drafting"})?.ok_or("请先配置文风分析或写作模型；不会用演示文字冒充分析结果")?;
  if provider.id!=request.provider_id{return Err("任务模型配置发生变化，请重新打开文风面板核对后再发送".into());}
  let p=json!({"id":provider.id,"label":provider.label,"model":provider.model,"protocol":provider.protocol,"baseUrl":provider.base_url});
  let snapshot=if let Some((_,raw,_))=old{let s:Value=serde_json::from_str(&raw).map_err(|_|"任务快照损坏")?;if s["provider"]!=p{return Err("模型配置与上次发送时不同，请重新发起任务".into());}s}else{let c=prepare(&db,&project_id,&request)?;json!({"context":c,"provider":p})};
  let now=chrono::Utc::now().to_rfc3339();let changed=db.execute("INSERT INTO cowrite_voice_runs(id,project_id,kind,args_json,snapshot_json,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,'running',?6,?6) ON CONFLICT(id) DO UPDATE SET status='running',error='',updated_at=excluded.updated_at WHERE cowrite_voice_runs.project_id=excluded.project_id AND cowrite_voice_runs.args_json=excluded.args_json",params![request.request_id,project_id,request.kind,args,snapshot.to_string(),now]).map_err(|e|e.to_string())?;if changed!=1{return Err("请求标识已被其他任务使用，请重新发起".into());}(snapshot,provider)};
 let result=async{let key=credential(&provider.id)?.get_password().map_err(|_|"无法读取模型密钥，请检查模型设置；样文和输入仍保留")?;let result=call_json_provider(&provider,&key,include_str!("voice_prompt.txt"),&snapshot["context"]).await?;let mut db=database(&app)?;finish(&mut db,&project_id,&request,&snapshot["context"],&snapshot["provider"],result)}.await;
 if let Err(error)=&result{let db=database(&app)?;db.execute("UPDATE cowrite_voice_runs SET status='failed',error=?3 WHERE id=?1 AND project_id=?2 AND status<>'completed'",params![request.request_id,project_id,error]).map_err(|e|e.to_string())?;}result
}

#[cfg(test)]
#[path = "voice_tests.rs"]
mod tests;
