use super::*;
use rusqlite::OptionalExtension;
mod dialogue;

pub fn init(db:&Connection)->Result<(),String>{db.execute_batch("CREATE TABLE IF NOT EXISTS brainstorm_cards(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,section TEXT NOT NULL,kind TEXT NOT NULL,title TEXT NOT NULL,content TEXT NOT NULL,relation TEXT NOT NULL,hook TEXT NOT NULL,risk TEXT NOT NULL,status TEXT NOT NULL,request_id TEXT NOT NULL,parent_id TEXT NOT NULL DEFAULT '',revision INTEGER NOT NULL DEFAULT 0,draft_id TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS brainstorm_scope ON brainstorm_cards(project_id,section);
CREATE TABLE IF NOT EXISTS brainstorm_requests(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,section TEXT NOT NULL,input_json TEXT NOT NULL,basis_json TEXT NOT NULL,status TEXT NOT NULL,raw_text TEXT NOT NULL DEFAULT '',error TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL);").map_err(|e|e.to_string())}
fn scope(db:&Connection,p:&str,s:&str)->Result<(),String>{
 let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",[p],|r|r.get(0)).map_err(|e|e.to_string())?;if !exists{return Err("小说项目不存在".into());}
 if let Some(id)=s.strip_prefix("outline:"){let valid:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM artifacts WHERE id=?1 AND project_id=?2 AND kind='outline' AND status NOT IN ('trashed','rejected','deprecated'))",params![id,p],|r|r.get(0)).map_err(|e|e.to_string())?;if !valid{return Err("大纲节点不属于本书或已移除".into());}}
 else {setting_section_label(s)?;if let Some(id)=s.strip_prefix("character_profile__"){let valid:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM character_profiles WHERE id=?1 AND project_id=?2 AND status='active')",params![id,p],|r|r.get(0)).map_err(|e|e.to_string())?;if !valid{return Err("人物不属于本书或已移除".into());}}}Ok(())
}
fn cards(db:&Connection,p:&str,s:&str)->Result<Vec<Value>,String>{scope(db,p,s)?;let mut q=db.prepare("SELECT id,kind,title,content,relation,hook,risk,status,parent_id,revision,draft_id,request_id FROM brainstorm_cards WHERE project_id=?1 AND section=?2 ORDER BY created_at DESC,rowid DESC").map_err(|e|e.to_string())?;let rows=q.query_map(params![p,s],|r|Ok(json!({"id":r.get::<_,String>(0)?,"kind":r.get::<_,String>(1)?,"title":r.get::<_,String>(2)?,"content":r.get::<_,String>(3)?,"relation":r.get::<_,String>(4)?,"hook":r.get::<_,String>(5)?,"risk":r.get::<_,String>(6)?,"status":r.get::<_,String>(7)?,"parentId":r.get::<_,String>(8)?,"revision":r.get::<_,i64>(9)?,"draftId":r.get::<_,String>(10)?,"requestId":r.get::<_,String>(11)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;Ok(rows)}
#[derive(Serialize,Deserialize,Clone)]#[serde(rename_all="camelCase")]
pub struct Generate {request_id:String,project_id:String,section:String,kind:String,mode:String,feedback:String,selected_ids:Vec<String>,target_id:String,expected_revision:i64}
fn validate(value:Value,count:usize)->Result<Vec<Value>,String>{
 let mut rows=value["cards"].as_array().cloned().ok_or("模型未返回方案卡；原候选保留")?;
 if rows.len()!=count{return Err(format!("模型需要返回 {count} 张完整方案卡，实际格式不完整；原候选保留"));}
 let mut titles=std::collections::HashSet::new();
 for c in &mut rows{
  if !c["conflict"].is_boolean(){return Err("模型未说明是否与正式设定冲突，暂不保存方案".into());}
  for (k,max) in [("title",100),("content",12000),("relation",1200),("hook",1200),("risk",1200)]{
   let v=c[k].as_str().unwrap_or("").trim();
   if v.is_empty()||v.chars().count()>max{return Err(format!("方案的 {k} 内容缺失或过长，原候选保留"));}
  }
  if !titles.insert(c["title"].as_str().unwrap().trim().to_string()){return Err("模型返回重复方案名，请重新构思；原候选保留".into());}
  if c["conflict"]==true{c["risk"]=json!(format!("【与正式设定冲突】{}",c["risk"].as_str().unwrap()));}
 }
 Ok(rows)
}
fn conversation(db:&Connection,p:&str,s:&str)->Result<Vec<Value>,String>{
 scope(db,p,s)?;
 let mut q=db.prepare("SELECT id,input_json,created_at,raw_text FROM brainstorm_requests WHERE project_id=?1 AND section=?2 AND status='completed' ORDER BY created_at DESC,rowid DESC LIMIT 20").map_err(|e|e.to_string())?;
 let records=q.query_map(params![p,s],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 let mut result=Vec::new();
 for (id,input,created_at,raw) in records.into_iter().rev(){
  let input:Value=serde_json::from_str(&input).map_err(|_|"构思记录无法读取，原文仍保留")?;
  let mut cq=db.prepare("SELECT title,content FROM brainstorm_cards WHERE request_id=?1 AND project_id=?2 AND section=?3 ORDER BY created_at,rowid").map_err(|e|e.to_string())?;
  let reply=cq.query_map(params![id,p,s],|r|Ok(json!({"title":r.get::<_,String>(0)?,"content":r.get::<_,String>(1)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  let meta=replies::parse(&raw).unwrap_or(json!({}));
  result.push(json!({"id":id,"feedback":input["feedback"].as_str().unwrap_or(""),"reply":reply,"createdAt":created_at,"summary":meta["summary"].as_str().unwrap_or(""),"question":meta["question"].as_str().unwrap_or("")}));
 }
 Ok(result)
}
#[tauri::command]pub fn load_brainstorm_conversation(app:AppHandle,project_id:String,section:String)->Result<Vec<Value>,String>{conversation(&database(&app)?,&project_id,&section)}
fn project_brief(db:&Connection,p:&str)->Result<Value,String>{
 db.query_row("SELECT title,initial_idea FROM projects WHERE id=?1",[p],|r|Ok(json!({"title":r.get::<_,String>(0)?,"initialIdea":r.get::<_,String>(1)?,"authority":"作者初始构想，若与后续正式确认不同，以正式内容为准"}))).map_err(|e|e.to_string())
}
fn basis(db:&Connection,p:&str,s:&str)->Result<Value,String>{
 scope(db,p,s)?;let formal=context::catalogue(db,p)?.into_iter().filter(|x|x["authority"]=="confirmed").collect::<Vec<_>>();
 let (table,column,target)=if let Some(id)=s.strip_prefix("outline:"){("outline","artifact_id",id)}else{("setting","section",s)};
 let mut q=db.prepare(&format!("SELECT m.role,m.content FROM {table}_messages m JOIN {table}_sessions s ON s.id=m.session_id WHERE s.project_id=?1 AND s.{column}=?2 ORDER BY m.created_at DESC,m.rowid DESC LIMIT 16")).map_err(|e|e.to_string())?;
 let discussion=q.query_map(params![p,target],|r|Ok(json!({"role":r.get::<_,String>(0)?,"content":r.get::<_,String>(1)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 let focus=if table=="outline"{db.query_row("SELECT title,content FROM artifacts WHERE id=?1 AND project_id=?2",params![target,p],|r|Ok(json!({"title":r.get::<_,String>(0)?,"content":r.get::<_,String>(1)?,"authority":"当前大纲草稿，未确认部分不是事实"}))).map_err(|e|e.to_string())?}else{json!({"title":character_focus_name(db,s).unwrap_or_else(||setting_section_label(s).unwrap_or("当前讨论").into())})};
 Ok(json!({"projectBrief":project_brief(db,p)?,"formal":formal,"scopeLabel":s,"currentFocus":focus,"discussion":discussion.into_iter().rev().collect::<Vec<_>>(),"brainstormConversation":conversation(db,p,s)?}))
}
fn finish(db:&mut Connection,r:&Generate,result:&[Value])->Result<(),String>{let tx=db.transaction().map_err(|e|e.to_string())?;let status:String=tx.query_row("SELECT status FROM brainstorm_requests WHERE id=?1 AND project_id=?2",params![r.request_id,r.project_id],|x|x.get(0)).map_err(|e|e.to_string())?;if status=="completed"{return Ok(());}
 let now=chrono::Utc::now().to_rfc3339();
 if r.mode!="new"{let changed=tx.execute("UPDATE brainstorm_cards SET status='archived',revision=revision+1 WHERE id=?1 AND project_id=?2 AND section=?3 AND revision=?4 AND status IN ('candidate','kept')",params![r.target_id,r.project_id,r.section,r.expected_revision]).map_err(|e|e.to_string())?;if changed!=1{return Err("原方案在生成期间变化了，未替换任何卡片。请重新载入；模型回复已保存".into());}}
 for c in result{tx.execute("INSERT INTO brainstorm_cards(id,project_id,section,kind,title,content,relation,hook,risk,status,request_id,parent_id,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,'candidate',?10,?11,?12)",params![Uuid::new_v4().to_string(),r.project_id,r.section,r.kind,c["title"].as_str(),c["content"].as_str(),c["relation"].as_str(),c["hook"].as_str(),c["risk"].as_str(),r.request_id,r.target_id,now]).map_err(|e|e.to_string())?;}
 tx.execute("UPDATE brainstorm_requests SET status='completed',error='' WHERE id=?1",[&r.request_id]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())}

#[tauri::command]pub fn load_brainstorm(app:AppHandle,project_id:String,section:String)->Result<Vec<Value>,String>{cards(&database(&app)?,&project_id,&section)}
#[tauri::command]pub async fn generate_brainstorm(app:AppHandle,request:Generate)->Result<Vec<Value>,String>{let r=request;if Uuid::parse_str(&r.request_id).is_err()||(r.kind.trim().is_empty()||r.kind.chars().count()>80)||!matches!(r.mode.as_str(),"new"|"revise"|"replace"|"auto")||r.feedback.chars().count()>6000||r.selected_ids.len()>12{return Err("构思请求无效或过长".into());}let _guard=RequestGuard::acquire(&r.project_id)?;
 let db=database(&app)?;scope(&db,&r.project_id,&r.section)?;let encoded=serde_json::to_string(&r).map_err(|e|e.to_string())?;
 let old:Option<(String,String,String,String)>=db.query_row("SELECT input_json,basis_json,status,raw_text FROM brainstorm_requests WHERE id=?1",[&r.request_id],|x|Ok((x.get(0)?,x.get(1)?,x.get(2)?,x.get(3)?))).optional().map_err(|e|e.to_string())?;
 let count=if r.mode=="new"{4}else{1};
 if let Some((input,_,status,_))=&old{if *input!=encoded{return Err("这次请求标识已用于其他构思".into());}if status=="completed"{return cards(&db,&r.project_id,&r.section);}}
 let all=cards(&db,&r.project_id,&r.section)?;let mut selected=Vec::new();for id in &r.selected_ids{selected.push(all.iter().find(|c|c["id"]==*id).ok_or("选中的素材不属于当前讨论")?.clone());}
 if r.mode=="auto"&&!r.target_id.is_empty()&&old.is_none(){if !all.iter().any(|c|c["id"]==r.target_id&&c["revision"]==r.expected_revision&&matches!(c["status"].as_str(),Some("candidate"|"kept"))){return Err("当前草稿已变化，请重新载入后继续讨论".into());}}
 if matches!(r.mode.as_str(),"revise"|"replace"){let target=all.iter().find(|c|c["id"]==r.target_id&&c["revision"]==r.expected_revision&&matches!(c["status"].as_str(),Some("candidate"|"kept"))).ok_or("原卡片已变化或已送审，请重新载入后选择")?;selected.push(target.clone());}
 let context=if let Some((_,stored,_,_))=&old{serde_json::from_str::<Value>(stored).map_err(|_|"原构思依据无法读取")?}else{let mut b=basis(&db,&r.project_id,&r.section)?;b["selected"]=json!(selected);b["previous"]=json!(all.iter().filter(|c|c["id"]==r.target_id).chain(all.iter().filter(|c|c["id"]!=r.target_id).take(40)).collect::<Vec<_>>());b["kind"]=json!(r.kind);b["mode"]=json!(r.mode);b["feedback"]=json!(r.feedback);b["count"]=json!(count);b["activeDraftId"]=json!(r.target_id);b["dialogueProtocol"]=json!(r.mode=="auto");b};
 if context.to_string().chars().count()>100000{return Err("已有资料超过本次构思的完整读取范围，未截断生成；请缩小讨论资料后重试".into());}
 db.execute("INSERT OR IGNORE INTO brainstorm_requests(id,project_id,section,input_json,basis_json,status,created_at) VALUES(?1,?2,?3,?4,?5,'running',?6)",params![r.request_id,r.project_id,r.section,encoded,context.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;drop(db);
 let result=async{let raw=if let Some((_,_,_,raw))=old.filter(|x|!x.3.is_empty()){raw}else{let provider={let db=database(&app)?;if r.section.starts_with("outline:"){selected_task_provider(&app,&db,"outline")?}else{selected_setting_provider(&app,&db,&r.section)?}.ok_or("请先在模型与数据中配置设定模型")?};let key=credential(&provider.id)?.get_password().map_err(|_|"无法读取模型密钥，请检查模型设置")?;let data=provider_response(&provider,&key,include_str!("brainstorm_prompt.txt"),&context).await?;let raw=response_text(&data)?;database(&app)?.execute("UPDATE brainstorm_requests SET raw_text=?2 WHERE id=?1",params![r.request_id,raw]).map_err(|e|e.to_string())?;raw};let value=replies::parse(&raw)?;if r.mode=="auto"{dialogue::complete(&mut database(&app)?,&r,&context,value)?;}else{let rows=validate(value,count)?;finish(&mut database(&app)?,&r,&rows)?;}cards(&database(&app)?,&r.project_id,&r.section)}.await;
 if let Err(e)=&result{database(&app)?.execute("UPDATE brainstorm_requests SET status='failed',error=?2 WHERE id=?1 AND status<>'completed'",params![r.request_id,e]).map_err(|e|e.to_string())?;}result
}

#[tauri::command]pub fn update_brainstorm_card(app:AppHandle,project_id:String,section:String,card_id:String,expected_revision:i64,action:String)->Result<Vec<Value>,String>{let _guard=RequestGuard::acquire(&project_id)?;let db=database(&app)?;scope(&db,&project_id,&section)?;let target=match action.as_str(){"keep"=>"kept","reject"=>"rejected","restore"=>"candidate",_=>return Err("未知候选操作".into())};let n=db.execute("UPDATE brainstorm_cards SET status=?5,revision=revision+1 WHERE id=?1 AND project_id=?2 AND section=?3 AND revision=?4 AND status IN ('candidate','kept','rejected','archived')",params![card_id,project_id,section,expected_revision,target]).map_err(|e|e.to_string())?;if n!=1{return Err("卡片已变化或已送审，请重新载入".into());}cards(&db,&project_id,&section)}

#[tauri::command]pub fn stage_brainstorm_cards(app:AppHandle,project_id:String,section:String,card_ids:Vec<String>)->Result<Vec<Value>,String>{let _guard=RequestGuard::acquire(&project_id)?;let mut db=database(&app)?;scope(&db,&project_id,&section)?;let session_id=if let Some(id)=section.strip_prefix("outline:"){outline_session_data(&app,&project_id,id)?.session_id}else{setting_session_data(&app,&project_id,&section)?.session_id};{let formal=basis(&db,&project_id,&section)?["formal"].clone();stage(&mut db,&project_id,&section,&session_id,&card_ids,&formal)}}
fn stage(db:&mut Connection,project_id:&str,section:&str,session_id:&str,card_ids:&[String],current_formal:&Value)->Result<Vec<Value>,String>{
 if card_ids.is_empty()||card_ids.len()>12{return Err("请选择1到12张候选卡".into());}let all=cards(db,project_id,section)?;let tx=db.transaction().map_err(|e|e.to_string())?;
 for id in card_ids.iter().collect::<std::collections::HashSet<_>>(){let c=all.iter().find(|c|c["id"]==*id).ok_or("候选不属于本书当前讨论")?;if c["status"]=="staged"{continue;}if c["status"]!="kept"{return Err("请先把要整理的卡片留下，再送入待确认".into());}
 let content=format!("{}\n\n与已有内容的联系：{}\n\n可选发展或用途（不代表一定发生）：{}\n\n待核对：{}",c["content"].as_str().unwrap(),c["relation"].as_str().unwrap(),c["hook"].as_str().unwrap(),c["risk"].as_str().unwrap());
 let stored:String=tx.query_row("SELECT basis_json FROM brainstorm_requests WHERE id=?1 AND project_id=?2",params![c["requestId"].as_str(),project_id],|r|r.get(0)).map_err(|e|e.to_string())?;
 let old_formal=serde_json::from_str::<Value>(&stored).map_err(|_|"生成依据无法读取，请重新构思")?["formal"].clone();
 let conflicts=if &old_formal!=current_formal{json!([{"existingItemId":"","existingTitle":"更新后的正式设定","description":"生成这张卡之后正式设定已更新，请重新构思核对后再确认","impact":"旧候选不自动适用于新规则"}])}else if c["risk"].as_str().unwrap().starts_with("【与正式设定冲突】"){json!([{"existingItemId":"","existingTitle":"现行正式设定","description":c["risk"],"impact":"需先讨论解决矛盾，不自动覆盖原规则"}])}else{json!([])};
 // A unique draft ID avoids overwriting any existing same-title author draft.
 let draft_id=Uuid::new_v4().to_string();let now=chrono::Utc::now().to_rfc3339();
 if section.starts_with("outline:"){
 let conflict=conflicts.as_array().unwrap().iter().map(|c|c["description"].as_str().unwrap_or("需要核对")).collect::<Vec<_>>().join("；");
 tx.execute("INSERT INTO outline_changes(id,session_id,title,content,change_kind,status,source_text,reason,conflict_text,created_at,updated_at) VALUES(?1,?2,?3,?4,'add','pending','作者选中的AI构思候选，不是作者原话',?5,?6,?7,?7)",params![draft_id,session_id,c["title"].as_str(),content,c["risk"].as_str(),conflict,now]).map_err(|e|e.to_string())?;
 }else{
 tx.execute("INSERT INTO setting_drafts(id,session_id,project_id,section,category,title,content,status,source_text,reason,conflict_json,created_at,updated_at) VALUES(?1,?2,?3,?4,?10,?5,?6,'provisional','作者选中的AI构思候选，不是作者原话',?7,?9,?8,?8)",params![draft_id,session_id,project_id,section,c["title"].as_str(),content,c["risk"].as_str(),now,conflicts.to_string(),setting_default_category(section)]).map_err(|e|e.to_string())?;
 }
 tx.execute("UPDATE brainstorm_cards SET status='staged',draft_id=?2,revision=revision+1 WHERE id=?1",params![id,draft_id]).map_err(|e|e.to_string())?;
 }tx.commit().map_err(|e|e.to_string())?;cards(&db,&project_id,&section)}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn free_conception_uses_only_current_book_seed(){
  let db=Connection::open_in_memory().unwrap();db.execute_batch("CREATE TABLE projects(id TEXT,title TEXT,initial_idea TEXT);INSERT INTO projects VALUES('a','甲书','都市悬疑'),('b','乙书','太空旅行');").unwrap();
  assert_eq!(project_brief(&db,"a").unwrap()["initialIdea"],"都市悬疑");assert_eq!(project_brief(&db,"b").unwrap()["initialIdea"],"太空旅行");assert!(project_brief(&db,"missing").is_err());
 }
 pub(super) fn fixture()->Connection{let db=Connection::open_in_memory().unwrap();init(&db).unwrap();db.execute_batch("CREATE TABLE projects(id TEXT);INSERT INTO projects VALUES('p');CREATE TABLE setting_drafts(id TEXT,session_id TEXT,project_id TEXT,section TEXT,category TEXT,title TEXT,content TEXT,status TEXT,source_text TEXT,reason TEXT,conflict_json TEXT,created_at TEXT,updated_at TEXT);").unwrap();db}
 pub(super) fn request(id:&str)->Generate{Generate{request_id:id.into(),project_id:"p".into(),section:"world".into(),kind:"race".into(),mode:"new".into(),feedback:"保留奇幻感".into(),selected_ids:vec![],target_id:"".into(),expected_revision:0}}
 #[test]fn conversation_keeps_completed_originals_and_scopes_history(){
  let mut db=fixture();
  for (id,section,status) in [("first","world","running"),("second","world","running"),("failed","world","failed"),("elsewhere","premise","completed")]{
   let mut r=request(id);r.section=section.into();r.feedback=format!("原话-{id}");
   db.execute("INSERT INTO brainstorm_requests(id,project_id,section,input_json,basis_json,status,created_at) VALUES(?1,'p',?2,?3,'{}',?4,?1)",params![id,section,serde_json::to_string(&r).unwrap(),status]).unwrap();
   if status=="running"{finish(&mut db,&r,&[row(id)]).unwrap();finish(&mut db,&r,&[row(id)]).unwrap();}
  }
  let turns=conversation(&db,"p","world").unwrap();assert_eq!(turns.len(),2);assert_eq!(turns[0]["feedback"],"原话-first");assert_eq!(turns[1]["reply"][0]["title"],"second");assert!(conversation(&db,"other","world").is_err());
  db.execute("UPDATE brainstorm_cards SET status='archived'",[]).unwrap();assert_eq!(conversation(&db,"p","world").unwrap(),turns);
 }
 pub(super) fn row(title:&str)->Value{json!({"title":title,"content":"测试用具体素材","relation":"环境导致生活差异","hook":"可选故事机会","risk":"需要作者核对","conflict":false})}
 #[test]fn freeform_candidates_route_to_person_or_outline_without_cross_project_access(){
  let mut db=fixture();db.execute_batch("CREATE TABLE artifacts(id TEXT,project_id TEXT,kind TEXT,status TEXT);INSERT INTO artifacts VALUES('node','p','outline','provisional');INSERT INTO artifacts VALUES('foreign','other','outline','confirmed');CREATE TABLE character_profiles(id TEXT,project_id TEXT,status TEXT);INSERT INTO character_profiles VALUES('hero','p','active');INSERT INTO character_profiles VALUES('foreign','other','active');CREATE TABLE outline_changes(id TEXT,session_id TEXT,title TEXT,content TEXT,change_kind TEXT,status TEXT,source_text TEXT,reason TEXT,conflict_text TEXT,created_at TEXT,updated_at TEXT);").unwrap();
  assert!(scope(&db,"p","outline:foreign").is_err());assert!(scope(&db,"p","character_profile__foreign").is_err());
  for section in ["character_profile__hero","outline:node"]{let mut r=request(section);r.section=section.into();r.kind="custom".into();r.feedback="构思一个梦境宗教与人物之间的冲突".into();start(&db,&r);finish(&mut db,&r,&[row("自由题材方案")]).unwrap();db.execute("UPDATE brainstorm_cards SET status='kept' WHERE section=?1",[section]).unwrap();let id=cards(&db,"p",section).unwrap()[0]["id"].as_str().unwrap().to_string();stage(&mut db,"p",section,"session",&[id],&json!([])).unwrap();}
  assert_eq!(db.query_row("SELECT category FROM setting_drafts",[],|r|r.get::<_,String>(0)).unwrap(),"character");
  assert_eq!(db.query_row("SELECT change_kind || ':' || status FROM outline_changes",[],|r|r.get::<_,String>(0)).unwrap(),"add:pending");
  assert_eq!(db.query_row("SELECT count(*) FROM setting_drafts",[],|r|r.get::<_,i64>(0)).unwrap(),1);
 }
 pub(super) fn start(db:&Connection,r:&Generate){db.execute("INSERT INTO brainstorm_requests(id,project_id,section,input_json,basis_json,status,created_at) VALUES(?1,'p','world',?2,'{\"formal\":[]}','running','now')",params![r.request_id,serde_json::to_string(r).unwrap()]).unwrap();}
 #[test]fn validates_count_fields_uniqueness_and_conflicts(){assert!(validate(json!({"cards":[]}),4).is_err());assert!(validate(json!({"cards":[row("a"),row("a")]}),2).is_err());let mut bad=row("a");bad["risk"]=json!(null);bad["conflict"]=json!(true);assert!(validate(json!({"cards":[bad]}),1).is_err());let mut conflict=row("a");conflict["conflict"]=json!(true);assert!(validate(json!({"cards":[conflict]}),1).unwrap()[0]["risk"].as_str().unwrap().starts_with("【与正式设定冲突】"));assert_eq!(validate(json!({"cards":[row("a"),row("b"),row("c"),row("d")]}),4).unwrap().len(),4);}
 #[test]fn replacing_one_preserves_other_cards_and_old_version_and_retries(){let mut db=fixture();let r=request("first");start(&db,&r);finish(&mut db,&r,&[row("a"),row("b")]).unwrap();finish(&mut db,&r,&[row("a"),row("b")]).unwrap();let all=cards(&db,"p","world").unwrap();assert_eq!(all.len(),2);let mut next=request("replace");next.mode="replace".into();next.target_id=all[0]["id"].as_str().unwrap().into();start(&db,&next);finish(&mut db,&next,&[row("new")]).unwrap();let all=cards(&db,"p","world").unwrap();assert_eq!(all.len(),3);assert_eq!(all.iter().filter(|c|c["status"]=="archived").count(),1);assert_eq!(all.iter().filter(|c|c["status"]=="candidate").count(),2);assert!(cards(&db,"other","world").is_err());assert!(cards(&db,"p","character").is_err());}
 #[test]fn stale_replacement_does_not_archive_or_insert(){let mut db=fixture();let r=request("first");start(&db,&r);finish(&mut db,&r,&[row("a")]).unwrap();let mut next=request("next");next.mode="revise".into();next.target_id=cards(&db,"p","world").unwrap()[0]["id"].as_str().unwrap().into();start(&db,&next);db.execute("UPDATE brainstorm_cards SET revision=1,status='kept'",[]).unwrap();assert!(finish(&mut db,&next,&[row("new")]).is_err());assert_eq!(cards(&db,"p","world").unwrap().len(),1);assert_eq!(cards(&db,"p","world").unwrap()[0]["status"],"kept");}
 #[test]fn stage_is_explicit_atomic_retry_safe_and_never_confirms(){let mut db=fixture();let r=request("first");start(&db,&r);finish(&mut db,&r,&[row("a"),row("b")]).unwrap();let ids=cards(&db,"p","world").unwrap().iter().map(|c|c["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();assert!(stage(&mut db,"p","world","s",&ids,&json!([])).is_err());db.execute("UPDATE brainstorm_cards SET status='kept'",[]).unwrap();let mut invalid=ids.clone();invalid.push("foreign".into());assert!(stage(&mut db,"p","world","s",&invalid,&json!([])).is_err());assert_eq!(db.query_row("SELECT count(*) FROM setting_drafts",[],|r|r.get::<_,i64>(0)).unwrap(),0);stage(&mut db,"p","world","s",&ids,&json!([])).unwrap();stage(&mut db,"p","world","s",&ids,&json!([])).unwrap();assert_eq!(db.query_row("SELECT count(*) FROM setting_drafts WHERE status='provisional'",[],|r|r.get::<_,i64>(0)).unwrap(),2);assert_eq!(db.query_row("SELECT count(*) FROM setting_drafts WHERE status='confirmed'",[],|r|r.get::<_,i64>(0)).unwrap(),0);}
 #[test]fn changed_rules_and_declared_conflicts_block_direct_confirmation(){for changed in [true,false]{let mut db=fixture();let r=request("first");start(&db,&r);let mut c=row("a");if !changed{c["risk"]=json!("【与正式设定冲突】新增途径");}finish(&mut db,&r,&[c]).unwrap();db.execute("UPDATE brainstorm_cards SET status='kept'",[]).unwrap();let id=cards(&db,"p","world").unwrap()[0]["id"].as_str().unwrap().to_string();stage(&mut db,"p","world","s",&[id],&if changed{json!(["new rule"])}else{json!([])}).unwrap();let raw:String=db.query_row("SELECT conflict_json FROM setting_drafts",[],|r|r.get(0)).unwrap();assert_eq!(serde_json::from_str::<Value>(&raw).unwrap().as_array().unwrap().len(),1);}}
}
