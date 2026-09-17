use super::*;
pub fn scope(db:&Connection,project:&str,request:&str,input:&str,base:&str,content:&str,current:&Value,latest:bool)->Result<Value,String>{
 let(old_input,status,old_base,old_content,raw):(String,String,String,String,String)=db.query_row("SELECT t.input,t.status,r.base_id,r.base_content,r.scope_json FROM cowrite_turns t JOIN cowrite_requests r ON r.id=t.id WHERE t.project_id=?1 AND t.id=?2",params![project,request],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(|_|"找不到这条原请求，请返回所属章节核对")?;
 if status=="completed"{return Err("这条请求已经完成，请重新载入保存结果，不要重复生成".into());}
 if old_input!=input{return Err("重试输入已改变，请作为新的想法发送".into());}
 if old_base!=base||old_content!=content{return Err("这条请求针对另一份原稿。请切回原稿，或在眼前稿子重新提出要求；不会把旧改稿范围套到新稿。".into());}
 let mut original:Value=serde_json::from_str(&raw).map_err(|_|"无法读取原请求范围")?;
 if original["chapter"]["id"]!=current["chapter"]["id"]||original["discussionArea"].as_str().unwrap_or("chapter")!=current["discussionArea"].as_str().unwrap_or("chapter"){return Err("这条请求属于另一章，请先回到那一章重试".into());}
 let narrow=current["mode"]=="talk"&&(explicit_intent(input)=="talk"||original["mode"]=="auto");
 if !latest{
  let changed=original["lengthTarget"]!=current["lengthTarget"]||!context::still_current(db,project,&original["contextSnapshot"])?||original["chapter"]!=current["chapter"]||(narrow&&original["mode"]!="talk");
  if changed{return Err("原请求的资料、字数或处理规则已经变化，本次未调用模型。请点“按最新要求重试”，核对当前稿件后再生成。".into());}
 }else{
  original["chapter"]=current["chapter"].clone();original["lengthTarget"]=current["lengthTarget"].clone();
  // Fresh sources never expand the old edit permission. A newly recognized question can only narrow it.
  if narrow{original["mode"]=json!("talk");original.as_object_mut().map(|o|o.remove("revisionConfirmation"));}
 }
 original.as_object_mut().map(|o|o.remove("contextSnapshot"));Ok(original)
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn confirmed_whole_and_selected_range_keep_explicit_permission_on_retry(){for mode in ["whole","range"]{let mut db=super::super::tests::test_db();ensure_state(&db,"p").unwrap();let old=json!({"mode":mode,"chapter":{"id":"c"},"revisionConfirmation":{"goal":"rewrite"},"start":0,"end":3});begin_turn(&mut db,"p","f","更生动一些",0,"","",&old).unwrap();let current=json!({"mode":"talk","chapter":{"id":"c"}});assert_eq!(scope(&db,"p","f","更生动一些","","",&current,false).unwrap()["mode"],mode);assert_eq!(scope(&db,"p","f","更生动一些","","",&current,true).unwrap()["mode"],mode);}}
 #[test]fn explanation_retry_narrows_legacy_permission(){let mut db=super::super::tests::test_db();ensure_state(&db,"p").unwrap();let old=json!({"mode":"whole","revisionConfirmation":{"goal":"rewrite"}});begin_turn(&mut db,"p","f","整稿重写是什么意思？",0,"","",&old).unwrap();let current=json!({"mode":"talk"});assert!(scope(&db,"p","f","整稿重写是什么意思？","","",&current,false).is_err());let new=scope(&db,"p","f","整稿重写是什么意思？","","",&current,true).unwrap();assert_eq!(new["mode"],"talk");assert!(new["revisionConfirmation"].is_null());}
 #[test]fn fresh_retry_updates_target_but_never_changes_original_record_or_boundary(){let mut db=super::super::tests::test_db();ensure_state(&db,"p").unwrap();db.execute("INSERT INTO artifacts VALUES('a','p','chapter','章','原稿','draft','{}','now','now')",[]).unwrap();let old=json!({"mode":"range","start":0,"end":3,"text":"原","chapter":{"id":"c"},"lengthTarget":{"min":1000,"max":2000}});begin_turn(&mut db,"p","f","修改",0,"a","原稿",&old).unwrap();db.execute("UPDATE cowrite_turns SET status='failed' WHERE id='f'",[]).unwrap();let mut current=old.clone();current["lengthTarget"]=json!({"min":2000,"max":4000});assert!(scope(&db,"p","f","修改","a","原稿",&current,false).is_err());let new=scope(&db,"p","f","修改","a","原稿",&current,true).unwrap();assert_eq!(new["lengthTarget"],current["lengthTarget"]);assert_eq!(new["start"],old["start"]);assert_eq!(new["mode"],"range");let raw:String=db.query_row("SELECT scope_json FROM cowrite_requests WHERE id='f'",[],|r|r.get(0)).unwrap();assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(),old);assert!(scope(&db,"q","f","修改","a","原稿",&current,true).is_err());assert!(scope(&db,"p","f","修改","b","另一稿",&current,true).is_err());}
}
