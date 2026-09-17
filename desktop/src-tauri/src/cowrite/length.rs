use super::*;
use rusqlite::OptionalExtension;

pub fn init(db:&Connection)->Result<(),String>{db.execute_batch("CREATE TABLE IF NOT EXISTS cowrite_length_targets(project_id TEXT NOT NULL,scope TEXT NOT NULL,min_count INTEGER NOT NULL,max_count INTEGER NOT NULL,PRIMARY KEY(project_id,scope));
CREATE TABLE IF NOT EXISTS cowrite_length_acceptance(project_id TEXT NOT NULL,artifact_id TEXT NOT NULL,content TEXT NOT NULL,min_count INTEGER NOT NULL,max_count INTEGER NOT NULL,PRIMARY KEY(project_id,artifact_id));").map_err(|e|e.to_string())}

pub fn count(text:&str)->usize{text.chars().filter(|c|c.is_alphanumeric()).count()}
fn read(db:&Connection,project:&str,scope:&str)->Result<Option<Value>,String>{db.query_row("SELECT min_count,max_count FROM cowrite_length_targets WHERE project_id=?1 AND scope=?2",params![project,scope],|r|Ok(json!({"min":r.get::<_,i64>(0)?,"max":r.get::<_,i64>(1)?}))).optional().map_err(|e|e.to_string())}
pub fn target(db:&Connection,project:&str,chapter:&str)->Result<Value,String>{
 if chapter.is_empty(){return Ok(Value::Null);}
 if let Some(mut row)=read(db,project,chapter)?{row["source"]=json!("chapter");row["scope"]=json!(chapter);return Ok(row);}
 let book=read(db,project,"")?;let source=if book.is_some(){"book"}else{"default"};
 let mut row=book.unwrap_or(json!({"min":1500,"max":2500}));row["source"]=json!(source);row["scope"]=json!(chapter);Ok(row)
}
pub fn measure(text:&str,target:&Value)->Value{
 let n=count(text);let status=if !target.is_object(){"unset"}else if n<target["min"].as_u64().unwrap_or(0)as usize{"short"}else if n>target["max"].as_u64().unwrap_or(u64::MAX)as usize{"long"}else{"within"};
 json!({"count":n,"status":status,"target":target})
}
pub fn summary(db:&Connection,project:&str,chapter:&str,artifact:&str,content:&str)->Result<Value,String>{
 let t=target(db,project,chapter)?;let mut report=measure(content,&t);
 let accepted=if t.is_object()&&!artifact.is_empty(){db.query_row("SELECT EXISTS(SELECT 1 FROM cowrite_length_acceptance WHERE project_id=?1 AND artifact_id=?2 AND content=?3 AND min_count=?4 AND max_count=?5)",params![project,artifact,content,t["min"].as_i64(),t["max"].as_i64()],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())?}else{false};
 report["accepted"]=json!(accepted);report["book"]=read(db,project,"")?.unwrap_or(json!({"min":1500,"max":2500}));report["local"]=if chapter.is_empty(){Value::Null}else{read(db,project,chapter)?.unwrap_or(Value::Null)};Ok(report)
}
fn save(db:&mut Connection,project:&str,scope:&str,min:i64,max:i64,reset:bool,expected:i64)->Result<(),String>{
 ensure_state(db,project)?;let tx=db.transaction().map_err(|e|e.to_string())?;
 let revision:i64=tx.query_row("SELECT revision FROM cowrite_state WHERE project_id=?1",[project],|r|r.get(0)).map_err(|e|e.to_string())?;
 if revision!=expected{return Err("资料已变化，请重新打开字数设置；没有覆盖新设置".into());}
 if !scope.is_empty()&&!chapters::list(&tx,project)?.iter().any(|c|c["id"]==scope){return Err("这一章不属于当前故事".into());}
 if reset{tx.execute("DELETE FROM cowrite_length_targets WHERE project_id=?1 AND scope=?2",params![project,scope]).map_err(|e|e.to_string())?;}
 else{if min<100||max>20000||min>max{return Err("目标范围须在100至20000字之间，下限不能高于上限".into());}
 tx.execute("INSERT INTO cowrite_length_targets VALUES(?1,?2,?3,?4) ON CONFLICT(project_id,scope) DO UPDATE SET min_count=excluded.min_count,max_count=excluded.max_count",params![project,scope,min,max]).map_err(|e|e.to_string())?;}
 tx.execute("UPDATE cowrite_state SET revision=revision+1 WHERE project_id=?1",[project]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())
}
fn accept(db:&mut Connection,project:&str,artifact:&str,expected:i64)->Result<(),String>{
 ensure_state(db,project)?;let tx=db.transaction().map_err(|e|e.to_string())?;
 let(rev,current):(i64,String)=tx.query_row("SELECT revision,current_id FROM cowrite_state WHERE project_id=?1",[project],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())?;
 if rev!=expected||current!=artifact{return Err("当前稿子已变化，请重新核对后保留篇幅".into());}
 let chapter=chapters::active(&tx,project)?.ok_or("请先进入一章")?;
 let t=target(&tx,project,chapter["id"].as_str().unwrap())?;let(_,content,_)=versions::read_draft(&tx,project,artifact)?;
 tx.execute("INSERT INTO cowrite_length_acceptance VALUES(?1,?2,?3,?4,?5) ON CONFLICT(project_id,artifact_id) DO UPDATE SET content=excluded.content,min_count=excluded.min_count,max_count=excluded.max_count",params![project,artifact,content,t["min"].as_i64(),t["max"].as_i64()]).map_err(|e|e.to_string())?;
 tx.execute("UPDATE cowrite_state SET revision=revision+1 WHERE project_id=?1",[project]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())
}
#[tauri::command]pub fn save_cowrite_length(app:AppHandle,project_id:String,scope:String,min:i64,max:i64,reset:bool,expected_revision:i64)->Result<(),String>{let mut db=database(&app)?;save(&mut db,&project_id,&scope,min,max,reset,expected_revision)}
#[tauri::command]pub fn accept_cowrite_length(app:AppHandle,project_id:String,artifact_id:String,expected_revision:i64)->Result<(),String>{let mut db=database(&app)?;accept(&mut db,&project_id,&artifact_id,expected_revision)}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn changed_target_during_generation_keeps_late_draft_separate(){
  let mut db=super::super::tests::test_db();let c=chapters::open(&mut db,"p","first","",0).unwrap();let id=c["id"].as_str().unwrap();let t=target(&db,"p",id).unwrap();let scope=json!({"chapter":c,"mode":"new","contextSnapshot":{"editScope":{"chapter":c,"lengthTarget":t}}});
  begin_turn(&mut db,"p","late","写第一章",1,"","",&scope).unwrap();save(&mut db,"p","",2500,3500,false,1).unwrap();let r=complete_turn(&mut db,"p","late",1,"",json!({"action":"write","title":"晚回的新稿","draft":"新正文","reply":"完成","nextStep":"核对"})).unwrap();assert_eq!(r["savedAsAlternate"],true);assert_eq!(r["sourceSnapshotStale"],true);assert_eq!(target(&db,"p",id).unwrap()["min"],2500);assert_eq!(db.query_row("SELECT current_id FROM cowrite_state",[],|r|r.get::<_,String>(0)).unwrap(),"");assert_eq!(versions::read_draft(&db,"p",r["artifactId"].as_str().unwrap()).unwrap().1,"新正文");
 }
 #[test]fn count_is_explicit_and_unicode_safe(){assert_eq!(count("中 文，abc12！\n🙂𠀀"),8);assert_eq!(measure("甲",&json!({"min":2,"max":3}))["status"],"short");assert_eq!(measure("甲乙丙丁",&json!({"min":2,"max":3}))["status"],"long");assert_eq!(measure("甲乙",&json!({"min":2,"max":3}))["status"],"within");assert_eq!(measure("甲",&Value::Null)["status"],"unset");}
 #[test]fn book_defaults_chapter_override_reset_and_foreign_guard(){let mut db=super::super::tests::test_db();let c=chapters::open(&mut db,"p","first","",0).unwrap();let id=c["id"].as_str().unwrap();assert_eq!(target(&db,"p",id).unwrap()["min"],1500);save(&mut db,"p","",2500,3500,false,1).unwrap();assert_eq!(target(&db,"p",id).unwrap()["min"],2500);save(&mut db,"p",id,1000,1600,false,2).unwrap();assert_eq!(target(&db,"p",id).unwrap()["source"],"chapter");assert!(save(&mut db,"p","foreign",1000,2000,false,3).is_err());assert!(save(&mut db,"p",id,3000,2000,false,3).is_err());assert!(save(&mut db,"p",id,1000,2000,false,1).is_err());save(&mut db,"p",id,0,0,true,3).unwrap();assert_eq!(target(&db,"p",id).unwrap()["max"],3500);assert!(target(&db,"p","").unwrap().is_null());}
 #[test]fn keeping_length_is_not_adopting_or_editing_and_expires_on_change(){let mut db=super::super::tests::test_db();let c=chapters::open(&mut db,"p","first","",0).unwrap();let id=c["id"].as_str().unwrap();db.execute("INSERT INTO artifacts VALUES('a','p','chapter','测试','原文','final','{}','now','now')",[]).unwrap();db.execute("UPDATE cowrite_state SET current_id='a'",[]).unwrap();accept(&mut db,"p","a",1).unwrap();assert_eq!(summary(&db,"p",id,"a","原文").unwrap()["accepted"],true);assert_eq!(summary(&db,"p",id,"a","改过的原文").unwrap()["accepted"],false);save(&mut db,"p","",2000,3000,false,2).unwrap();assert_eq!(summary(&db,"p",id,"a","原文").unwrap()["accepted"],false);assert_eq!(versions::read_draft(&db,"p","a").unwrap().1,"原文");assert_eq!(versions::read_draft(&db,"p","a").unwrap().2,"final");assert!(chapters::list(&db,"p").unwrap()[0]["usedId"].as_str().unwrap().is_empty());}
}
