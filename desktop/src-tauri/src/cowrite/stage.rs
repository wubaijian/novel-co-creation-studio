use super::*;
use rusqlite::OptionalExtension;

pub fn init(db:&Connection)->Result<(),String>{db.execute_batch("CREATE TABLE IF NOT EXISTS cowrite_stage_volumes(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,start_id TEXT NOT NULL,end_id TEXT NOT NULL,title TEXT NOT NULL,active INTEGER NOT NULL DEFAULT 1,created_at TEXT NOT NULL,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
CREATE TABLE IF NOT EXISTS cowrite_stage_reviews(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,scope_key TEXT NOT NULL,snapshot_json TEXT NOT NULL,opinions_json TEXT NOT NULL DEFAULT '[]',status TEXT NOT NULL,result_json TEXT NOT NULL DEFAULT '{}',raw_text TEXT NOT NULL DEFAULT '',complete INTEGER NOT NULL DEFAULT 0,error TEXT NOT NULL DEFAULT '',provider TEXT NOT NULL DEFAULT '',model TEXT NOT NULL DEFAULT '',decision TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
CREATE INDEX IF NOT EXISTS cowrite_stage_project ON cowrite_stage_reviews(project_id,scope_key);
CREATE TABLE IF NOT EXISTS cowrite_stage_deferred(project_id TEXT NOT NULL,scope_key TEXT NOT NULL,snapshot_json TEXT NOT NULL,PRIMARY KEY(project_id,scope_key),FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);").map_err(|e|e.to_string())}

fn library(db:&Connection,project:&str)->Result<Value,String>{
 let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",[project],|r|r.get(0)).map_err(|e|e.to_string())?;if !exists{return Err("找不到这个故事".into());}
 let mut chapters=Vec::new();
 for mut c in chapters::list(db,project)?{let id=c["usedId"].as_str().unwrap_or("");let draft=if id.is_empty(){None}else{Some(versions::read_draft(db,project,id)?)};
  if let Some((title,content,_))=draft{if !content.trim().is_empty(){c["content"]=json!(content);c["draftTitle"]=json!(title);c["ready"]=json!(true);}}
  if c["ready"]!=true{c["ready"]=json!(false);}chapters.push(c);
 }
 let all=sources(db,project)?;let mut basis=context::formal_basis(&all).as_array().cloned().unwrap_or_default();
 // Candidate outlines remain explicitly tentative, never mandatory plot obligations.
 basis.extend(all.into_iter().filter(|s|s["kind"]=="outline"&&context::authority(s)=="candidate"));
 for n in history::notes(db,project)?.into_iter().filter(|n|n["status"]=="active"&&(n["scope"]=="book"||n["scope"]=="chapter")){
  basis.push(json!({"sourceKey":format!("note:{}",n["id"].as_str().unwrap_or("")),"title":"目前沿用的作者要求（非正式设定）","content":n["content"],"authority":"author_requirement","chapterId":if n["scope"]=="chapter"{n["chapterId"].clone()}else{json!("")},"revision":n["revision"]}));
 }
 basis.sort_by_key(|s|s["sourceKey"].as_str().unwrap_or("").to_string());
 let mut stmt=db.prepare("SELECT id,start_id,end_id,title,active FROM cowrite_stage_volumes WHERE project_id=?1 ORDER BY rowid").map_err(|e|e.to_string())?;
 let volumes=stmt.query_map([project],|r|Ok(json!({"key":format!("volume:{}",r.get::<_,String>(0)?),"kind":"volume","startId":r.get::<_,String>(1)?,"endId":r.get::<_,String>(2)?,"title":r.get::<_,String>(3)?,"active":r.get::<_,i64>(4)?==1}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 Ok(json!({"chapters":chapters,"sources":basis,"volumes":volumes}))
}
fn range(lib:&Value,start:&str,end:&str)->Result<Vec<Value>,String>{
 let all=lib["chapters"].as_array().ok_or("章节列表无法读取")?;
 let a=all.iter().position(|c|c["id"]==start).ok_or("起始章节已不存在")?;
 let b=all.iter().position(|c|c["id"]==end).ok_or("结束章节已不存在")?;
 if a>b{return Err("结束章节不能在起始章节前面".into());}
 let rows=all[a..=b].to_vec();
 if rows.iter().any(|c|c["ready"]!=true)||rows.len() as i64!=rows.last().unwrap()["number"].as_i64().unwrap()-rows[0]["number"].as_i64().unwrap()+1{return Err("范围中有空章、缺章或未采用的章节，请先采用各章的一份工作稿；不需要定稿。".into());}Ok(rows)
}
fn scopes(lib:&Value)->Vec<Value>{
 let all=lib["chapters"].as_array().unwrap();let mut groups=std::collections::BTreeMap::<i64,Vec<&Value>>::new();
 for c in all{let n=c["number"].as_i64().unwrap_or(0);if n>0{groups.entry((n-1)/5).or_default().push(c);}}
 let mut result=Vec::new();
 for (group,rows) in groups{if rows.len()==5&&rows.iter().enumerate().all(|(i,c)|c["number"]==group*5+i as i64+1&&c["ready"]==true){
  result.push(json!({"key":format!("five:{}:{}",rows[0]["id"].as_str().unwrap(),rows[4]["id"].as_str().unwrap()),"kind":"five","title":format!("第{}—{}章回看",group*5+1,group*5+5),"startId":rows[0]["id"],"endId":rows[4]["id"],"active":true}));
 }}
 result.extend(lib["volumes"].as_array().unwrap().iter().cloned());result
}
fn material(lib:&Value,scope:&Value)->Result<Value,String>{
 if scope["active"]!=true{return Err("这份卷末标记已经撤回，历史结果仍保留。".into());}
 let chapters=range(lib,scope["startId"].as_str().unwrap_or(""),scope["endId"].as_str().unwrap_or(""))?;
 let basis:Vec<_>=lib["sources"].as_array().unwrap().iter().filter(|s|s["chapterId"].as_str().unwrap_or("").is_empty()||chapters.iter().any(|c|c["id"]==s["chapterId"])).cloned().collect();
 Ok(json!({"schemaVersion":1,"scope":scope,"chapters":chapters.iter().map(|c|json!({"chapterId":c["id"],"number":c["number"],"artifactId":c["usedId"],"title":c["draftTitle"],"content":c["content"]})).collect::<Vec<_>>(),"sources":basis}))
}
fn snapshot(db:&Connection,project:&str,key:&str)->Result<Value,String>{let lib=library(db,project)?;let scope=scopes(&lib).into_iter().find(|s|s["key"]==key).ok_or("这组章节暂未满足回看条件，请重新载入。")?;material(&lib,&scope)}
fn history(db:&Connection,project:&str,key:Option<&str>)->Result<Vec<Value>,String>{
 let mut stmt=db.prepare("SELECT id,scope_key,snapshot_json,result_json,status,error,raw_text,complete,provider,model,decision,created_at,updated_at FROM cowrite_stage_reviews WHERE project_id=?1 AND (?2 IS NULL OR scope_key=?2) ORDER BY rowid DESC").map_err(|e|e.to_string())?;
 let rows=stmt.query_map(params![project,key],|r|{let snap:String=r.get(2)?;let result:String=r.get(3)?;let status:String=r.get(4)?;let raw:String=r.get(6)?;Ok(json!({"id":r.get::<_,String>(0)?,"key":r.get::<_,String>(1)?,"snapshot":serde_json::from_str::<Value>(&snap).unwrap_or(Value::Null),"result":serde_json::from_str::<Value>(&result).unwrap_or(Value::Null),"status":status,"error":r.get::<_,String>(5)?,"rawText":raw,"recoverable":status!="completed"&&!raw.trim().is_empty()&&r.get::<_,i64>(7)?==1,"provider":r.get::<_,String>(8)?,"model":r.get::<_,String>(9)?,"decision":r.get::<_,String>(10)?,"createdAt":r.get::<_,String>(11)?,"updatedAt":r.get::<_,String>(12)?}))}).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string());rows
}
fn report(db:&Connection,project:&str)->Result<Value,String>{
 let lib=library(db,project)?;let history=history(db,project,None)?;let mut rows=Vec::new();
 for mut scope in scopes(&lib).into_iter().filter(|s|s["active"]==true){
  let snap=material(&lib,&scope);let last=history.iter().find(|r|r["key"]==scope["key"]&&r["status"]=="completed"&&snap.as_ref().is_ok_and(|s|*s==r["snapshot"])).or_else(||history.iter().find(|r|r["key"]==scope["key"]&&r["status"]=="completed"));
  let key=scope["key"].as_str().unwrap();let deferred:Option<String>=db.query_row("SELECT snapshot_json FROM cowrite_stage_deferred WHERE project_id=?1 AND scope_key=?2",params![project,key],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
  let covered=if scope["kind"]=="five"{snap.as_ref().ok().and_then(|s|history.iter().find(|r|{
   if r["status"]!="completed"||r["snapshot"]["scope"]["kind"]!="volume"{return false;}
   let volume=lib["volumes"].as_array().unwrap().iter().find(|v|v["key"]==r["key"]&&v["active"]==true);
   volume.is_some_and(|v|material(&lib,v).is_ok_and(|m|m==r["snapshot"]))&&["chapters","sources"].iter().all(|field|s[*field].as_array().is_some_and(|items|items.iter().all(|item|r["snapshot"][*field].as_array().is_some_and(|old|old.contains(item)))))
  }))}else{None};
  let status=match &snap{Err(_)=>"unavailable",Ok(s) if deferred.as_deref()==Some(s.to_string().as_str())=>"deferred",Ok(s) if last.is_some_and(|r|r["snapshot"]==*s)=>"reviewed",Ok(_) if covered.is_some()=>"covered",Ok(_) if last.is_some()=>"changed",Ok(_)=>"due"};
  scope["status"]=json!(status);scope["error"]=json!(snap.err());scope["lastReviewId"]=last.map(|r|r["id"].clone()).unwrap_or(Value::Null);scope["coveredKey"]=covered.map(|r|r["key"].clone()).unwrap_or(Value::Null);scope["coveredId"]=covered.map(|r|r["id"].clone()).unwrap_or(Value::Null);rows.push(scope);
 }
 let due=rows.iter().filter(|r|r["status"]=="due"||r["status"]=="changed").count();
 let archive:Vec<_>=history.iter().take(30).map(|r|json!({"id":r["id"],"key":r["key"],"title":r["snapshot"]["scope"]["title"],"status":r["status"],"decision":r["decision"],"createdAt":r["createdAt"]})).collect();
 Ok(json!({"dueCount":due,"usedCount":lib["chapters"].as_array().unwrap().iter().filter(|c|c["ready"]==true).count(),"chapters":lib["chapters"].as_array().unwrap().iter().map(|c|json!({"id":c["id"],"number":c["number"],"title":c["draftTitle"],"ready":c["ready"]})).collect::<Vec<_>>(),"scopes":rows,"history":archive}))
}
fn preview(db:&Connection,project:&str,key:&str,review_id:&str)->Result<Value,String>{
 let current=snapshot(db,project,key);let history=history(db,project,Some(key))?;
 let chosen=if review_id.is_empty(){history.iter().find(|r|r["status"]=="completed"&&current.as_ref().is_ok_and(|s|*s==r["snapshot"])).or_else(||history.iter().find(|r|r["status"]=="completed"))}else{Some(history.iter().find(|r|r["id"]==review_id).ok_or("找不到当前故事中的这次回看")?)};
 let review=chosen.map(|r|{let mut row=r.clone();row["stale"]=json!(current.as_ref().map_or(true,|s|*s!=r["snapshot"]));row});
 if current.is_err()&&history.is_empty(){return Err(current.unwrap_err());}
 let title=current.as_ref().ok().map(|s|s["scope"]["title"].clone()).or_else(||chosen.map(|r|r["snapshot"]["scope"]["title"].clone()));
 let attempts:Vec<_>=history.iter().take(8).map(|r|json!({"id":r["id"],"status":r["status"],"error":r["error"],"rawText":r["rawText"],"recoverable":r["recoverable"],"createdAt":r["createdAt"]})).collect();
 Ok(json!({"key":key,"title":title,"snapshot":current.as_ref().ok().map(Value::to_string),"unavailable":current.err(),"review":review,"attempts":attempts,"coverage":"只读取下方所列章节的已采用工作稿全文，参考现行正式设定、未撤回的大纲（候选计划单独标记）及目前沿用的全书/本章要求。不会把全部旧对话、范围外正文或AI写作建议当作已核实依据。不保证找出所有问题；5章是回看周期，不是高潮周期。"}))
}
fn save_volume(db:&Connection,project:&str,id:&str,start:&str,end:&str,title:&str)->Result<Value,String>{
 if Uuid::parse_str(id).is_err()||title.trim().is_empty()||title.chars().count()>80{return Err("卷末标记名称需在80字以内".into());}
 let lib=library(db,project)?;let rows=range(&lib,start,end)?;
 let existing:Option<(String,String,String,String)>=db.query_row("SELECT project_id,start_id,end_id,title FROM cowrite_stage_volumes WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(|e|e.to_string())?;
 if let Some((p,a,b,t))=existing{if p==project&&a==start&&b==end&&t==title.trim(){return report(db,project);}return Err("标记请求已使用，请重新载入".into());}
 for volume in lib["volumes"].as_array().unwrap().iter().filter(|v|v["active"]==true){
  if volume["startId"]==start&&volume["endId"]==end{return report(db,project);}
  if let Ok(other)=range(&lib,volume["startId"].as_str().unwrap(),volume["endId"].as_str().unwrap()){if other.iter().any(|a|rows.iter().any(|b|a["id"]==b["id"])){return Err("这段范围与已有卷末标记重叠。请先撤回选错的标记，再选择范围；旧检查保留。".into());}}
 }
 db.execute("INSERT INTO cowrite_stage_volumes(id,project_id,start_id,end_id,title,created_at) VALUES(?1,?2,?3,?4,?5,?6)",params![id,project,start,end,title.trim(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;report(db,project)
}
fn defer(db:&Connection,project:&str,key:&str,expected:&str,later:bool)->Result<(),String>{
 if snapshot(db,project,key)?.to_string()!=expected{return Err("章节或资料已变化，请重新载入后操作。".into());}
 if later{db.execute("INSERT INTO cowrite_stage_deferred VALUES(?1,?2,?3) ON CONFLICT(project_id,scope_key) DO UPDATE SET snapshot_json=excluded.snapshot_json",params![project,key,expected]).map_err(|e|e.to_string())?;}else{db.execute("DELETE FROM cowrite_stage_deferred WHERE project_id=?1 AND scope_key=?2",params![project,key]).map_err(|e|e.to_string())?;}Ok(())
}

#[tauri::command]pub fn load_stage_progress(app:AppHandle,project_id:String)->Result<Value,String>{report(&database(&app)?,&project_id)}
#[tauri::command]pub fn load_stage_review(app:AppHandle,project_id:String,scope_key:String,review_id:String)->Result<Value,String>{preview(&database(&app)?,&project_id,&scope_key,&review_id)}
#[tauri::command]pub fn mark_stage_volume(app:AppHandle,project_id:String,request_id:String,start_id:String,end_id:String,title:String)->Result<Value,String>{let _guard=RequestGuard::acquire(&project_id)?;save_volume(&database(&app)?,&project_id,&request_id,&start_id,&end_id,&title)}
#[tauri::command]pub fn defer_stage_review(app:AppHandle,project_id:String,scope_key:String,expected_snapshot:String,later:bool)->Result<(),String>{let _guard=RequestGuard::acquire(&project_id)?;defer(&database(&app)?,&project_id,&scope_key,&expected_snapshot,later)}
#[tauri::command]pub fn withdraw_stage_volume(app:AppHandle,project_id:String,scope_key:String)->Result<(),String>{let _guard=RequestGuard::acquire(&project_id)?;let id=scope_key.strip_prefix("volume:").ok_or("只能撤回作者手动标记的卷末")?;let db=database(&app)?;let n=db.execute("UPDATE cowrite_stage_volumes SET active=0 WHERE id=?1 AND project_id=?2",params![id,project_id]).map_err(|e|e.to_string())?;if n!=1{return Err("找不到这份卷末标记".into());}Ok(())}

pub mod review;
#[cfg(test)] mod tests;
