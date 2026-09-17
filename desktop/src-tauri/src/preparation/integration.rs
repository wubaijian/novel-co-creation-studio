use super::*;
use rusqlite::OptionalExtension;
#[derive(Serialize,Deserialize,Clone)]#[serde(rename_all="camelCase")]
pub struct Request{request_id:String,project_id:String,target_id:String,session_id:String,last_message_id:String,base_artifact:Artifact,entries:Vec<ReviewEntry>}
pub fn init(db:&Connection)->Result<(),String>{db.execute_batch("CREATE TABLE IF NOT EXISTS outline_integrations(id TEXT PRIMARY KEY,request_json TEXT NOT NULL,basis_json TEXT NOT NULL,raw TEXT NOT NULL DEFAULT '',result_json TEXT NOT NULL DEFAULT '',status TEXT NOT NULL,created_at TEXT NOT NULL);").map_err(|e|e.to_string())}

#[cfg(test)]mod tests{
 use super::*;
 fn request()->Request{serde_json::from_value(json!({"requestId":Uuid::new_v4().to_string(),"projectId":"p","targetId":"a","sessionId":"s","lastMessageId":"","baseArtifact":{"id":"a","projectId":"p","kind":"outline","title":"测试","content":"原稿","status":"provisional","metadataJson":"{}","updatedAt":"v1"},"entries":[{"id":"accept","title":"改动","content":"修改","decision":"confirm","expectedUpdatedAt":"v1"},{"id":"reject","title":"不用","content":"建议","decision":"reject","expectedUpdatedAt":"v1"},{"id":"later","title":"以后","content":"暂缓","decision":"later","expectedUpdatedAt":"v1"}]})).unwrap()}
 fn result()->Value{json!({"summary":"已落实采用项，未增加未来细节","content":"完整稿","includedIds":["accept"],"issues":[]})}
 fn fixture()->(Connection,Request){
  let db=super::super::tests::db();
  db.execute_batch("ALTER TABLE setting_drafts ADD COLUMN section TEXT DEFAULT '';ALTER TABLE setting_messages ADD COLUMN role TEXT DEFAULT '';ALTER TABLE setting_messages ADD COLUMN content TEXT DEFAULT '';ALTER TABLE outline_messages ADD COLUMN role TEXT DEFAULT '';ALTER TABLE outline_messages ADD COLUMN content TEXT DEFAULT '';ALTER TABLE setting_questions ADD COLUMN project_id TEXT;ALTER TABLE setting_questions ADD COLUMN section TEXT;
  CREATE TABLE decisions(id TEXT,project_id TEXT,title TEXT,content TEXT,status TEXT,created_at TEXT);
  CREATE TABLE character_profiles(id TEXT,name TEXT,project_id TEXT,role TEXT,status TEXT,updated_at TEXT);
  CREATE TABLE messages(id TEXT,project_id TEXT,role TEXT,content TEXT,created_at TEXT);
  CREATE TABLE setting_candidates(id TEXT,question_id TEXT,title TEXT,content TEXT,status TEXT,feedback TEXT,created_at TEXT);
  CREATE TABLE outline_candidates(id TEXT,question_id TEXT,title TEXT,content TEXT,status TEXT,feedback TEXT,created_at TEXT);
  INSERT INTO outline_changes VALUES('rejected','o','有冲突建议','不要采用','add','pending','','','矛盾','v1');").unwrap();
  cowrite::init(&db).unwrap();init(&db).unwrap();
  let mut r=request();r.session_id="o".into();r.base_artifact=editor_safety::read(&db,"p","a").unwrap().unwrap();
  r.entries=vec![ReviewEntry{id:"c".into(),title:"采用".into(),content:"新内容".into(),decision:"confirm".into(),expected_updated_at:"v1".into()},ReviewEntry{id:"rejected".into(),title:"不采用".into(),content:"不要采用".into(),decision:"reject".into(),expected_updated_at:"v1".into()}];(db,r)
 }
 #[test]fn snapshot_is_read_only_excludes_target_canon_and_rejected_conflicts(){
  let (db,mut r)=fixture();let b=snapshot(&db,&r).unwrap();assert!(b["formal"].as_array().unwrap().iter().all(|v|v["id"]!="a"));assert_eq!(editor_safety::read(&db,"p","a").unwrap().unwrap().content,"旧内容");
  r.entries[1].decision="confirm".into();assert!(snapshot(&db,&r).unwrap_err().contains("仍有冲突"));r.entries[1].decision="later".into();assert!(snapshot(&db,&r).is_ok());
 }
 #[test]fn integrated_commit_saves_exact_author_text_and_archives_old_version(){
  let (mut db,r)=fixture();let b=snapshot(&db,&r).unwrap();let v=json!({"content":"模型整合稿","summary":"整合说明","includedIds":["c"],"issues":[]});
  db.execute("INSERT INTO outline_integrations VALUES(?1,?2,?3,'',?4,'completed','now')",params![r.request_id,serde_json::to_string(&r).unwrap(),b.to_string(),v.to_string()]).unwrap();
  let mut save=ReviewRequest{operation_id:Uuid::new_v4().to_string(),project_id:r.project_id.clone(),kind:"outline".into(),target_id:r.target_id.clone(),session_id:r.session_id.clone(),last_message_id:r.last_message_id.clone(),entries:r.entries.clone(),questions:vec![],base_artifact:Some(r.base_artifact.clone()),outline_content:Some("作者在整合稿上手改后的全文".into()),integration_id:Some(r.request_id.clone())};
  save.entries[0].content="后来改选择".into();assert!(commit(&mut db,&save).is_err());assert_eq!(editor_safety::read(&db,"p","a").unwrap().unwrap().content,"旧内容");
  save.entries=r.entries;commit(&mut db,&save).unwrap();commit(&mut db,&save).unwrap();assert_eq!(editor_safety::read(&db,"p","a").unwrap().unwrap().content,"作者在整合稿上手改后的全文");assert_eq!(db.query_row("SELECT content FROM outline_snapshots",[],|x|x.get::<_,String>(0)).unwrap(),"旧内容");
 }
 #[test]fn complete_selection_only(){let r=request();assert!(validate(&result(),&r).is_ok());for ids in [json!([]),json!(["reject"]),json!(["accept","later"]),json!(["accept","accept"])]{let mut v=result();v["includedIds"]=ids;assert!(validate(&v,&r).is_err());}}
 #[test]fn conflicts_must_name_accepted_items(){let r=request();let mut v=result();v["issues"]=json!([{"itemIds":["accept"],"message":"与原设定存在具体矛盾"}]);assert!(validate(&v,&r).is_ok());for ids in [json!([]),json!(["reject"]),json!(["later"]),json!(["unknown"])]{v["issues"][0]["itemIds"]=ids;assert!(validate(&v,&r).is_err());}}
 #[test]fn incomplete_or_oversized_output_never_used(){let r=request();for (key,value) in [("summary",json!("")),("content",json!(" ")),("issues",Value::Null),("content",json!("文".repeat(40001)))]{let mut v=result();v[key]=value;assert!(validate(&v,&r).is_err());}}
 #[test]fn changed_choices_invalidate_saved_result(){let mut r=request();let v=result();r.entries[0].decision="reject".into();assert!(validate(&v,&r).is_err());}
 #[test]fn legacy_requests_still_roundtrip_without_integration_field(){let v=json!({"operationId":Uuid::new_v4().to_string(),"projectId":"p","kind":"outline","targetId":"a","sessionId":"s","lastMessageId":"","entries":[],"questions":[],"baseArtifact":null,"outlineContent":"稿"});let r:ReviewRequest=serde_json::from_value(v.clone()).unwrap();assert_eq!(serde_json::to_value(r).unwrap(),v);}
}
fn snapshot(db:&Connection,r:&Request)->Result<Value,String>{
 let a=editor_safety::read(db,&r.project_id,&r.target_id)?.ok_or("原大纲不存在")?;
 if a.kind!="outline"||matches!(a.status.as_str(),"trashed"|"published"|"final")||serde_json::to_value(&a).unwrap()!=serde_json::to_value(&r.base_artifact).unwrap(){return Err("原大纲已变化，请重新载入整理；原审阅稿保留".into());}
 let session:String=db.query_row("SELECT id FROM outline_sessions WHERE project_id=?1 AND artifact_id=?2 ORDER BY session_no DESC LIMIT 1",params![r.project_id,r.target_id],|x|x.get(0)).map_err(|_|"找不到当前讨论")?;
 if session!=r.session_id{return Err("讨论已更新，请重新载入".into());}
 let last=db.query_row("SELECT id FROM outline_messages WHERE session_id=?1 ORDER BY created_at DESC,rowid DESC LIMIT 1",[&session],|x|x.get::<_,String>(0)).unwrap_or_default();
 if last!=r.last_message_id{return Err("讨论记录已更新，请先重新核对选择".into());}
 let mut ids=std::collections::HashSet::new();let mut selected=Vec::new();
 for e in &r.entries{
  if !ids.insert(&e.id)||!matches!(e.decision.as_str(),"confirm"|"later"|"reject"){return Err("条目重复或选择无效".into());}
  let (updated,conflict,kind,status):(String,String,String,String)=db.query_row("SELECT updated_at,conflict_text,change_kind,status FROM outline_changes WHERE id=?1 AND session_id=?2",params![e.id,session],|x|Ok((x.get(0)?,x.get(1)?,x.get(2)?,x.get(3)?))).map_err(|_|"条目不属于当前大纲")?;
  if updated!=e.expected_updated_at||!matches!(status.as_str(),"pending"|"deferred"){return Err(format!("“{}”已变化，请重新核对",e.title));}
  if e.decision=="confirm"{if !cowrite::conflicts::clean_conflict(&conflict).is_empty(){return Err(format!("“{}”仍有冲突：请继续讨论，或改为以后再想／不采用",e.title));}cowrite::conflicts::check_resolution(db,&r.project_id,"outline",&r.target_id,&e.id)?;}
  selected.push(json!({"id":e.id,"title":e.title,"content":e.content,"decision":e.decision,"changeKind":kind}));
 }
 let formal=cowrite::context::catalogue(db,&r.project_id)?.into_iter().filter(|v|(v["authority"]=="confirmed"||v["authority"]=="identity")&&!(v["kind"]=="outline"&&v["id"]==r.target_id)).collect::<Vec<_>>();
 Ok(json!({"originalOutline":a,"entries":selected,"formal":formal}))
}
fn validate(v:&Value,r:&Request)->Result<(),String>{
 let summary=v["summary"].as_str().ok_or("缺少整合说明")?;if summary.trim().is_empty()||summary.chars().count()>4000{return Err("整合说明不完整".into());}
 let issues=v["issues"].as_array().ok_or("缺少核对结果")?;
 let selected=r.entries.iter().filter(|e|e.decision=="confirm").map(|e|e.id.as_str()).collect::<std::collections::HashSet<_>>();
 for i in issues{if i["message"].as_str().unwrap_or("").trim().is_empty(){return Err("问题说明不完整".into());}let ids=i["itemIds"].as_array().ok_or("缺少冲突条目")?;if ids.is_empty()||ids.iter().any(|id|!selected.contains(id.as_str().unwrap_or(""))){return Err("冲突引用了未采用或不存在的条目，未使用此结果".into());}}
 if issues.is_empty(){let content=v["content"].as_str().unwrap_or("");if content.trim().is_empty()||content.chars().count()>40000{return Err("完整大纲为空或过长，旧稿仍保留".into());}let covered=v["includedIds"].as_array().ok_or("缺少采用条目核对清单")?;let ids=covered.iter().filter_map(Value::as_str).collect::<std::collections::HashSet<_>>();if ids!=selected||ids.len()!=covered.len(){return Err("整合没有完整对应你的采用选择，旧稿仍保留".into());}}
 Ok(())
}
#[tauri::command]pub async fn integrate_preparation_outline(app:AppHandle,request:Request)->Result<Value,String>{
 let r=request;if Uuid::parse_str(&r.request_id).is_err()||r.entries.len()>200{return Err("整合请求无效".into());}
 let _guard=cowrite::RequestGuard::acquire(&r.project_id)?;let db=database(&app)?;init(&db)?;
 let encoded=serde_json::to_string(&r).map_err(|e|e.to_string())?;
 let old:Option<(String,String,String,String)>=db.query_row("SELECT request_json,basis_json,raw,result_json FROM outline_integrations WHERE id=?1",[&r.request_id],|x|Ok((x.get(0)?,x.get(1)?,x.get(2)?,x.get(3)?))).optional().map_err(|e|e.to_string())?;
 if let Some((input,_,_,result))=&old{if input!=&encoded{return Err("此请求已用于另一组选择".into());}if !result.is_empty(){return serde_json::from_str(result).map_err(|_|"已保存结果无法读取".into());}}
 let current=snapshot(&db,&r)?;
 let basis=if let Some((_,b,_,_))=&old{let previous=serde_json::from_str::<Value>(b).map_err(|_|"原整合依据无法读取")?;if previous!=current{return Err("原资料已变化，请结束旧请求后重新整合".into());}previous}else{current};
 if basis.to_string().chars().count()>160000{return Err("原资料超出完整整合范围，未截断处理".into());}
 let provider=selected_task_provider(&app,&db,"outline")?.ok_or("请先配置大纲使用的模型")?;
 db.execute("INSERT OR IGNORE INTO outline_integrations(id,request_json,basis_json,status,created_at) VALUES(?1,?2,?3,'running',?4)",params![r.request_id,encoded,basis.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;drop(db);
 let raw=if let Some((_,_,raw,_))=old.filter(|o|!o.2.is_empty()){raw}else{let key=credential(&provider.id)?.get_password().map_err(|_|"无法读取模型密钥")?;let response=cowrite::provider_response(&provider,&key,include_str!("integration_prompt.txt"),&basis).await?;let raw=cowrite::response_text(&response)?;database(&app)?.execute("UPDATE outline_integrations SET raw=?2 WHERE id=?1",params![r.request_id,raw]).map_err(|e|e.to_string())?;raw};
 let v=cowrite::replies::parse(&raw)?;validate(&v,&r)?;
 if snapshot(&database(&app)?,&r)?!=basis{return Err("生成期间资料已变化，回复已保存，请重新核对后重新整合".into());}
 database(&app)?.execute("UPDATE outline_integrations SET result_json=?2,status='completed' WHERE id=?1",params![r.request_id,v.to_string()]).map_err(|e|e.to_string())?;Ok(v)
}
pub(super) fn check_commit(db:&Connection,r:&ReviewRequest,id:&str)->Result<(),String>{
 let (input,basis,result):(String,String,String)=db.query_row("SELECT request_json,basis_json,result_json FROM outline_integrations WHERE id=?1 AND status='completed'",[id],|x|Ok((x.get(0)?,x.get(1)?,x.get(2)?))).map_err(|_|"找不到已完成的整合稿，请先整合全文")?;
 let old:Request=serde_json::from_str(&input).map_err(|_|"整合依据无法读取")?;
 if old.project_id!=r.project_id||old.target_id!=r.target_id||old.session_id!=r.session_id||old.last_message_id!=r.last_message_id||serde_json::to_value(&old.entries).unwrap()!=serde_json::to_value(&r.entries).unwrap(){return Err("整合后选择或条目已改变，请重新整合全文".into());}
 let v:Value=serde_json::from_str(&result).map_err(|_|"整合稿无法读取")?;validate(&v,&old)?;if !v["issues"].as_array().unwrap().is_empty(){return Err("采用的内容仍有矛盾，请先处理列出的问题".into());}
 if snapshot(db,&old)?!=serde_json::from_str::<Value>(&basis).map_err(|_|"原依据无法读取")?{return Err("整合后的资料已变化，请重新整合".into());}Ok(())
}
