use super::*;

pub fn init(db:&Connection)->Result<(),String>{
 db.execute_batch("CREATE TABLE IF NOT EXISTS cowrite_requests(id TEXT PRIMARY KEY,base_id TEXT NOT NULL,base_content TEXT NOT NULL,scope_json TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS cowrite_versions(artifact_id TEXT PRIMARY KEY,project_id TEXT NOT NULL,root_id TEXT NOT NULL,parent_id TEXT NOT NULL,ordinal INTEGER NOT NULL,content_snapshot TEXT NOT NULL,title_snapshot TEXT NOT NULL,changes_json TEXT NOT NULL,created_at TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS cowrite_heads(root_id TEXT PRIMARY KEY,project_id TEXT NOT NULL,adopted_id TEXT NOT NULL DEFAULT '');
 CREATE TABLE IF NOT EXISTS cowrite_adoptions(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,root_id TEXT NOT NULL,previous_id TEXT NOT NULL,adopted_id TEXT NOT NULL,undone INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL);").map_err(|e|e.to_string())
}

fn revision(db:&Connection,project:&str,expected:i64)->Result<(),String>{let actual:i64=db.query_row("SELECT revision FROM cowrite_state WHERE project_id=?1",[project],|r|r.get(0)).map_err(|e|e.to_string())?;if actual!=expected{return Err("稿件状态已经变化，请重新查看后再操作".into());}Ok(())}

pub fn read_draft(db:&Connection,project:&str,id:&str)->Result<(String,String,String),String>{
 db.query_row("SELECT title,content,status FROM artifacts WHERE id=?1 AND project_id=?2 AND kind='chapter' AND status NOT IN ('trashed','rejected','deprecated')",params![id,project],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|"这份稿件已不在当前故事中，请重新选择".into())
}

pub fn ensure_version(db:&Connection,project:&str,id:&str)->Result<String,String>{
 let(title,content,_)=read_draft(db,project,id)?;
 db.execute("INSERT OR IGNORE INTO cowrite_versions(artifact_id,project_id,root_id,parent_id,ordinal,content_snapshot,title_snapshot,changes_json,created_at) VALUES(?1,?2,?1,'',1,?3,?4,'[]',?5)",params![id,project,content,title,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
 let root:String=db.query_row("SELECT root_id FROM cowrite_versions WHERE artifact_id=?1 AND project_id=?2",params![id,project],|r|r.get(0)).map_err(|e|e.to_string())?;
 db.execute("INSERT OR IGNORE INTO cowrite_heads(root_id,project_id) VALUES(?1,?2)",params![root,project]).map_err(|e|e.to_string())?;Ok(root)
}

pub fn register(db:&Connection,project:&str,id:&str,base_id:&str,base_content:&str,reply:&Value)->Result<(),String>{
 let root=if base_id.is_empty(){id.to_string()}else{match db.query_row("SELECT root_id FROM cowrite_versions WHERE artifact_id=?1 AND project_id=?2",params![base_id,project],|r|r.get::<_,String>(0)){Ok(root)=>root,Err(_)=>ensure_version(db,project,base_id)?}};
 let ordinal:i64=db.query_row("SELECT COALESCE(MAX(ordinal),0)+1 FROM cowrite_versions WHERE project_id=?1 AND root_id=?2",params![project,root],|r|r.get(0)).map_err(|e|e.to_string())?;
 // Keep the precise base used for comparison even if the old module edits that artifact later.
 let change=json!({"baseContent":base_content,"changes":reply["changes"],"scope":reply["editScope"]});
 db.execute("INSERT INTO cowrite_versions(artifact_id,project_id,root_id,parent_id,ordinal,content_snapshot,title_snapshot,changes_json,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![id,project,root,base_id,ordinal,reply["draft"].as_str().unwrap_or(""),reply["title"].as_str().unwrap_or("共创稿"),change.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
 db.execute("INSERT OR IGNORE INTO cowrite_heads(root_id,project_id) VALUES(?1,?2)",params![root,project]).map_err(|e|e.to_string())?;Ok(())
}

pub fn list(db:&Connection,project:&str)->Result<Vec<Value>,String>{
 let mut stmt=db.prepare("SELECT v.artifact_id,v.root_id,v.parent_id,v.ordinal,v.content_snapshot,v.title_snapshot,v.changes_json,h.adopted_id,a.content,v.created_at FROM cowrite_versions v JOIN artifacts a ON a.id=v.artifact_id LEFT JOIN cowrite_heads h ON h.root_id=v.root_id WHERE v.project_id=?1 ORDER BY v.created_at DESC").map_err(|e|e.to_string())?;
 let rows=stmt.query_map([project],|r|{let raw:String=r.get(6)?;let content:String=r.get(4)?;Ok(json!({"id":r.get::<_,String>(0)?,"rootId":r.get::<_,String>(1)?,"parentId":r.get::<_,String>(2)?,"ordinal":r.get::<_,i64>(3)?,"content":content,"title":r.get::<_,String>(5)?,"comparison":serde_json::from_str::<Value>(&raw).unwrap_or(json!({})),"adoptedId":r.get::<_,Option<String>>(7)?.unwrap_or_default(),"externallyChanged":content!=r.get::<_,String>(8)?,"createdAt":r.get::<_,String>(9)?}))}).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;Ok(rows)
}

pub(super) fn adopt(db:&mut Connection,project:&str,id:&str,expected:i64)->Result<(),String>{
 let tx=db.transaction().map_err(|e|e.to_string())?;revision(&tx,project,expected)?;
 let(_,content,_)=read_draft(&tx,project,id)?;let root=ensure_version(&tx,project,id)?;
 let snapshot:String=tx.query_row("SELECT content_snapshot FROM cowrite_versions WHERE artifact_id=?1",[id],|r|r.get(0)).map_err(|e|e.to_string())?;
 if content!=snapshot{return Err("这份稿子在原正文页面改过，不能按旧快照采用。请先根据当前内容再试一版，再核对采用。".into());}
 let old:String=tx.query_row("SELECT adopted_id FROM cowrite_heads WHERE root_id=?1",[&root],|r|r.get(0)).map_err(|e|e.to_string())?;
 if old==id{chapters::use_version(&tx,project,id,id)?;chapters::select_version(&tx,project,id)?;tx.execute("UPDATE cowrite_state SET current_id=?2,revision=revision+1 WHERE project_id=?1",params![project,id]).map_err(|e|e.to_string())?;prose::after_adopt(&tx,project);return tx.commit().map_err(|e|e.to_string());}
 let now=chrono::Utc::now().to_rfc3339();
 tx.execute("INSERT INTO cowrite_adoptions(id,project_id,root_id,previous_id,adopted_id,created_at) VALUES(?1,?2,?3,?4,?5,?6)",params![Uuid::new_v4().to_string(),project,root,old,id,now]).map_err(|e|e.to_string())?;
 tx.execute("UPDATE cowrite_heads SET adopted_id=?2 WHERE root_id=?1",params![root,id]).map_err(|e|e.to_string())?;
 tx.execute("UPDATE cowrite_state SET current_id=?2,revision=revision+1,updated_at=?3 WHERE project_id=?1",params![project,id,now]).map_err(|e|e.to_string())?;
 chapters::select_version(&tx,project,id)?;
 chapters::use_version(&tx,project,id,id)?;
 prose::after_adopt(&tx,project);
 record_creation_event(&tx,project,"cowrite_adopted","采用共创工作稿","采用确定工作版本；已提取且无待核对问题的正文资料随稿沿用，不覆盖作者设定","chapter",id,"draft",&json!({"previousId":old,"rootId":root}).to_string())?;
 tx.commit().map_err(|e|e.to_string())
}

pub(super) fn undo(db:&mut Connection,project:&str,id:&str,expected:i64)->Result<(),String>{
 let tx=db.transaction().map_err(|e|e.to_string())?;revision(&tx,project,expected)?;
 let root=ensure_version(&tx,project,id)?;
 let(event,previous,adopted):(String,String,String)=tx.query_row("SELECT id,previous_id,adopted_id FROM cowrite_adoptions WHERE project_id=?1 AND root_id=?2 AND undone=0 ORDER BY created_at DESC,rowid DESC LIMIT 1",params![project,root],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|"这个片段还没有可撤回的采用记录")?;
 let active:String=tx.query_row("SELECT adopted_id FROM cowrite_heads WHERE root_id=?1",[&root],|r|r.get(0)).map_err(|e|e.to_string())?;
 if active!=adopted{return Err("采用记录已经变化，请刷新后再试".into());}
 if !previous.is_empty(){let(_,content,_)=read_draft(&tx,project,&previous)?;let snapshot:String=tx.query_row("SELECT content_snapshot FROM cowrite_versions WHERE artifact_id=?1",[&previous],|r|r.get(0)).map_err(|e|e.to_string())?;if content!=snapshot{return Err("上一工作稿已被外部修改，先查看历史对照，不自动切换".into());}}
 tx.execute("UPDATE cowrite_heads SET adopted_id=?2 WHERE root_id=?1",params![root,previous]).map_err(|e|e.to_string())?;
 tx.execute("UPDATE cowrite_adoptions SET undone=1 WHERE id=?1",[event]).map_err(|e|e.to_string())?;
 tx.execute("UPDATE cowrite_state SET current_id=CASE WHEN ?2='' THEN current_id ELSE ?2 END,revision=revision+1,updated_at=?3 WHERE project_id=?1",params![project,previous,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
 if !previous.is_empty(){chapters::select_version(&tx,project,&previous)?;}
 chapters::use_version(&tx,project,id,&previous)?;
 record_creation_event(&tx,project,"cowrite_adoption_undone","撤回采用","稿件均保留，仅撤回工作稿选择","chapter",id,"draft",&json!({"restoredId":previous}).to_string())?;
 tx.commit().map_err(|e|e.to_string())
}

#[tauri::command]
pub fn adopt_cowrite_version(app:AppHandle,project_id:String,artifact_id:String,expected_revision:i64)->Result<(),String>{let mut db=database(&app)?;adopt(&mut db,&project_id,&artifact_id,expected_revision)?;drop(db);prose::after_save(&app,&project_id,&artifact_id);Ok(())}
#[tauri::command]
pub fn undo_cowrite_adoption(app:AppHandle,project_id:String,artifact_id:String,expected_revision:i64)->Result<(),String>{let mut db=database(&app)?;undo(&mut db,&project_id,&artifact_id,expected_revision)}

#[cfg(test)] mod tests {
 use super::*;
 #[test] fn adopt_undo_never_changes_prose_or_final_status(){
  let mut db=super::super::tests::test_db();ensure_state(&db,"p").unwrap();
  db.execute("INSERT INTO artifacts VALUES('a','p','chapter','稿','原文','final','{}','now','now')",[]).unwrap();
  db.execute("INSERT INTO artifacts VALUES('b','p','chapter','稿','新文','draft','{}','now','now')",[]).unwrap();
  ensure_version(&db,"p","a").unwrap();register(&db,"p","b","a","原文",&json!({"draft":"新文","title":"稿"})).unwrap();
  adopt(&mut db,"p","a",0).unwrap();adopt(&mut db,"p","b",1).unwrap();undo(&mut db,"p","b",2).unwrap();
  assert_eq!(db.query_row("SELECT adopted_id FROM cowrite_heads WHERE root_id='a'",[],|r|r.get::<_,String>(0)).unwrap(),"a");
  assert_eq!(read_draft(&db,"p","a").unwrap(),("稿".into(),"原文".into(),"final".into()));
  assert!(adopt(&mut db,"other","a",0).is_err());assert!(adopt(&mut db,"p","b",0).is_err());
  db.execute("UPDATE artifacts SET content='外部改动' WHERE id='b'",[]).unwrap();assert!(adopt(&mut db,"p","b",3).is_err());
 }
}
