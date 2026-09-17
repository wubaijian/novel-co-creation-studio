use super::*;
use rusqlite::OptionalExtension;

pub fn init(db:&Connection)->Result<(),String>{db.execute_batch("CREATE TABLE IF NOT EXISTS cowrite_chapter_summaries(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,artifact_id TEXT NOT NULL,content_snapshot TEXT NOT NULL,basis_json TEXT NOT NULL,status TEXT NOT NULL,result_json TEXT NOT NULL DEFAULT '{}',raw_text TEXT NOT NULL DEFAULT '',error TEXT NOT NULL DEFAULT '',provider TEXT NOT NULL DEFAULT '',model TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);CREATE INDEX IF NOT EXISTS cowrite_summary_artifact ON cowrite_chapter_summaries(project_id,artifact_id);CREATE TABLE IF NOT EXISTS cowrite_summary_receipts(id TEXT PRIMARY KEY,complete INTEGER NOT NULL DEFAULT 0);").map_err(|e|e.to_string())}

pub(super) fn basis(db:&Connection,project:&str,artifact:&str)->Result<Value,String>{
 let mut rows=context::formal_basis(&sources(db,project)?).as_array().cloned().unwrap_or_default();
 let chapter:String=db.query_row("SELECT c.id FROM cowrite_chapters c JOIN cowrite_chapter_drafts d ON d.chapter_id=c.id WHERE c.project_id=?1 AND d.artifact_id=?2",params![project,artifact],|r|r.get(0)).optional().map_err(|e|e.to_string())?.unwrap_or_default();
 let notes=history::notes(db,project)?;
 for n in history::active_notes(db,project,&chapter)?{rows.push(json!({"sourceKey":format!("note:{}",n["id"].as_str().unwrap_or("")),"title":"目前沿用的讨论要求（非正式设定）","content":n["content"],"authority":"author_requirement","revision":n["revision"]}));}
 let request:Option<(String,String)>=db.query_row("SELECT t.input,r.scope_json FROM artifacts a JOIN cowrite_turns t ON t.id=json_extract(a.metadata_json,'$.requestId') AND t.project_id=a.project_id JOIN cowrite_requests r ON r.id=t.id WHERE a.id=?1 AND a.project_id=?2",params![artifact,project],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
 if let Some((input,raw))=request{
  rows.push(json!({"sourceKey":"draft_request","title":"生成这版时的历史要求（不覆盖后来的修正）","content":input,"authority":"historical_author_statement"}));
  let scope:Value=serde_json::from_str(&raw).map_err(|_|"原稿生成依据无法读取")?;
  for (i,f) in scope["revisionFeedback"].as_array().into_iter().flatten().enumerate(){if notes.iter().any(|n|n["turnId"]==f["id"]){continue;}rows.push(json!({"sourceKey":format!("feedback:{i}"),"title":"生成这版时勾选的历史意见","content":f["input"],"authority":"historical_author_statement"}));}
 }
 // Context only: recent original statements do not become confirmed canon.
 let mut stmt=db.prepare("SELECT t.id,t.input,t.created_at FROM cowrite_turns t JOIN cowrite_requests r ON r.id=t.id WHERE t.project_id=?1 AND t.status='completed' AND ((r.base_id=?2 AND COALESCE(json_extract(r.scope_json,'$.chapter.id'),'')=?3) OR json_extract(r.scope_json,'$.discussionArea')='book' OR json_extract(r.scope_json,'$.requirementScope')='book') ORDER BY t.rowid DESC LIMIT 40").map_err(|e|e.to_string())?;
 let recent=stmt.query_map(params![project,artifact,chapter],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 for (id,content,date) in recent.into_iter().rev(){
  let content=if let Some(n)=notes.iter().find(|n|n["turnId"]==id){if n["status"]=="withdrawn"||n["scope"]=="book"||n["scope"]=="chapter"{continue;}n["content"].as_str().unwrap_or("").to_string()}else{content};
  rows.push(json!({"sourceKey":format!("recent:{id}"),"title":"近期作者意见（结合日期和语境，不等于确认；编辑后的记要优先）","content":content,"authority":"recent_author_statement","createdAt":date}));
 }
 rows.sort_by_key(|r|r["sourceKey"].as_str().unwrap_or("").to_string());Ok(json!(rows))
}
fn legacy_recoverable(error:&str)->bool{["总结引用的句子不在这版正文中","偏离提示的设定引文不匹配","偏离提示引用了未发送的设定","章节总结过长或为空","总结缺少原文依据","总结的对照结果无法读取","总结的不明确事项"].iter().any(|s|error.starts_with(s))}

fn preview(db:&Connection,project:&str,artifact:&str)->Result<Value,String>{
 let(title,content,_)=versions::read_draft(db,project,artifact)?;let current_basis=basis(db,project,artifact)?;
 let row:Option<(String,String,String,String,String,String)>=db.query_row("SELECT id,content_snapshot,basis_json,result_json,provider,model FROM cowrite_chapter_summaries WHERE project_id=?1 AND artifact_id=?2 AND status='completed' ORDER BY rowid DESC LIMIT 1",params![project,artifact],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).optional().map_err(|e|e.to_string())?;
 let summary=if let Some((id,old,basis_raw,result,provider,model))=row{let result:Value=serde_json::from_str(&result).map_err(|_|"保存的章节总结无法读取")?;Some(json!({"id":id,"legacy":result["schemaVersion"]!=2,"result":result,"staleText":old!=content,"staleBasis":basis_raw!=current_basis.to_string(),"provider":provider,"model":model}))}else{None};
 let mut stmt=db.prepare("SELECT s.id,s.status,s.error,s.raw_text,s.created_at,COALESCE(r.complete,0),s.content_snapshot,s.basis_json FROM cowrite_chapter_summaries s LEFT JOIN cowrite_summary_receipts r ON r.id=s.id WHERE project_id=?1 AND artifact_id=?2 ORDER BY s.rowid DESC LIMIT 8").map_err(|e|e.to_string())?;
 let attempts=stmt.query_map(params![project,artifact],|r|{let status:String=r.get(1)?;let error:String=r.get(2)?;let raw:String=r.get(3)?;Ok(json!({"id":r.get::<_,String>(0)?,"status":status,"error":error,"rawText":raw,"createdAt":r.get::<_,String>(4)?,"recoverable":status!="completed"&&!raw.is_empty()&&(r.get::<_,i64>(5)?==1||legacy_recoverable(&error)),"staleText":r.get::<_,String>(6)?!=content,"staleBasis":r.get::<_,String>(7)?!=current_basis.to_string()}))}).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 Ok(json!({"artifactId":artifact,"title":title,"content":content,"basis":current_basis.to_string(),"basisCount":current_basis.as_array().map_or(0,Vec::len),"summary":summary,"lastAttempt":attempts.first(),"attempts":attempts,"coverage":"读取这版完整正文、正式设定、目前沿用的讨论要求，以及最近40条针对这稿或全书的已完成讨论；旧稿生成要求单独标为历史。未确认讨论只作语境，不自动成为设定。未检查前面章节正文、文风和字数，也不保证涵盖全部旧对话。"}))
}
fn short(v:&Value,key:&str,max:usize)->Option<String>{v[key].as_str().filter(|s|!s.trim().is_empty()&&s.chars().count()<=max).map(str::to_owned)}
// Ignore whitespace only and return the original contiguous passage. Never stitch quotes.
fn quote(content:&str,needle:&str,max:usize)->Option<String>{
 if needle.trim().is_empty()||needle.chars().count()>max{return None;}if content.contains(needle){return Some(needle.to_owned());}
 let chars:Vec<(usize,char)>=content.char_indices().filter(|(_,c)|!c.is_whitespace()).collect();let wanted:Vec<char>=needle.chars().filter(|c|!c.is_whitespace()).collect();if wanted.is_empty()||wanted.len()>chars.len(){return None;}
 let start=chars.windows(wanted.len()).position(|w|w.iter().map(|(_,c)|*c).eq(wanted.iter().copied()))?;let end=chars[start+wanted.len()-1];Some(content[chars[start].0..end.0+end.1.len_utf8()].to_string())
}
fn fact(v:&Value,content:&str)->Option<Value>{Some(json!({"text":short(v,"text",250)?,"quote":quote(content,v["quote"].as_str()?,300)?}))}
fn validate(v:Value,content:&str,basis:&Value)->Result<Value,String>{
 let overview=short(&v,"overview",500).ok_or("没有收到可读的本章概括。原回复已保留，正文未改动。")?;let mut warnings:Vec<String>=Vec::new();let mut events=Vec::new();
 if let Some(items)=v["events"].as_array(){for row in items.iter().take(4){if let Some(f)=fact(row,content){events.push(f);}else{warnings.push("一条事件的文字或引用未通过检查，已略去；其他可用内容保留。".into());}}if items.len()>4{warnings.push("事件较多，只展示前四条中的可核对内容。".into());}}
 if events.is_empty(){warnings.push("本次未能提取可核对的关键事件；上方概括仍需结合正文阅读。".into());}
 let goal=fact(&v["goal"],content).unwrap_or_else(||{warnings.push("主角目标未能可靠概括，不等于正文没有写。".into());json!({"text":"本次未能可靠概括主角的目标，可结合正文核对。","quote":""})});
 let change=fact(&v["change"],content).unwrap_or_else(||{warnings.push("章末变化未能可靠概括，不等于正文没有写。".into());json!({"text":"本次未能可靠概括章末变化，可结合正文核对。","quote":""})});
 let mut alignment=Vec::new();
 if let Some(items)=v["alignment"].as_array(){for row in items.iter().take(3){let verified=(||->Option<Value>{
  let mut f=fact(row,content)?;let key=row["sourceKey"].as_str()?;let source=basis.as_array()?.iter().find(|s|s["sourceKey"]==key)?;let q=row["sourceQuote"].as_str()?;
  let(sq,field)=if let Some(q)=quote(source["content"].as_str().unwrap_or(""),q,600){(q,"content")}else{(quote(source["evidence"].as_str().unwrap_or(""),q,600)?,"evidence")};
  let kind=match row["kind"].as_str(){Some("conflict")=>"conflict",Some("consistent")=>"consistent",_=>"uncertain"};
  f["kind"]=json!(kind);f["sourceTitle"]=source["title"].clone();f["sourceKey"]=json!(key);f["sourceQuote"]=json!(sq);f["sourceField"]=json!(field);f["sourceAuthority"]=source["authority"].clone();Some(f)
 })();if let Some(f)=verified{alignment.push(f);}else{warnings.push("一条对照意见的正文或资料依据无法核对，未作为跑偏结论。".into());}}}else{warnings.push("模型没有给出可读的对照结果，暂不能判断是否跑偏。".into());}
 let mut unclear=Vec::new();let mut mysteries=Vec::new();let mut unclassified=Vec::new();
 if let Some(items)=v["unclear"].as_array(){for row in items.iter().take(3){if let Some(s)=row.as_str().filter(|s|!s.trim().is_empty()&&s.chars().count()<=300){unclassified.push(json!({"text":s,"quote":""}));continue;}if let Some(f)=fact(row,content){match row["kind"].as_str(){Some("mystery")=>mysteries.push(f),Some("confusion")=>unclear.push(f),_=>unclassified.push(f)}}else{warnings.push("一条阅读疑问缺少可核对依据，已略去，不据此要求补设定。".into());}}}else if !v["unclear"].is_null(){warnings.push("阅读疑问格式无法识别，其他总结保留。".into());}
 warnings.sort();warnings.dedup();let status=if basis.as_array().map_or(true,Vec::is_empty){"no_basis"}else if alignment.iter().any(|r|r["kind"]=="conflict"){"possible_deviation"}else if !warnings.is_empty()||!unclassified.is_empty()||alignment.iter().any(|r|r["kind"]=="uncertain"){"incomplete"}else if !unclear.is_empty(){"unclear"}else{"no_obvious_deviation"};
 Ok(json!({"schemaVersion":2,"overview":overview,"events":events,"goal":goal,"change":change,"alignment":alignment,"unclear":unclear,"mysteries":mysteries,"unclassified":unclassified,"warnings":warnings,"status":status}))
}
fn start(db:&Connection,project:&str,artifact:&str,id:&str,content:&str,basis:&str)->Result<Option<Value>,String>{
 let p=preview(db,project,artifact)?;if p["content"]!=content||p["basis"]!=basis{return Err("这版正文或对照依据已经变化，请重新载入后生成；不会分析过期内容".into());}
 let existing:Option<(String,String,String,String,String,String)>=db.query_row("SELECT project_id,artifact_id,content_snapshot,basis_json,status,result_json FROM cowrite_chapter_summaries WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).optional().map_err(|e|e.to_string())?;
 if let Some((p,a,c,b,status,result))=existing{if p!=project||a!=artifact||c!=content||b!=basis{return Err("总结请求不属于这版稿件，请重新打开".into());}if status=="completed"{return Ok(Some(serde_json::from_str(&result).map_err(|_|"总结结果无法读取")?));}return Err("上次尝试已保留，请重新载入后选择恢复已有回复或重新生成。".into());}
 let now=chrono::Utc::now().to_rfc3339();db.execute("INSERT INTO cowrite_chapter_summaries(id,project_id,artifact_id,content_snapshot,basis_json,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,'running',?6,?6)",params![id,project,artifact,content,basis,now]).map_err(|e|e.to_string())?;Ok(None)
}
fn finish(db:&Connection,id:&str,result:&Value)->Result<(),String>{let n=db.execute("UPDATE cowrite_chapter_summaries SET status='completed',result_json=?2,error='',updated_at=?3 WHERE id=?1 AND status='running'",params![id,result.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;if n!=1{return Err("总结状态已变化，请重新载入；正文未改动。".into());}Ok(())}
fn recover(db:&Connection,project:&str,artifact:&str,id:&str,new_id:&str)->Result<Value,String>{
 versions::read_draft(db,project,artifact)?;
 let(content,basis,raw,error,provider,model,complete):(String,String,String,String,String,String,i64)=db.query_row("SELECT s.content_snapshot,s.basis_json,s.raw_text,s.error,s.provider,s.model,COALESCE(r.complete,0) FROM cowrite_chapter_summaries s LEFT JOIN cowrite_summary_receipts r ON r.id=s.id WHERE s.id=?1 AND s.project_id=?2 AND s.artifact_id=?3",params![id,project,artifact],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?))).map_err(|_|"找不到这稿的原回复")?;
 if complete!=1&&!legacy_recoverable(&error){return Err("这份回复尚不能确认完整，不能当作完整总结恢复。原文保留。".into());}
 let existing:Option<String>=db.query_row("SELECT result_json FROM cowrite_chapter_summaries WHERE project_id=?1 AND artifact_id=?2 AND status='completed' AND json_extract(result_json,'$.recoveredFrom')=?3 ORDER BY rowid DESC LIMIT 1",params![project,artifact,id],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
 if let Some(raw)=existing{return serde_json::from_str(&raw).map_err(|_|"恢复结果无法读取".into());}
 let mut result=validate(replies::parse(&raw)?,&content,&serde_json::from_str(&basis).map_err(|_|"原对照资料无法读取")?)?;result["recoveredFrom"]=json!(id);let now=chrono::Utc::now().to_rfc3339();
 // Preserve the original failure and bind the recovery to its OLD snapshots.
 db.execute("INSERT INTO cowrite_chapter_summaries(id,project_id,artifact_id,content_snapshot,basis_json,status,result_json,raw_text,provider,model,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,'completed',?6,?7,?8,?9,?10,?10)",params![new_id,project,artifact,content,basis,result.to_string(),raw,provider,model,now]).map_err(|e|e.to_string())?;Ok(result)
}
#[tauri::command]pub fn load_chapter_summary(app:AppHandle,project_id:String,artifact_id:String)->Result<Value,String>{preview(&database(&app)?,&project_id,&artifact_id)}
#[tauri::command]pub fn recover_chapter_summary(app:AppHandle,project_id:String,artifact_id:String,summary_id:String,request_id:String)->Result<Value,String>{if Uuid::parse_str(&request_id).is_err(){return Err("恢复请求标识无效".into());}let _guard=RequestGuard::acquire(&project_id)?;recover(&database(&app)?,&project_id,&artifact_id,&summary_id,&request_id)}
#[tauri::command]pub async fn generate_chapter_summary(app:AppHandle,project_id:String,artifact_id:String,request_id:String,expected_content:String,expected_basis:String)->Result<Value,String>{
 if Uuid::parse_str(&request_id).is_err(){return Err("总结请求标识无效".into());}let _guard=RequestGuard::acquire(&project_id)?;let db=database(&app)?;
 if expected_content.trim().is_empty(){return Err("先有正文，才能总结本章讲了什么".into());}if expected_content.chars().count()+expected_basis.chars().count()>150000{return Err("正文与对照资料超过15万字，暂不能完整总结；没有截取部分冒充全章".into());}
 if let Some(r)=start(&db,&project_id,&artifact_id,&request_id,&expected_content,&expected_basis)?{return Ok(r);}drop(db);
 let result=async{
  let provider={let db=database(&app)?;selected_task_provider(&app,&db,"drafting")?.ok_or("请先配置写作模型；正文保持不变")?};let key=credential(&provider.id)?.get_password().map_err(|_|"无法读取模型密钥，请检查模型设置")?;let basis:Value=serde_json::from_str(&expected_basis).map_err(|_|"总结依据无法读取")?;
  let data=provider_response(&provider,&key,include_str!("summary_prompt.txt"),&json!({"draft":{"id":artifact_id,"content":expected_content},"basis":basis})).await?;
  let db=database(&app)?;db.execute("UPDATE cowrite_chapter_summaries SET raw_text=?2,provider=?3,model=?4 WHERE id=?1",params![request_id,replies::visible_text(&data),provider.label,provider.model]).map_err(|e|e.to_string())?;
  let readable=response_text(&data)?;db.execute("INSERT INTO cowrite_summary_receipts(id,complete) VALUES(?1,1)",[&request_id]).map_err(|e|e.to_string())?;
  let checked=validate(replies::parse(&readable)?,&expected_content,&basis)?;finish(&db,&request_id,&checked)?;Ok(checked)
 }.await;
 if let Err(error)=&result{database(&app)?.execute("UPDATE cowrite_chapter_summaries SET status='failed',error=?2,updated_at=?3 WHERE id=?1 AND status='running'",params![request_id,error,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;}result
}

#[cfg(test)]mod tests;
