//! Version-bound observations from prose, never destructive updates to author canon.
use super::*;
use rusqlite::OptionalExtension;
pub mod extraction;
#[cfg(test)] mod tests;

pub fn init(db:&Connection)->Result<(),String>{db.execute_batch("CREATE TABLE IF NOT EXISTS prose_preferences(project_id TEXT PRIMARY KEY,enabled INTEGER NOT NULL DEFAULT 0);
 CREATE TABLE IF NOT EXISTS prose_runs(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,artifact_id TEXT NOT NULL,snapshot TEXT NOT NULL,basis TEXT NOT NULL,status TEXT NOT NULL,result TEXT NOT NULL DEFAULT '{}',raw TEXT NOT NULL DEFAULT '',error TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL);
 CREATE INDEX IF NOT EXISTS prose_run_lookup ON prose_runs(project_id,artifact_id);
 CREATE TABLE IF NOT EXISTS prose_decisions(fact_id TEXT PRIMARY KEY,project_id TEXT NOT NULL,decision TEXT NOT NULL,value TEXT NOT NULL,target_id TEXT NOT NULL,basis TEXT NOT NULL,updated_at TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS prose_entities(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,kind TEXT NOT NULL,name TEXT NOT NULL,profile_id TEXT NOT NULL DEFAULT '',UNIQUE(project_id,kind,name));").map_err(|e|e.to_string())}

fn enabled(db:&Connection,p:&str)->bool{db.query_row("SELECT enabled FROM prose_preferences WHERE project_id=?1",[p],|r|r.get::<_,bool>(0)).unwrap_or(false)}
fn formal(db:&Connection,p:&str)->Result<String,String>{
 // Do not include prose-derived records in their own validation basis.
 let rows:Vec<_>=context::catalogue(db,p)?.into_iter().filter(|s|s["kind"]!="prose_record"&&s["authority"]=="confirmed"&&s["kind"]!="voice").collect();
 Ok(context::formal_basis(&rows).to_string())
}
fn adopted(db:&Connection,p:&str,a:&str)->Result<bool,String>{db.query_row("SELECT EXISTS(SELECT 1 FROM cowrite_chapter_usage u JOIN cowrite_chapters c ON c.id=u.chapter_id WHERE c.project_id=?1 AND u.artifact_id=?2 UNION ALL SELECT 1 FROM cowrite_heads h WHERE h.project_id=?1 AND h.adopted_id=?2 AND NOT EXISTS(SELECT 1 FROM cowrite_chapter_drafts WHERE artifact_id=?2))",params![p,a],|r|r.get(0)).map_err(|e|e.to_string())}

fn identities(db:&Connection,p:&str)->Result<Vec<Value>,String>{
 let mut out=naming::list(db,p)?;
 let mut stmt=db.prepare("SELECT id,kind,name,profile_id FROM prose_entities WHERE project_id=?1 ORDER BY id").map_err(|e|e.to_string())?;
 let extra=stmt.query_map([p],|r|Ok(json!({"id":r.get::<_,String>(0)?,"kind":r.get::<_,String>(1)?,"name":r.get::<_,String>(2)?,"profileId":r.get::<_,String>(3)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 for row in &mut out{row["kind"]=json!("character");}
 out.extend(extra.into_iter().filter(|e|e["kind"]!="character"));Ok(out)
}
fn match_identity(names:&[Value],kind:&str,name:&str)->(String,bool){
 let exact:Vec<_>=names.iter().filter(|n|n["kind"]==kind&&(n["name"]==name||n["previousName"].as_str().is_some_and(|s|!s.is_empty()&&s==name))).collect();
 if exact.len()==1{return (exact[0]["id"].as_str().unwrap().into(),false);}
 let similar=names.iter().any(|n|n["kind"]==kind&&n["name"].as_str().is_some_and(|s|s.contains(name)||name.contains(s)));
 (String::new(),similar||exact.len()>1)
}

// Raw storage is immutable. Effective status is recomputed from current adoption,
// source text, and explicit review; switching versions never destroys observations.
fn records(db:&Connection,p:&str)->Result<Vec<Value>,String>{
 let mut stmt=db.prepare("SELECT r.id,r.artifact_id,r.snapshot,r.basis,r.result,r.created_at,a.title,a.content,a.status,EXISTS(SELECT 1 FROM prose_runs n WHERE n.project_id=r.project_id AND n.artifact_id=r.artifact_id AND n.status='completed' AND n.rowid>r.rowid) FROM prose_runs r LEFT JOIN artifacts a ON a.id=r.artifact_id AND a.project_id=r.project_id WHERE r.project_id=?1 AND r.status='completed' ORDER BY r.rowid DESC").map_err(|e|e.to_string())?;
 let runs=stmt.query_map([p],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,String>(5)?,r.get::<_,Option<String>>(6)?.unwrap_or_default(),r.get::<_,Option<String>>(7)?.unwrap_or_default(),r.get::<_,Option<String>>(8)?.unwrap_or_default(),r.get::<_,bool>(9)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 let mut out=Vec::new();let live_names=if runs.is_empty(){Vec::new()}else{identities(db,p)?};
 for (run,a,snapshot,basis,result,date,title,content,status,superseded) in runs{
  let valid=!superseded&&content==snapshot&&!matches!(status.as_str(),""|"trashed"|"rejected"|"deprecated");
  let adopted=valid&&adopted(db,p,&a)?;
  let result:Value=serde_json::from_str(&result).map_err(|_|"已存的正文资料无法读取")?;
  for (index,f) in result["facts"].as_array().into_iter().flatten().enumerate(){
   let id=format!("{run}:{index}");let mut f=f.clone();f["extractedValue"]=f["value"].clone();
   let d:Option<(String,String,String,String)>=db.query_row("SELECT decision,value,target_id,basis FROM prose_decisions WHERE fact_id=?1 AND project_id=?2",params![id,p],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(|e|e.to_string())?;
   let mut decision="auto".to_string();let mut checked_basis=basis.clone();
   if let Some((choice,value,target,dbasis))=d{decision=choice;f["value"]=json!(value);f["targetId"]=json!(target);checked_basis=dbasis;}
   let (matched,ambiguous)=match_identity(&live_names,f["kind"].as_str().unwrap_or(""),f["name"].as_str().unwrap_or(""));
   if f["targetId"].as_str().unwrap_or("").is_empty()&&!matched.is_empty(){f["targetId"]=json!(matched);}
   let invalid_target=f["targetId"].as_str().is_some_and(|id|!id.is_empty()&&!live_names.iter().any(|n|n["id"]==id&&n["kind"]==f["kind"]));
   let state=if decision=="ignored"{"ignored"}else if !valid{"outdated"}else if invalid_target||((f["needsReview"]==true||ambiguous)&&decision!="confirmed"){"pending"}else if adopted{"recorded"}else{"candidate"};
   f["id"]=json!(id);f["runId"]=json!(run);f["artifactId"]=json!(a);f["sourceTitle"]=json!(title);f["status"]=json!(state);f["decision"]=json!(decision);f["basis"]=json!(checked_basis);f["updatedAt"]=json!(date);out.push(f);
  }
 }Ok(out)
}

// Internal source listing avoids calling formal()/catalogue(), preventing recursion.
pub(super) fn source_rows(db:&Connection,p:&str)->Result<Vec<Value>,String>{
 let facts=records(db,p)?;
 let mut grouped:std::collections::BTreeMap<String,Value>=std::collections::BTreeMap::new();
 for f in facts.into_iter().filter(|f|f["status"]=="recorded"){
  let kind=f["kind"].as_str().unwrap_or("");let name=f["name"].as_str().unwrap_or("");let target=f["targetId"].as_str().unwrap_or("");
  let key=if target.is_empty(){format!("{kind}:{name}")}else{target.into()};
  let row=grouped.entry(key.clone()).or_insert_with(||json!({"id":key,"kind":"prose_record","title":format!("{name}｜正文资料"),"content":"","status":"recorded","section":if kind=="character"{format!("character_profile__{target}")}else{kind.into()},"updatedAt":"","evidence":"","facts":[]}));
  let line=format!("{}：{}（来源《{}》；{}）\n",f["field"].as_str().unwrap_or(""),f["value"].as_str().unwrap_or(""),f["sourceTitle"].as_str().unwrap_or(""),if f["decision"]=="confirmed"{"作者核对"}else{"AI提取，未逐条核对"});
  if !row["content"].as_str().unwrap().contains(&line){row["content"]=json!(format!("{}{line}",row["content"].as_str().unwrap()));}
  row["updatedAt"]=f["updatedAt"].clone();row["facts"].as_array_mut().unwrap().push(f);
 }
 Ok(grouped.into_values().collect())
}

pub(super) fn filter_basis(rows:&mut Vec<Value>,basis:&str){
 for s in rows.iter_mut().filter(|s|s["kind"]=="prose_record"){
  let facts:Vec<_>=s["facts"].as_array().into_iter().flatten().filter(|f|f["basis"]==basis).cloned().collect();
  s["content"]=json!(facts.iter().map(|f|format!("{}：{}（来源《{}》；{}）",f["field"].as_str().unwrap_or(""),f["value"].as_str().unwrap_or(""),f["sourceTitle"].as_str().unwrap_or(""),if f["decision"]=="confirmed"{"作者核对"}else{"AI提取，未逐条核对"})).collect::<Vec<_>>().join("\n"));s["facts"]=json!(facts);
 }
 rows.retain(|s|s["kind"]!="prose_record"||!s["content"].as_str().unwrap_or("").is_empty());
}

pub(super) fn current_candidates(db:&Connection,p:&str,a:&str)->Result<Value,String>{
 let basis=formal(db,p)?;Ok(json!(records(db,p)?.into_iter().filter(|f|f["artifactId"]==a&&f["status"]=="candidate"&&f["basis"]==basis).collect::<Vec<_>>()))
}

fn preview(db:&Connection,p:&str,a:&str)->Result<Value,String>{
 let (title,content,_)=versions::read_draft(db,p,a)?;let basis=formal(db,p)?;let names=identities(db,p)?;
 let mut all=records(db,p)?;
 for f in &mut all{if f["status"]!="ignored"&&f["status"]!="outdated"&&f["basis"]!=basis{f["status"]=json!("pending");f["concern"]=json!("正式设定已变化，请重新核对这条资料；不会继续自动沿用。");}}
 let mut stmt=db.prepare("SELECT id,artifact_id,status,error,raw,result,snapshot FROM prose_runs WHERE project_id=?1 AND artifact_id=?2 ORDER BY rowid DESC LIMIT 5").map_err(|e|e.to_string())?;
 let runs=stmt.query_map(params![p,a],|r|Ok(json!({"id":r.get::<_,String>(0)?,"artifactId":r.get::<_,String>(1)?,"status":r.get::<_,String>(2)?,"error":r.get::<_,String>(3)?,"raw":r.get::<_,String>(4)?,"result":serde_json::from_str::<Value>(&r.get::<_,String>(5)?).unwrap_or(json!({})),"stale":r.get::<_,String>(6)?!=content}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 let mut stmt=db.prepare("SELECT a.id,a.title,COALESCE(c.number,0) FROM artifacts a LEFT JOIN cowrite_chapter_drafts d ON d.artifact_id=a.id LEFT JOIN cowrite_chapters c ON c.id=d.chapter_id AND c.project_id=a.project_id WHERE a.project_id=?1 AND a.kind='chapter' AND a.status NOT IN ('trashed','rejected','deprecated') ORDER BY COALESCE(c.number,0),a.created_at DESC").map_err(|e|e.to_string())?;
 let drafts=stmt.query_map([p],|r|Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"number":r.get::<_,i64>(2)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 Ok(json!({"artifactId":a,"title":title,"content":content,"basis":basis,"enabled":enabled(db,p),"adopted":adopted(db,p,a)?,"facts":all,"identities":names,"runs":runs,"drafts":drafts}))
}

fn register_entities(db:&Connection,p:&str)->Result<(),String>{
 let basis=formal(db,p)?;let mut names=identities(db,p)?;
 for f in records(db,p)?.into_iter().filter(|f|f["status"]=="recorded"&&f["basis"]==basis){
  let kind=f["kind"].as_str().unwrap();let name=f["name"].as_str().unwrap();let target=f["targetId"].as_str().unwrap_or("");
  let (matched,uncertain)=match_identity(&names,kind,name);
  if uncertain&&target.is_empty(){continue;}
  let id=if !target.is_empty(){target.to_string()}else if !matched.is_empty(){matched}else{Uuid::new_v4().to_string()};
  if kind=="character"{
   let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM character_profiles WHERE id=?1 AND project_id=?2)",params![id,p],|r|r.get(0)).map_err(|e|e.to_string())?;
   if !exists{let collision:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM character_profiles WHERE project_id=?1 AND name=?2)",params![p,name],|r|r.get(0)).map_err(|e|e.to_string())?;if collision{continue;}
    let now=chrono::Utc::now().to_rfc3339();db.execute("INSERT INTO character_profiles(id,project_id,name,role,status,created_at,updated_at) VALUES(?1,?2,?3,'character','active',?4,?4)",params![id,p,name,now]).map_err(|e|e.to_string())?;
   }
  }
  db.execute("INSERT OR IGNORE INTO prose_entities(id,project_id,kind,name,profile_id) VALUES(?1,?2,?3,?4,?5)",params![id,p,kind,name,if kind=="character"{&id}else{""}]).map_err(|e|e.to_string())?;
  if !names.iter().any(|n|n["id"]==id){names.push(json!({"id":id,"kind":kind,"name":name}));}
 }Ok(())
}

#[derive(Deserialize)]#[serde(rename_all="camelCase")]
pub struct Decision{fact_id:String,decision:String,value:String,target_id:String,expected_basis:String,expected_content:String}
fn decide(db:&mut Connection,p:&str,a:&str,d:Decision)->Result<(),String>{
 let tx=db.transaction().map_err(|e|e.to_string())?;let view=preview(&tx,p,a)?;
 if view["basis"]!=d.expected_basis||view["content"]!=d.expected_content{return Err("正文或正式设定已变化，请重新载入后核对。没有覆盖资料。".into());}
 let f=view["facts"].as_array().unwrap().iter().find(|f|f["id"]==d.fact_id&&f["artifactId"]==a).ok_or("这条资料不属于所选稿件")?;
 if !matches!(d.decision.as_str(),"confirmed"|"ignored"){return Err("未知资料操作".into());}
 if d.decision=="confirmed"&&(d.value.trim().is_empty()||d.value.chars().count()>600||f["status"]=="outdated"){return Err("请填写简短事实；过期资料只能保留历史或忽略，不能直接沿用".into());}
 if !d.target_id.is_empty()&&!view["identities"].as_array().unwrap().iter().any(|n|n["id"]==d.target_id&&n["kind"]==f["kind"]){return Err("关联对象不属于本书或分类不符".into());}
 let now=chrono::Utc::now().to_rfc3339();tx.execute("INSERT INTO prose_decisions VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(fact_id) DO UPDATE SET decision=excluded.decision,value=excluded.value,target_id=excluded.target_id,basis=excluded.basis,updated_at=excluded.updated_at",params![d.fact_id,p,d.decision,d.value.trim(),d.target_id,d.expected_basis,now]).map_err(|e|e.to_string())?;
 register_entities(&tx,p)?;tx.execute("UPDATE cowrite_state SET revision=revision+1 WHERE project_id=?1",[p]).map_err(|e|e.to_string())?;
 tx.commit().map_err(|e|e.to_string())
}

#[tauri::command]pub fn load_prose_records(app:AppHandle,project_id:String,artifact_id:String)->Result<Value,String>{preview(&database(&app)?,&project_id,&artifact_id)}
#[tauri::command]pub fn set_prose_auto(app:AppHandle,project_id:String,enabled:bool)->Result<(),String>{let db=database(&app)?;ensure_state(&db,&project_id)?;db.execute("INSERT INTO prose_preferences VALUES(?1,?2) ON CONFLICT(project_id) DO UPDATE SET enabled=excluded.enabled",params![project_id,enabled]).map_err(|e|e.to_string())?;Ok(())}
#[tauri::command]pub fn decide_prose_record(app:AppHandle,project_id:String,artifact_id:String,decision:Decision)->Result<(),String>{decide(&mut database(&app)?,&project_id,&artifact_id,decision)}
pub use extraction::after_save;
pub(super) fn after_adopt(db:&Connection,p:&str){if let Err(e)=register_entities(db,p){log::warn!("正文资料建档未完成：{e}");}}
