use super::*;
pub mod integration;

// Keep confirmed records visible where the author discussed them, even when
// extraction classified them as character/plot/style. Read-only provenance,
// across supplement sessions; never promote a candidate or resurrect old canon.
pub fn confirmed_memory_ids(db:&Connection,project:&str,section:&str)->Result<std::collections::HashSet<String>,String>{
 let mut statement=db.prepare("SELECT DISTINCT m.id FROM memory_items m JOIN setting_drafts d ON d.project_id=m.project_id AND (d.id=m.id OR (d.category=m.category AND d.title=m.title AND d.content=m.content)) WHERE m.project_id=?1 AND d.section=?2 AND d.status='confirmed' AND m.status='confirmed'").map_err(|e|e.to_string())?;
 let rows=statement.query_map(params![project,section],|row|row.get::<_,String>(0)).map_err(|e|e.to_string())?;
 rows.collect::<Result<std::collections::HashSet<_>,_>>().map_err(|e|e.to_string())
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all="camelCase")]
pub struct ReviewEntry { id:String, title:String, content:String, decision:String, expected_updated_at:String }
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all="camelCase")]
pub struct ReviewQuestion { id:String, expected_updated_at:String }
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all="camelCase")]
pub struct ReviewRequest {
 operation_id:String, project_id:String, kind:String, target_id:String, session_id:String,
 last_message_id:String, entries:Vec<ReviewEntry>, questions:Vec<ReviewQuestion>,
 base_artifact:Option<Artifact>, outline_content:Option<String>,
 #[serde(default,skip_serializing_if="Option::is_none")] integration_id:Option<String>,
}

// A single author-reviewed operation: validation, archive, decisions and canon commit together.
pub fn commit(db:&mut Connection,r:&ReviewRequest)->Result<(),String>{
 if Uuid::parse_str(&r.operation_id).is_err(){return Err("保存标识无效".into());}
 let prefix=match r.kind.as_str(){"setting"=>"setting","outline"=>"outline",_=>return Err("未知的讨论类别".into())};
 let tx=db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|e|e.to_string())?;
 tx.execute_batch("CREATE TABLE IF NOT EXISTS preparation_receipts(id TEXT PRIMARY KEY,request_json TEXT NOT NULL);").map_err(|e|e.to_string())?;
 let encoded=serde_json::to_string(r).map_err(|e|e.to_string())?;
 if let Ok(old)=tx.query_row("SELECT request_json FROM preparation_receipts WHERE id=?1",[&r.operation_id],|row|row.get::<_,String>(0)){
   return if old==encoded {Ok(())}else{Err("这次保存已经提交过其他内容，请重新核对".into())};
 }
 let target_column=if prefix=="setting"{"section"}else{"artifact_id"};
 let latest:String=tx.query_row(&format!("SELECT id FROM {prefix}_sessions WHERE project_id=?1 AND {target_column}=?2 ORDER BY session_no DESC LIMIT 1"),params![&r.project_id,&r.target_id],|row|row.get(0)).map_err(|_|"找不到这段讨论".to_string())?;
 if latest!=r.session_id{return Err("这部分已有更新的讨论，请重新载入后核对；你的修改仍保留".into());}
 let last=tx.query_row(&format!("SELECT id FROM {prefix}_messages WHERE session_id=?1 ORDER BY created_at DESC,rowid DESC LIMIT 1"),[&r.session_id],|row|row.get::<_,String>(0)).unwrap_or_default();
 if last!=r.last_message_id{return Err("讨论已经更新，请重新载入后核对，未覆盖任何内容".into());}
 let now=chrono::Utc::now().to_rfc3339();
 if let Some(id)=&r.integration_id{integration::check_commit(&tx,r,id)?;}
 let mut ids=std::collections::HashSet::new();
 for e in &r.entries{if e.decision=="confirm"{cowrite::conflicts::check_resolution(&tx,&r.project_id,&r.kind,&r.target_id,&e.id)?;}}
 for e in &r.entries {
   if !ids.insert(&e.id){return Err("整理中包含重复条目".into());}
   if !matches!(e.decision.as_str(),"confirm"|"later"|"reject"){return Err("请选择采用、以后再想或不采用".into());}
   if e.title.trim().is_empty()||e.content.trim().is_empty(){return Err("整理内容不能为空；不需要的条目请选择不采用".into());}
   if prefix=="setting" {
     let (updated,category,source,reason,conflict_json):(String,String,String,String,String)=tx.query_row("SELECT updated_at,category,source_text,reason,conflict_json FROM setting_drafts WHERE id=?1 AND session_id=?2 AND project_id=?3",params![&e.id,&r.session_id,&r.project_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?))).map_err(|_|"这条整理不属于当前讨论".to_string())?;
     if updated!=e.expected_updated_at{return Err(format!("“{}”已变化，请重新核对",e.title));}
     let conflicts:Vec<Value>=serde_json::from_str(&conflict_json).map_err(|_|"冲突资料无法读取，未保存".to_string())?;
     // Conflict replacement remains an explicit impact-review flow in More, never a bulk shortcut.
     if e.decision=="confirm" && !conflicts.is_empty(){return Err(format!("“{}”涉及旧设定冲突，请先继续讨论解决，或留到以后",e.title));}
     let conflicting:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM memory_items WHERE project_id=?1 AND title=?2 AND status='confirmed' AND content<>?3)",params![&r.project_id,e.title.trim(),e.content.trim()],|row|row.get(0)).map_err(|e|e.to_string())?;
     if e.decision=="confirm"&&conflicting{return Err(format!("“{}”与现有同名设定不同，请先讨论影响，不会覆盖原设定",e.title));}
     let status=match e.decision.as_str(){"confirm"=>"confirmed","reject"=>"rejected",_=>if conflicts.is_empty(){"provisional"}else{"unresolved"}};
     tx.execute("UPDATE setting_drafts SET title=?2,content=?3,status=?4,updated_at=?5 WHERE id=?1",params![&e.id,e.title.trim(),e.content.trim(),status,&now]).map_err(|e|e.to_string())?;
     if status=="confirmed" {
       let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM memory_items WHERE project_id=?1 AND category=?2 AND title=?3 AND content=?4 AND status='confirmed')",params![&r.project_id,&category,e.title.trim(),e.content.trim()],|row|row.get(0)).map_err(|e|e.to_string())?;
       if !exists {
         // Stable draft ID makes retries and later readback unambiguous.
         tx.execute("INSERT INTO memory_items(id,project_id,category,title,content,status,source_text,reason,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,'confirmed',?6,?7,?8,?8)",params![&e.id,&r.project_id,&category,e.title.trim(),e.content.trim(),&source,&reason,&now]).map_err(|e|e.to_string())?;
         record_creation_event(&tx,&r.project_id,"setting_confirmed",e.title.trim(),e.content.trim(),"memory",&e.id,"confirmed",&json!({"section":r.target_id,"category":category}).to_string())?;
       }
     }
   } else {
     let (updated,conflict):(String,String)=tx.query_row("SELECT updated_at,conflict_text FROM outline_changes WHERE id=?1 AND session_id=?2",params![&e.id,&r.session_id],|row|Ok((row.get(0)?,row.get(1)?))).map_err(|_|"这条变化不属于当前讨论".to_string())?;
     if updated!=e.expected_updated_at{return Err(format!("“{}”已变化，请重新核对",e.title));}
     if e.decision=="confirm"&&!cowrite::conflicts::clean_conflict(&conflict).is_empty(){return Err(format!("“{}”还有冲突，请先继续讨论或留到以后",e.title));}
     let status=match e.decision.as_str(){"confirm"=>"accepted","reject"=>"rejected",_=>"deferred"};
     tx.execute("UPDATE outline_changes SET title=?2,content=?3,status=?4,updated_at=?5 WHERE id=?1",params![&e.id,e.title.trim(),e.content.trim(),status,&now]).map_err(|e|e.to_string())?;
   }
 }
 let mut question_ids=std::collections::HashSet::new();
 for q in &r.questions {
   if !question_ids.insert(&q.id){return Err("重复的问题确认".into());}
   let count=tx.execute(&format!("UPDATE {prefix}_questions SET status='resolved',updated_at=?4 WHERE id=?1 AND session_id=?2 AND updated_at=?3 AND status='pending_confirmation'"),params![&q.id,&r.session_id,&q.expected_updated_at,&now]).map_err(|e|e.to_string())?;
   if count!=1{return Err("有一条回答已变化，请重新核对".into());}
 }
 if prefix=="outline" {
   let base=r.base_artifact.as_ref().ok_or("缺少原大纲，未覆盖")?;
   if base.id!=r.target_id||base.project_id!=r.project_id||base.kind!="outline"{return Err("大纲目标不一致".into());}
   let actual=editor_safety::read(&tx,&r.project_id,&r.target_id)?.ok_or("找不到原大纲")?;
   if !editor_safety::same(base,&actual)||base.updated_at!=actual.updated_at{return Err("原大纲已在其他位置修改，请重新载入核对".into());}
   if matches!(actual.status.as_str(),"trashed"|"final"|"published"){return Err("不能在这里覆盖已删除或定稿内容".into());}
   let content=r.outline_content.as_deref().ok_or("请先查看整理后的完整大纲")?.trim();
   if content.is_empty(){return Err("大纲内容为空，不能确认为正式方向".into());}
   tx.execute("INSERT INTO outline_snapshots(id,artifact_id,title,content,created_at) VALUES(?1,?2,?3,?4,?5)",params![Uuid::new_v4().to_string(),&actual.id,format!("简洁确认前 · {}",actual.title),&actual.content,&now]).map_err(|e|e.to_string())?;
   tx.execute("UPDATE artifacts SET content=?2,status='confirmed',updated_at=?3 WHERE id=?1 AND project_id=?4",params![&actual.id,content,&now,&r.project_id]).map_err(|e|e.to_string())?;
   record_creation_event(&tx,&r.project_id,"outline_confirmed",&actual.title,content,"outline",&actual.id,"confirmed",&actual.metadata_json)?;
 }
 // Retain the current session and all deferred records; do not strand them in an older session.
 tx.execute(&format!("UPDATE {prefix}_sessions SET status='review',stop_reason='本次选择已保存；未确定内容仍保留，可继续聊或直接写正文',updated_at=?2 WHERE id=?1"),params![&r.session_id,&now]).map_err(|e|e.to_string())?;
 tx.execute("INSERT INTO preparation_receipts VALUES(?1,?2)",params![&r.operation_id,&encoded]).map_err(|e|e.to_string())?;
 tx.commit().map_err(|e|e.to_string())
}

#[tauri::command]
pub fn confirm_preparation_review(app:AppHandle,request:ReviewRequest)->Result<(),String>{commit(&mut database(&app)?,&request).map_err(|e|format!("未保存：{e}"))}

#[cfg(test)] mod tests {
 use super::*;
 #[test]fn confirmed_records_follow_their_discussion_scope_without_promoting_candidates(){
  let db=Connection::open_in_memory().unwrap();
  db.execute_batch("CREATE TABLE memory_items(id TEXT,project_id TEXT,category TEXT,title TEXT,content TEXT,status TEXT);CREATE TABLE setting_drafts(id TEXT,project_id TEXT,section TEXT,category TEXT,title TEXT,content TEXT,status TEXT);
   INSERT INTO memory_items VALUES('character','p','character','欲望','正义','confirmed'),('plot','p','plot','敌人','扭曲','confirmed'),('style','p','style','体验','厚重','confirmed'),('candidate','p','world','候选','未确认','provisional'),('retired','p','world','旧版','废弃','deprecated'),('other','p','character','另一人','内容','confirmed'),('foreign','q','character','欲望','正义','confirmed');
   INSERT INTO setting_drafts VALUES('character','p','premise','character','欲望','正义','confirmed'),('plot','p','premise','plot','敌人','扭曲','confirmed'),('style','p','premise','style','体验','厚重','confirmed'),('candidate','p','premise','world','候选','未确认','confirmed'),('retired','p','premise','world','旧版','废弃','confirmed'),('other','p','character_profile__other','character','另一人','内容','confirmed'),('foreign','q','premise','character','欲望','正义','confirmed');").unwrap();
  let ids=confirmed_memory_ids(&db,"p","premise").unwrap();
  assert_eq!(ids.len(),3);for id in ["character","plot","style"]{assert!(ids.contains(id));}
  assert_eq!(confirmed_memory_ids(&db,"p","character_profile__other").unwrap(),["other".to_string()].into_iter().collect());
  assert!(confirmed_memory_ids(&db,"p","world").unwrap().is_empty());
  assert_eq!(confirmed_memory_ids(&db,"q","premise").unwrap().len(),1);
  // Older confirmation may have reused an identical formal record with a different ID.
  db.execute("UPDATE setting_drafts SET id='old-draft' WHERE id='style'",[]).unwrap();
  assert!(confirmed_memory_ids(&db,"p","premise").unwrap().contains("style"));
  db.execute("UPDATE setting_drafts SET status='provisional' WHERE id='old-draft'",[]).unwrap();
  assert!(!confirmed_memory_ids(&db,"p","premise").unwrap().contains("style"));
 }
 pub(super) fn db()->Connection{
   let db=Connection::open_in_memory().unwrap();
   db.execute_batch("CREATE TABLE setting_sessions(id TEXT,project_id TEXT,section TEXT,session_no INTEGER,status TEXT,stop_reason TEXT,updated_at TEXT);
   CREATE TABLE outline_sessions(id TEXT,project_id TEXT,artifact_id TEXT,session_no INTEGER,status TEXT,stop_reason TEXT,updated_at TEXT);
   CREATE TABLE setting_messages(id TEXT,session_id TEXT,created_at TEXT);CREATE TABLE outline_messages(id TEXT,session_id TEXT,created_at TEXT);
   CREATE TABLE setting_questions(id TEXT,session_id TEXT,status TEXT,updated_at TEXT);CREATE TABLE outline_questions(id TEXT,session_id TEXT,status TEXT,updated_at TEXT);
   CREATE TABLE setting_drafts(id TEXT,session_id TEXT,project_id TEXT,category TEXT,title TEXT,content TEXT,status TEXT,source_text TEXT,reason TEXT,conflict_json TEXT,updated_at TEXT);
   CREATE TABLE memory_items(id TEXT PRIMARY KEY,project_id TEXT,category TEXT,title TEXT,content TEXT,status TEXT,source_text TEXT,reason TEXT,created_at TEXT,updated_at TEXT);
   CREATE TABLE artifacts(id TEXT PRIMARY KEY,project_id TEXT,kind TEXT,title TEXT,content TEXT,status TEXT,metadata_json TEXT,updated_at TEXT);
   CREATE TABLE outline_changes(id TEXT,session_id TEXT,title TEXT,content TEXT,change_kind TEXT,status TEXT,source_text TEXT,reason TEXT,conflict_text TEXT,updated_at TEXT);
   CREATE TABLE outline_snapshots(id TEXT,artifact_id TEXT,title TEXT,content TEXT,created_at TEXT);
   CREATE TABLE creation_events(id TEXT PRIMARY KEY,project_id TEXT,event_type TEXT,title TEXT,summary TEXT,source_kind TEXT,source_id TEXT,status TEXT,metadata_json TEXT,dedupe_key TEXT UNIQUE,created_at TEXT);
   INSERT INTO setting_sessions VALUES('s','p','world',1,'review','','v1');
   INSERT INTO outline_sessions VALUES('o','p','a',1,'review','','v1');
   INSERT INTO artifacts VALUES('a','p','outline','全书','旧内容','confirmed','{}','v1');
   INSERT INTO setting_drafts VALUES('d1','s','p','world','规则一','内容一','provisional','作者原话','','[]','v1');
   INSERT INTO setting_drafts VALUES('d2','s','p','world','规则二','内容二','provisional','作者原话','','[]','v1');
   INSERT INTO setting_questions VALUES('q','s','pending_confirmation','v1');
   INSERT INTO outline_changes VALUES('c','o','新增','新内容','add','pending','','','','v1');").unwrap();db
 }
 fn entry(id:&str,decision:&str)->ReviewEntry{ReviewEntry{id:id.into(),title:format!("条目{id}"),content:format!("内容{id}"),decision:decision.into(),expected_updated_at:"v1".into()}}
 fn request()->ReviewRequest{ReviewRequest{operation_id:Uuid::new_v4().to_string(),project_id:"p".into(),kind:"setting".into(),target_id:"world".into(),session_id:"s".into(),last_message_id:String::new(),entries:vec![entry("d1","confirm"),entry("d2","later")],questions:vec![ReviewQuestion{id:"q".into(),expected_updated_at:"v1".into()}],base_artifact:None,outline_content:None,integration_id:None}}
 fn count(db:&Connection,table:&str)->i64{db.query_row(&format!("SELECT COUNT(*) FROM {table}"),[],|r|r.get(0)).unwrap()}
 #[test]fn selected_only_atomic_and_retry_safe(){let mut db=db();let r=request();commit(&mut db,&r).unwrap();assert_eq!(count(&db,"memory_items"),1);assert_eq!(count(&db,"preparation_receipts"),1);assert_eq!(db.query_row("SELECT status FROM setting_questions WHERE id='q'",[],|r|r.get::<_,String>(0)).unwrap(),"resolved");commit(&mut db,&r).unwrap();assert_eq!(count(&db,"memory_items"),1);assert_eq!(count(&db,"creation_events"),1);let mut changed=r.clone();changed.entries[0].content="不同内容".into();assert!(commit(&mut db,&changed).is_err());}
 #[test]fn later_and_rejected_never_become_canon(){let mut db=db();let mut r=request();r.entries[0].decision="reject".into();commit(&mut db,&r).unwrap();assert_eq!(count(&db,"memory_items"),0);assert_eq!(db.query_row("SELECT status FROM setting_drafts WHERE id='d2'",[],|r|r.get::<_,String>(0)).unwrap(),"provisional");}
 #[test]fn stale_second_item_rolls_back_first_and_questions(){let mut db=db();let mut r=request();r.entries[1].expected_updated_at="stale".into();assert!(commit(&mut db,&r).is_err());assert_eq!(count(&db,"memory_items"),0);assert_eq!(db.query_row("SELECT status FROM setting_drafts WHERE id='d1'",[],|r|r.get::<_,String>(0)).unwrap(),"provisional");assert_eq!(db.query_row("SELECT status FROM setting_questions WHERE id='q'",[],|r|r.get::<_,String>(0)).unwrap(),"pending_confirmation");}
 #[test]fn conflict_cannot_be_bulk_confirmed(){let mut db=db();db.execute("UPDATE setting_drafts SET conflict_json='[{\"description\":\"冲突\"}]' WHERE id='d1'",[]).unwrap();assert!(commit(&mut db,&request()).is_err());assert_eq!(count(&db,"memory_items"),0);}
 #[test]fn conflict_added_after_review_is_detected(){let mut db=db();db.execute("INSERT INTO memory_items VALUES('old','p','world','条目d1','另一条已确认内容','confirmed','','','','')",[]).unwrap();assert!(commit(&mut db,&request()).is_err());assert_eq!(count(&db,"memory_items"),1);}
 #[test]fn cross_project_session_and_changed_discussion_blocked(){let mut db=db();let mut r=request();r.project_id="other".into();assert!(commit(&mut db,&r).is_err());r=request();db.execute("INSERT INTO setting_messages VALUES('new','s','now')",[]).unwrap();assert!(commit(&mut db,&r).is_err());assert_eq!(count(&db,"memory_items"),0);}
 fn outline_request(db:&Connection)->ReviewRequest{let mut r=request();r.kind="outline".into();r.target_id="a".into();r.session_id="o".into();r.questions.clear();r.entries=vec![entry("c","confirm")];r.base_artifact=editor_safety::read(db,"p","a").unwrap();r.outline_content=Some("作者核对后的完整大纲".into());r}
 #[test]fn outline_saves_exact_preview_with_recoverable_history(){let mut db=db();let r=outline_request(&db);commit(&mut db,&r).unwrap();assert_eq!(editor_safety::read(&db,"p","a").unwrap().unwrap().content,"作者核对后的完整大纲");assert_eq!(db.query_row("SELECT content FROM outline_snapshots",[],|r|r.get::<_,String>(0)).unwrap(),"旧内容");commit(&mut db,&r).unwrap();assert_eq!(count(&db,"outline_snapshots"),1);}
 #[test]fn stale_outline_rolls_back_changes(){let mut db=db();let r=outline_request(&db);db.execute("UPDATE artifacts SET content='别处已改'",[]).unwrap();assert!(commit(&mut db,&r).is_err());assert_eq!(db.query_row("SELECT status FROM outline_changes",[],|r|r.get::<_,String>(0)).unwrap(),"pending");assert_eq!(count(&db,"outline_snapshots"),0);}
 #[test]fn empty_outline_is_not_confirmed(){let mut db=db();let mut r=outline_request(&db);r.outline_content=Some("  ".into());assert!(commit(&mut db,&r).is_err());assert_eq!(count(&db,"outline_snapshots"),0);}
}
