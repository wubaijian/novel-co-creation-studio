use super::*;

pub fn read(db:&Connection,project:&str,id:&str)->Result<Option<Artifact>,String>{
 use rusqlite::OptionalExtension;
 db.query_row("SELECT id,project_id,kind,title,content,status,metadata_json,updated_at FROM artifacts WHERE id=?1 AND project_id=?2",params![id,project],|r|Ok(Artifact{id:r.get(0)?,project_id:r.get(1)?,kind:r.get(2)?,title:r.get(3)?,content:r.get(4)?,status:r.get(5)?,metadata_json:r.get(6)?,updated_at:r.get(7)?})).optional().map_err(|e|e.to_string())
}
pub fn same(a:&Artifact,b:&Artifact)->bool{a.id==b.id&&a.project_id==b.project_id&&a.kind==b.kind&&a.title==b.title&&a.content==b.content&&a.status==b.status&&a.metadata_json==b.metadata_json}

pub fn link_chapter(db:&Connection,a:&Artifact)->Result<(),String>{
 let m:Value=serde_json::from_str(&a.metadata_json).unwrap_or(json!({}));
 let parent=m["branchSourceId"].as_str().or_else(||m["parentVersionId"].as_str()).unwrap_or("");
 let prior=if parent.is_empty(){None}else{read(db,&a.project_id,parent)?};
 if !parent.is_empty()&&prior.as_ref().is_none_or(|p|p.kind!="chapter"){return Err("原稿不在当前故事中，无法关联修订稿".into());}
 let chapter:String=if !parent.is_empty(){db.query_row("SELECT chapter_id FROM cowrite_chapter_drafts WHERE artifact_id=?1",[parent],|r|r.get(0)).unwrap_or_default()}else{String::new()};
 let claimed=m["cowriteChapterId"].as_str().unwrap_or("");
 let chapter=if chapter.is_empty(){claimed.to_string()}else{if !claimed.is_empty()&&claimed!=chapter{return Err("修订稿的章节关联与原稿不同，未保存".into());}chapter};
 if !chapter.is_empty(){let valid:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM cowrite_chapters WHERE id=?1 AND project_id=?2)",params![chapter,a.project_id],|r|r.get(0)).map_err(|e|e.to_string())?;if !valid{return Err("无法找到原章节，未保存到其他章节".into());}}
 let before=prior.as_ref().map(|p|p.content.as_str()).unwrap_or("");
 let reply=json!({"title":a.title,"draft":a.content,"changes":[{"before":before,"after":a.content,"label":"手改或另存版本"}],"editScope":{"mode":"whole","label":"手改或另存"}});
 cowrite::versions::register(db,&a.project_id,&a.id,parent,before,&reply)?;
 if !chapter.is_empty(){db.execute("INSERT OR IGNORE INTO cowrite_chapter_drafts(artifact_id,chapter_id) VALUES(?1,?2)",params![a.id,chapter]).map_err(|e|e.to_string())?;}
 Ok(())
}

pub fn save(db:&mut Connection,operation:&str,artifact:Artifact,base:Option<Artifact>)->Result<Artifact,String>{
 if Uuid::parse_str(operation).is_err(){return Err("保存标识无效".into());}
 let tx=db.transaction().map_err(|e|e.to_string())?;
 tx.execute_batch("CREATE TABLE IF NOT EXISTS editor_save_receipts(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,request_json TEXT NOT NULL,result_json TEXT NOT NULL);").map_err(|e|e.to_string())?;
 let request=serde_json::to_string(&json!({"artifact":artifact,"base":base})).map_err(|e|e.to_string())?;
 if let Ok((project,old,result))=tx.query_row("SELECT project_id,request_json,result_json FROM editor_save_receipts WHERE id=?1",[operation],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))){
   if project!=artifact.project_id||old!=request{return Err("这次保存的内容已变化，请从恢复草稿核对后重试".into());}
   return serde_json::from_str(&result).map_err(|e|e.to_string());
 }
 if let Some(ref expected)=base {
   if expected.id!=artifact.id||expected.project_id!=artifact.project_id{return Err("保存目标不匹配".into());}
   let actual=read(&tx,&artifact.project_id,&artifact.id)?.ok_or("原稿已不存在；你的修改仍在恢复草稿中")?;
   if !same(&actual,expected)||actual.updated_at!=expected.updated_at{return Err("原稿已在其他位置变化，未覆盖。请从恢复草稿核对后另存。".into());}
 }else if !artifact.id.is_empty(){return Err("缺少原稿快照，不能覆盖已有内容".into());}
 let saved=persist_artifact(&tx,artifact)?;
 tx.execute("INSERT INTO editor_save_receipts VALUES(?1,?2,?3,?4)",params![operation,saved.project_id,request,serde_json::to_string(&saved).map_err(|e|e.to_string())?]).map_err(|e|e.to_string())?;
 tx.commit().map_err(|e|e.to_string())?;Ok(saved)
}
#[tauri::command]
pub fn save_editor_draft(app:AppHandle,operation_id:String,artifact:Artifact,base:Option<Artifact>)->Result<Artifact,String>{let saved=save(&mut database(&app)?,&operation_id,artifact,base)?;if saved.kind=="chapter"{cowrite::prose::after_save(&app,&saved.project_id,&saved.id);}Ok(saved)}

pub fn write_new(path:&std::path::Path,content:&[u8])->Result<(),String>{
 use std::io::Write;
 let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|format!("无法创建新导出文件，未覆盖已有文件：{e}"))?;
 f.write_all(content).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}

#[cfg(test)] mod tests{
 use super::*;
 fn db()->Connection{let db=Connection::open_in_memory().unwrap();db.execute_batch("CREATE TABLE projects(id TEXT PRIMARY KEY,updated_at TEXT);INSERT INTO projects VALUES('p','now');CREATE TABLE artifacts(id TEXT PRIMARY KEY,project_id TEXT,kind TEXT,title TEXT,content TEXT,status TEXT,metadata_json TEXT,created_at TEXT,updated_at TEXT);CREATE TABLE creation_events(id TEXT PRIMARY KEY,project_id TEXT,event_type TEXT,title TEXT,summary TEXT,source_kind TEXT,source_id TEXT,status TEXT,metadata_json TEXT,dedupe_key TEXT UNIQUE,created_at TEXT);").unwrap();cowrite::init(&db).unwrap();db}
 fn draft()->Artifact{Artifact{id:"".into(),project_id:"p".into(),kind:"chapter".into(),title:"测试".into(),content:"原文".into(),status:"final".into(),metadata_json:"{}".into(),updated_at:"".into()}}
 #[test] fn manual_edit_preserves_final_and_is_idempotent(){
   let mut db=db();let original=persist_artifact(&db,draft()).unwrap();
   let mut changed=original.clone();changed.content="手改正文".into();let op=Uuid::new_v4().to_string();
   let saved=save(&mut db,&op,changed.clone(),Some(original.clone())).unwrap();
   assert_ne!(saved.id,original.id);assert_eq!(saved.status,"revision");
   assert_eq!(read(&db,"p",&original.id).unwrap().unwrap().content,"原文");assert_eq!(read(&db,"p",&original.id).unwrap().unwrap().status,"final");
   assert_eq!(save(&mut db,&op,changed,Some(original)).unwrap().id,saved.id);
   assert_eq!(db.query_row("SELECT count(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),2);
   let version=cowrite::versions::list(&db,"p").unwrap();assert!(!version.iter().find(|v|v["id"]==saved.id).unwrap()["externallyChanged"].as_bool().unwrap());
 }
 #[test] fn merely_viewing_does_not_touch_timestamp(){let db=db();let original=persist_artifact(&db,draft()).unwrap();let saved=persist_artifact(&db,original.clone()).unwrap();assert_eq!(saved.updated_at,original.updated_at);assert_eq!(db.query_row("SELECT count(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),1);}
 #[test] fn stale_save_is_rejected_without_overwrite(){let mut db=db();let mut d=draft();d.kind="voice".into();let original=persist_artifact(&db,d).unwrap();db.execute("UPDATE artifacts SET content='别处新内容' WHERE id=?1",[&original.id]).unwrap();let mut changed=original.clone();changed.content="旧页手改".into();assert!(save(&mut db,&Uuid::new_v4().to_string(),changed,Some(original.clone())).is_err());assert_eq!(read(&db,"p",&original.id).unwrap().unwrap().content,"别处新内容");}
 #[test] fn old_page_and_branch_revisions_keep_chapter_membership(){
   let db=db();db.execute("INSERT INTO cowrite_chapters(id,project_id,number,created_at) VALUES('c','p',1,'now')",[]).unwrap();
   let mut d=draft();d.metadata_json=json!({"cowriteChapterId":"c"}).to_string();let a=persist_artifact(&db,d).unwrap();
   let mut edited=a.clone();edited.content="手改".into();let b=persist_artifact(&db,edited).unwrap();
   let mut branch=b.clone();branch.id.clear();branch.content="备用方案".into();branch.metadata_json=json!({"cowriteChapterId":"c","branchSourceId":b.id,"parentVersionId":a.id}).to_string();let c=persist_artifact(&db,branch).unwrap();
   assert_eq!(db.query_row("SELECT count(*) FROM cowrite_chapter_drafts WHERE chapter_id='c'",[],|r|r.get::<_,i64>(0)).unwrap(),3);
   let versions=cowrite::versions::list(&db,"p").unwrap();assert_eq!(versions.iter().find(|v|v["id"]==c.id).unwrap()["parentId"],b.id);
 }
 #[test] fn new_draft_retry_creates_one_record(){let mut db=db();let id=Uuid::new_v4().to_string();let a=save(&mut db,&id,draft(),None).unwrap();assert_eq!(save(&mut db,&id,draft(),None).unwrap().id,a.id);}
 #[test] fn export_never_overwrites_existing_file(){let path=std::env::temp_dir().join(format!("novel-export-test-{}.txt",Uuid::new_v4()));write_new(&path,b"first").unwrap();assert!(write_new(&path,b"second").is_err());assert_eq!(std::fs::read(&path).unwrap(),b"first");std::fs::remove_file(path).unwrap();}
}
