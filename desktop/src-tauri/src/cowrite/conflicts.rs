use super::*;
use rusqlite::OptionalExtension;

pub fn init(db:&Connection)->Result<(),String>{db.execute_batch("CREATE TABLE IF NOT EXISTS preparation_conflict_turns(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,kind TEXT NOT NULL,target_id TEXT NOT NULL,item_id TEXT NOT NULL,input TEXT NOT NULL,basis_json TEXT NOT NULL,raw TEXT NOT NULL DEFAULT '',reply_json TEXT NOT NULL DEFAULT '',status TEXT NOT NULL,created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS preparation_conflict_links(child_id TEXT PRIMARY KEY,root_id TEXT NOT NULL,project_id TEXT NOT NULL,kind TEXT NOT NULL,target_id TEXT NOT NULL,original_json TEXT NOT NULL,created_at TEXT NOT NULL);").map_err(|e|e.to_string())}
pub(crate) fn clean_conflict(s:&str)->String{let v=s.trim();let bare=v.trim_end_matches(['。','.','！','!','；',';']).trim();if matches!(bare,"无"|"无冲突"|"没有冲突"|"暂无冲突"|"无直接冲突"|"无明显冲突"|"未发现冲突"|"无硬冲突"|"none"|"None"){String::new()}else{v.into()}}
fn tables(k:&str)->Result<(&str,&str,&str),String>{match k{"outline"=>Ok(("outline_changes","outline_sessions","artifact_id")),"setting"=>Ok(("setting_drafts","setting_sessions","section")),_=>Err("未知讨论类型".into())}}
fn item(db:&Connection,p:&str,k:&str,t:&str,id:&str)->Result<Value,String>{
 let (table,sessions,target)=tables(k)?;let extra=if k=="outline"{"c.change_kind,c.conflict_text"}else{"'add',c.conflict_json"};
 db.query_row(&format!("SELECT c.id,c.session_id,c.title,c.content,c.status,c.source_text,c.reason,c.updated_at,{extra} FROM {table} c JOIN {sessions} s ON s.id=c.session_id WHERE c.id=?1 AND s.project_id=?2 AND s.{target}=?3"),params![id,p,t],|r|Ok(json!({"id":r.get::<_,String>(0)?,"sessionId":r.get::<_,String>(1)?,"title":r.get::<_,String>(2)?,"content":r.get::<_,String>(3)?,"status":r.get::<_,String>(4)?,"sourceText":r.get::<_,String>(5)?,"reason":r.get::<_,String>(6)?,"updatedAt":r.get::<_,String>(7)?,"changeKind":r.get::<_,String>(8)?,"conflict":r.get::<_,String>(9)?}))).map_err(|_|"这条问题不属于当前讨论，或已移除".into())
}
fn editable(v:&Value)->bool{matches!(v["status"].as_str(),Some("pending"|"deferred"|"provisional"|"unresolved"))}
pub(crate) fn check_resolution(db:&Connection,p:&str,k:&str,t:&str,id:&str)->Result<(),String>{
 // Existing databases and isolated legacy tests may not yet have this optional history table.
 let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='preparation_conflict_turns')",[],|r|r.get(0)).map_err(|e|e.to_string())?;if !exists{return Ok(());}
 let record:Option<(String,String)>=db.query_row("SELECT basis_json,status FROM preparation_conflict_turns WHERE project_id=?1 AND kind=?2 AND target_id=?3 AND item_id=?4 ORDER BY created_at DESC,rowid DESC LIMIT 1",params![p,k,t,id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
 if let Some((raw,status))=record{if status!="applied"{return Err("这条问题还在讨论或尚未采用调整稿，请先完成核对".into());}let old:Value=serde_json::from_str(&raw).map_err(|_|"冲突核对依据无法读取")?;let now=basis(db,p,k,t,id)?;if old["formal"]!=now["formal"]||old["outline"]!=now["outline"]{return Err("讨论后正式资料或大纲已有变化，请重新核对这条调整".into());}}
 Ok(())
}
fn links(db:&Connection,p:&str,k:&str,t:&str,id:&str)->Result<Vec<Value>,String>{let mut q=db.prepare("SELECT original_json FROM preparation_conflict_links WHERE project_id=?1 AND kind=?2 AND target_id=?3 AND root_id=?4 ORDER BY created_at,child_id").map_err(|e|e.to_string())?;let rows=q.query_map(params![p,k,t,id],|r|r.get::<_,String>(0)).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;rows.into_iter().map(|s|serde_json::from_str(&s).map_err(|_|"归组历史无法读取".into())).collect()}
fn basis(db:&Connection,p:&str,k:&str,t:&str,id:&str)->Result<Value,String>{
 let target=item(db,p,k,t,id)?;
 let formal=context::catalogue(db,p)?.into_iter().filter(|v|v["authority"]=="confirmed").collect::<Vec<_>>();
 let outline=if k=="outline"{serde_json::to_value(editor_safety::read(db,p,t)?.ok_or("大纲不存在")?).map_err(|e|e.to_string())?}else{Value::Null};
 let mut q=db.prepare(&format!("SELECT role,content FROM {k}_messages WHERE session_id=?1 ORDER BY created_at DESC,rowid DESC LIMIT 16")).map_err(|e|e.to_string())?;
 let messages=q.query_map([target["sessionId"].as_str().unwrap()],|r|Ok(json!({"role":r.get::<_,String>(0)?,"content":r.get::<_,String>(1)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 Ok(json!({"item":target,"formal":formal,"outline":outline,"groupedOriginals":links(db,p,k,t,id)?,"recentDiscussion":messages.into_iter().rev().collect::<Vec<_>>()}))
}
fn history(db:&Connection,p:&str,k:&str,t:&str,id:&str)->Result<Vec<Value>,String>{
 let mut q=db.prepare("SELECT id,input,reply_json,status,basis_json FROM preparation_conflict_turns WHERE project_id=?1 AND kind=?2 AND target_id=?3 AND item_id=?4 ORDER BY created_at,rowid").map_err(|e|e.to_string())?;
 let rows=q.query_map(params![p,k,t,id],|r|{let reply:String=r.get(2)?;let b:Value=serde_json::from_str(&r.get::<_,String>(4)?).unwrap_or(Value::Null);Ok(json!({"id":r.get::<_,String>(0)?,"input":r.get::<_,String>(1)?,"reply":serde_json::from_str::<Value>(&reply).unwrap_or(Value::Null),"status":r.get::<_,String>(3)?,"before":b["item"]["content"]}))}).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;Ok(rows)
}
#[tauri::command]pub fn load_preparation_conflict(app:AppHandle,project_id:String,kind:String,target_id:String,item_id:String)->Result<Value,String>{let db=database(&app)?;let b=basis(&db,&project_id,&kind,&target_id,&item_id)?;let(table,sessions,col)=tables(&kind)?;let mut q=db.prepare(&format!("SELECT c.id,c.title FROM {table} c JOIN {sessions} s ON s.id=c.session_id WHERE s.project_id=?1 AND s.{col}=?2 AND c.session_id=?3 AND c.id<>?4 AND c.status IN ('pending','deferred','provisional','unresolved') ORDER BY c.updated_at DESC")).map_err(|e|e.to_string())?;let siblings=q.query_map(params![project_id,target_id,b["item"]["sessionId"].as_str(),item_id],|r|Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;Ok(json!({"basis":b,"history":history(&db,&project_id,&kind,&target_id,&item_id)?,"siblings":siblings}))}

#[derive(Serialize,Deserialize,Clone)]#[serde(rename_all="camelCase")]
pub struct ConflictRequest{request_id:String,project_id:String,kind:String,target_id:String,item_id:String,input:String}
fn validate(v:&Value)->Result<(),String>{
 for key in ["understanding","difference","impacts"]{let s=v[key].as_str().unwrap_or("");if s.trim().is_empty()||s.chars().count()>3000{return Err(format!("回复的{key}缺失或过长，原问题保留"));}}
 let ready=v["ready"].as_bool().ok_or("回复未说明是否还有问题")?;let external=v["needsOtherChanges"].as_bool().ok_or("回复未说明是否涉及其他设定")?;
 if ready&&external{return Err("涉及其他正式设定的修改，不能直接标为待确认".into());}
 let proposal=v["proposal"].as_str().unwrap_or("");if ready&&(proposal.trim().is_empty()||proposal.chars().count()>16000){return Err("缺少完整调整稿，原问题保留".into());}
 if !ready&&v["nextQuestion"].as_str().unwrap_or("").trim().is_empty(){return Err("仍需讨论时必须明确剩下哪一点".into());}
 if !matches!(v["changeKind"].as_str(),Some("add"|"update"|"remove")){return Err("调整方式无效".into());}Ok(())
}
#[tauri::command]pub async fn discuss_preparation_conflict(app:AppHandle,request:ConflictRequest)->Result<(),String>{let r=request;if Uuid::parse_str(&r.request_id).is_err()||r.input.trim().is_empty()||r.input.chars().count()>6000{return Err("请输入这次想法（不超过6000字）".into());}let _guard=RequestGuard::acquire(&r.project_id)?;let db=database(&app)?;
 let old:Option<(String,String,String,String)>=db.query_row("SELECT input,basis_json,raw,status FROM preparation_conflict_turns WHERE id=?1 AND project_id=?2 AND kind=?3 AND target_id=?4 AND item_id=?5",params![r.request_id,r.project_id,r.kind,r.target_id,r.item_id],|x|Ok((x.get(0)?,x.get(1)?,x.get(2)?,x.get(3)?))).optional().map_err(|e|e.to_string())?;
 if let Some((input,_,_,status))=&old{if input!=&r.input{return Err("这次请求已经用于另一段话".into());}if matches!(status.as_str(),"completed"|"applied"){return Ok(());}}
 if old.is_none(){let used:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM preparation_conflict_turns WHERE id=?1)",[&r.request_id],|r|r.get(0)).map_err(|e|e.to_string())?;if used{return Err("请求标识已用于其他讨论，未改动任何内容".into());}}
 let b=if let Some((_,b,_,_))=&old{serde_json::from_str::<Value>(b).map_err(|_|"原讨论依据无法读取")?}else{let mut b=basis(&db,&r.project_id,&r.kind,&r.target_id,&r.item_id)?;if !editable(&b["item"]){return Err("这条内容已经处理，请重新载入".into());}b["history"]=json!(history(&db,&r.project_id,&r.kind,&r.target_id,&r.item_id)?);b};
 if b.to_string().chars().count()>120000{return Err("资料超出完整核对范围，未截断生成".into());}
 let provider=if r.kind=="outline"{selected_task_provider(&app,&db,"outline")?}else{selected_setting_provider(&app,&db,&r.target_id)?}.ok_or("请先配置当前讨论使用的模型")?;
 db.execute("INSERT OR IGNORE INTO preparation_conflict_turns(id,project_id,kind,target_id,item_id,input,basis_json,status,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,'running',?8)",params![r.request_id,r.project_id,r.kind,r.target_id,r.item_id,r.input,b.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;drop(db);
 let result:Result<(),String>=async{let raw=if let Some((_,_,raw,_))=old.filter(|x|!x.2.is_empty()){raw}else{let key=credential(&provider.id)?.get_password().map_err(|_|"无法读取模型密钥")?;let data=provider_response(&provider,&key,include_str!("conflicts_prompt.txt"),&json!({"basis":b,"authorInput":r.input})).await?;let raw=response_text(&data)?;database(&app)?.execute("UPDATE preparation_conflict_turns SET raw=?2 WHERE id=?1",params![r.request_id,raw]).map_err(|e|e.to_string())?;raw};let v=replies::parse(&raw)?;validate(&v)?;database(&app)?.execute("UPDATE preparation_conflict_turns SET reply_json=?2,status='completed' WHERE id=?1",params![r.request_id,v.to_string()]).map_err(|e|e.to_string())?;Ok(())}.await;
 if result.is_err(){database(&app)?.execute("UPDATE preparation_conflict_turns SET status='failed' WHERE id=?1 AND status='running'",[r.request_id]).map_err(|e|e.to_string())?;}result
}
fn apply(db:&mut Connection,p:&str,k:&str,t:&str,id:&str,turn_id:&str)->Result<(),String>{
 let tx=db.transaction().map_err(|e|e.to_string())?;
 let (raw,reply,status):(String,String,String)=tx.query_row("SELECT basis_json,reply_json,status FROM preparation_conflict_turns WHERE id=?1 AND project_id=?2 AND kind=?3 AND target_id=?4 AND item_id=?5",params![turn_id,p,k,t,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|"没有找到这次调整稿")?;if status=="applied"{return Ok(());}if status!="completed"{return Err("本次回复尚未完成".into());}
 let latest:String=tx.query_row("SELECT id FROM preparation_conflict_turns WHERE project_id=?1 AND kind=?2 AND target_id=?3 AND item_id=?4 ORDER BY created_at DESC,rowid DESC LIMIT 1",params![p,k,t,id],|r|r.get(0)).map_err(|e|e.to_string())?;if latest!=turn_id{return Err("已经继续讨论，请使用最新回复".into());}
 let old:Value=serde_json::from_str(&raw).map_err(|_|"原依据损坏")?;let v:Value=serde_json::from_str(&reply).map_err(|_|"调整稿无法读取")?;validate(&v)?;if v["ready"]!=true||v["needsOtherChanges"]==true{return Err("还有问题没解决，请先继续讨论".into());}
 let now=basis(&tx,p,k,t,id)?;for key in ["item","formal","outline","groupedOriginals","recentDiscussion"]{if old[key]!=now[key]{return Err("原条目或设定已变化，请重新讨论核对；调整稿仍保留".into());}}
 if !editable(&now["item"]){return Err("原条目已处理".into());}
 let at=chrono::Utc::now().to_rfc3339();let reason=format!("冲突讨论后的待确认调整：{}",v["understanding"].as_str().unwrap());
 if k=="outline"{tx.execute("UPDATE outline_changes SET content=?2,change_kind=?3,conflict_text='',reason=?4,status='pending',updated_at=?5 WHERE id=?1",params![id,v["proposal"].as_str(),v["changeKind"].as_str(),reason,at]).map_err(|e|e.to_string())?;}else{tx.execute("UPDATE setting_drafts SET content=?2,conflict_json='[]',reason=?3,status='provisional',updated_at=?4 WHERE id=?1",params![id,v["proposal"].as_str(),reason,at]).map_err(|e|e.to_string())?;}
 tx.execute("UPDATE preparation_conflict_turns SET status='applied' WHERE id=?1",[turn_id]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())
}
#[tauri::command]pub fn apply_preparation_conflict(app:AppHandle,project_id:String,kind:String,target_id:String,item_id:String,turn_id:String)->Result<(),String>{let _guard=RequestGuard::acquire(&project_id)?;apply(&mut database(&app)?,&project_id,&kind,&target_id,&item_id,&turn_id)}
#[tauri::command]pub fn group_preparation_conflicts(app:AppHandle,project_id:String,kind:String,target_id:String,item_id:String,child_ids:Vec<String>)->Result<(),String>{let _guard=RequestGuard::acquire(&project_id)?;group(&mut database(&app)?,&project_id,&kind,&target_id,&item_id,&child_ids)}
fn group(db:&mut Connection,p:&str,k:&str,t:&str,id:&str,children:&[String])->Result<(),String>{
 if children.is_empty()||children.len()>20{return Err("请选择1至20条确实属于同一问题的记录".into());}let tx=db.transaction().map_err(|e|e.to_string())?;let root=item(&tx,p,k,t,id)?;if !editable(&root){return Err("主条目已处理".into());}
 for child in children{if child==id{return Err("不能把条目归入自身".into());}let v=item(&tx,p,k,t,child)?;if !editable(&v)||v["sessionId"]!=root["sessionId"]||!links(&tx,p,k,t,child)?.is_empty(){return Err("只能归组当前会话中尚未处理、尚未成为其他问题分组的条目".into());}
 tx.execute("INSERT INTO preparation_conflict_links VALUES(?1,?2,?3,?4,?5,?6,?7)",params![child,id,p,k,t,v.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
 let(table,_,_)=tables(k)?;tx.execute(&format!("UPDATE {table} SET status='grouped',updated_at=?2 WHERE id=?1"),params![child,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
 }let(table,_,_)=tables(k)?;tx.execute(&format!("UPDATE {table} SET updated_at=?2 WHERE id=?1"),params![id,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())
}

#[cfg(test)]mod tests{
 use super::*;
 fn fixture()->Connection{
  let db=super::super::tests::test_db();super::super::workflow_tests::add_source_tables(&db);
  db.execute_batch("ALTER TABLE setting_drafts ADD COLUMN reason TEXT DEFAULT '';ALTER TABLE setting_drafts ADD COLUMN conflict_json TEXT DEFAULT '[]';
CREATE TABLE outline_changes(id TEXT PRIMARY KEY,session_id TEXT,title TEXT,content TEXT,status TEXT,source_text TEXT,reason TEXT,updated_at TEXT,change_kind TEXT,conflict_text TEXT,created_at TEXT);
INSERT INTO artifacts VALUES('a','p','outline','第一卷','原大纲','confirmed','{}','v1','v1');
INSERT INTO outline_sessions VALUES('s','p','a');
INSERT INTO outline_changes VALUES('one','s','危机','旧建议','pending','作者原话','原原因','v1','add','与旧内容不一致','v1');
INSERT INTO outline_changes VALUES('two','s','危机补充','另一种意见','pending','另一段原话','旧原因','v1','add','待处理','v1');").unwrap();db
 }
 fn reply()->Value{json!({"understanding":"保留核心，只改事件","difference":"原危机来自内部，调整为外部","impacts":"不修改其他设定","ready":true,"needsOtherChanges":false,"nextQuestion":"","proposal":"外部事件造成危机","changeKind":"add"})}
 fn save(db:&Connection,id:&str,v:Value){let b=basis(db,"p","outline","a","one").unwrap();db.execute("INSERT INTO preparation_conflict_turns VALUES(?1,'p','outline','a','one','作者意见',?2,'',?3,'completed','now')",params![id,b.to_string(),v.to_string()]).unwrap();}
 #[test]fn no_conflict_tokens_are_not_conflicts_but_warnings_remain(){for s in ["无。","没有冲突"," 无直接冲突； "]{assert!(clean_conflict(s).is_empty());}assert!(!clean_conflict("无直接冲突；但要先说明来源").is_empty());}
 #[test]fn discussion_apply_updates_one_item_without_promoting_or_duplicating(){
  let mut db=fixture();save(&db,"r",reply());apply(&mut db,"p","outline","a","one","r").unwrap();apply(&mut db,"p","outline","a","one","r").unwrap();
  let v=item(&db,"p","outline","a","one").unwrap();assert_eq!(v["content"],"外部事件造成危机");assert_eq!(v["status"],"pending");assert_eq!(v["conflict"],"");assert_eq!(v["sourceText"],"作者原话");assert_eq!(item(&db,"p","outline","a","two").unwrap()["content"],"另一种意见");
  assert_eq!(db.query_row("SELECT count(*) FROM outline_changes",[],|r|r.get::<_,i64>(0)).unwrap(),2);assert_eq!(editor_safety::read(&db,"p","a").unwrap().unwrap().content,"原大纲");assert!(check_resolution(&db,"p","outline","a","one").is_ok());
  db.execute("UPDATE memory_items SET content='后来改了正式设定'",[]).unwrap();assert!(check_resolution(&db,"p","outline","a","one").is_err());
 }
 #[test]fn stale_external_unresolved_and_foreign_proposals_cannot_apply(){
  let mut db=fixture();save(&db,"r",reply());assert!(apply(&mut db,"foreign","outline","a","one","r").is_err());db.execute("UPDATE outline_changes SET updated_at='new' WHERE id='one'",[]).unwrap();assert!(apply(&mut db,"p","outline","a","one","r").is_err());
  let mut v=reply();v["ready"]=json!(false);v["nextQuestion"]=json!("还需要决定来源");save(&db,"r2",v);assert!(apply(&mut db,"p","outline","a","one","r2").is_err());
  let mut v=reply();v["needsOtherChanges"]=json!(true);assert!(validate(&v).is_err());assert_eq!(item(&db,"p","outline","a","one").unwrap()["content"],"旧建议");
 }
 #[test]fn grouping_preserves_originals_and_is_atomic(){
  let mut db=fixture();assert!(group(&mut db,"p","outline","a","one",&["two".into(),"foreign".into()]).is_err());assert_eq!(item(&db,"p","outline","a","two").unwrap()["status"],"pending");
  group(&mut db,"p","outline","a","one",&["two".into()]).unwrap();assert_eq!(links(&db,"p","outline","a","one").unwrap()[0]["content"],"另一种意见");assert_eq!(item(&db,"p","outline","a","two").unwrap()["status"],"grouped");
  assert_eq!(item(&db,"p","outline","a","one").unwrap()["content"],"旧建议");
 }
 #[test]fn outline_extraction_reuses_explicit_id_even_if_title_changes(){
  let db=fixture();let turn=json!({"changes":[{"changeId":"one","title":"改名后的同一问题","content":"继续讨论的内容","changeKind":"add","conflict":"无。"}]});
  persist_outline_changes(&db,"s",&turn,"原话").unwrap();assert_eq!(item(&db,"p","outline","a","one").unwrap()["content"],"继续讨论的内容");assert_eq!(item(&db,"p","outline","a","one").unwrap()["conflict"],"");assert_eq!(db.query_row("SELECT count(*) FROM outline_changes",[],|r|r.get::<_,i64>(0)).unwrap(),2);
 }
 #[test]fn setting_resolution_stays_provisional_and_keeps_formal_memory(){
  let mut db=fixture();db.execute("INSERT INTO setting_sessions VALUES('ss','p','world','review')",[]).unwrap();
  db.execute("INSERT INTO setting_drafts(id,project_id,session_id,title,content,status,section,updated_at,source_text,reason,conflict_json) VALUES('d','p','ss','规则','旧建议','unresolved','world','v1','原话','原因','[{\"description\":\"冲突\"}]')",[]).unwrap();
  let b=basis(&db,"p","setting","world","d").unwrap();db.execute("INSERT INTO preparation_conflict_turns VALUES('sr','p','setting','world','d','本次意见',?1,'',?2,'completed','now')",params![b.to_string(),reply().to_string()]).unwrap();
  apply(&mut db,"p","setting","world","d","sr").unwrap();let d=item(&db,"p","setting","world","d").unwrap();assert_eq!(d["status"],"provisional");assert_eq!(d["conflict"],"[]");assert_eq!(db.query_row("SELECT content FROM memory_items WHERE id='m'",[],|r|r.get::<_,String>(0)).unwrap(),"林舟不怕黑。");
 }
}
