use super::*;
const TEXT: &str = "少年送信。门已锁。🌙月光照着门。";
fn item() -> Value { json!({"kind":"clarity","title":"动作衔接可以再清楚一点","reason":"锁门与送信之间的动作可能让人跳读。","suggestion":"可补一个停步动作；若是刻意切镜，也可保留。","quotes":["少年送信。","门已锁。"]}) }
fn reply() -> Value { json!({"completed":true,"suggestions":[item()]}) }
fn db() -> Connection {
 let db=super::super::tests::test_db();super::super::workflow_tests::add_source_tables(&db);
 db.execute("INSERT INTO artifacts VALUES('a','p','chapter','开篇',?1,'final','{}','now','now')",[TEXT]).unwrap();
 ensure_state(&db,"p").unwrap();db
}
fn begin(db:&Connection,id:&str)->String{let p=preview(db,"p","a").unwrap();let b=p["basis"].as_str().unwrap().to_string();start(db,"p","a",id,TEXT,&b).unwrap();b}
fn checked(db:&Connection,id:&str){let b=begin(db,id);let r=validate(reply(),TEXT,&serde_json::from_str(&b).unwrap()).unwrap();finish(db,id,&r).unwrap();}
#[test] fn rejects_missing_or_incomplete_result_but_accepts_explicit_empty() {
 for v in [json!({}),json!({"suggestions":[]}),json!({"completed":true}),json!({"completed":false,"suggestions":[]})]{assert!(validate(v,TEXT,&json!([])).is_err());}
 assert_eq!(validate(json!({"completed":true,"suggestions":[]}),TEXT,&json!([])).unwrap()["suggestions"],json!([]));
}
#[test] fn only_exact_contiguous_quotes_and_bounded_fields_survive() {
 for q in ["不存在的引文","少年送信。……门已锁。","少年送信。 门已锁。"," "] {let mut r=reply();r["suggestions"][0]["quotes"]=json!([q]);assert!(validate(r,TEXT,&json!([])).is_err());}
 let mut r=reply();r["suggestions"][0]["quotes"]=json!(["🌙月光照着门。"]);assert!(validate(r.clone(),TEXT,&json!([])).is_ok());
 r["suggestions"][0]["title"]=json!("字".repeat(61));assert!(validate(r,TEXT,&json!([])).is_err());
}
#[test] fn partial_and_duplicate_results_do_not_hide_usable_advice() {
 let mut bad=item();bad["quotes"]=json!(["乱编"]);let r=validate(json!({"completed":true,"suggestions":[bad,item(),item()]}),TEXT,&json!([])).unwrap();
 assert_eq!(r["suggestions"].as_array().unwrap().len(),1);assert_eq!(r["warnings"].as_array().unwrap().len(),1);
 let rows:Vec<_>=(0..10).map(|i|{let mut v=item();v["title"]=json!(format!("意见{i}"));v}).collect();
 assert_eq!(validate(json!({"completed":true,"suggestions":rows}),TEXT,&json!([])).unwrap()["suggestions"].as_array().unwrap().len(),3);
}
#[test] fn voice_requires_real_active_rule_and_source_metadata_cannot_be_fabricated() {
 let source=json!([{"sourceKey":"v","title":"当前文风","kind":"active_voice","authority":"confirmed","content":"短句留白"}]);
 let mut r=reply();r["suggestions"][0]["kind"]=json!("voice");assert!(validate(r.clone(),TEXT,&source).is_err());
 r["suggestions"][0]["sourceKey"]=json!("v");r["suggestions"][0]["sourceQuote"]=json!("短句留白");r["suggestions"][0]["sourceTitle"]=json!("伪造标题");
 let out=validate(r.clone(),TEXT,&source).unwrap();assert_eq!(out["suggestions"][0]["source"]["title"],"当前文风");
 r["suggestions"][0]["sourceQuote"]=json!("必须每章反转");assert!(validate(r,TEXT,&source).is_err());
}
#[test] fn preview_and_discussion_never_write_or_promote_advice() {
 let db=db();let tables=["cowrite_turns","cowrite_chapter_summaries","memory_items","cowrite_adoptions"];
 let count=|table:&str| db.query_row(&format!("SELECT COUNT(*) FROM {table}"),[],|r|r.get::<_,i64>(0)).unwrap();
 let before:Vec<_>=tables.iter().map(|t|count(t)).collect();
 let changes=db.total_changes();assert!(preview(&db,"p","a").unwrap()["advice"].is_null());assert_eq!(changes,db.total_changes());
 checked(&db,"s");let changes=db.total_changes();let text=discussion(&db,"p","a","s","suggestion-1").unwrap();
 assert!(text.starts_with("先讨论，不修改正文。"));assert!(text.contains("我还没有采纳它"));assert_eq!(changes,db.total_changes());
 assert_eq!(explicit_intent(&text),"talk");assert_eq!(editing::scope(&text,TEXT,None).unwrap()["mode"],"talk");
 assert_eq!(versions::read_draft(&db,"p","a").unwrap(),("开篇".into(),TEXT.into(),"final".into()));
 assert_eq!(tables.iter().map(|t|count(t)).collect::<Vec<_>>(),before);
 assert!(preview(&db,"q","a").is_err());assert!(discussion(&db,"q","a","s","suggestion-1").is_err());assert!(discussion(&db,"p","a","s","missing").is_err());
}
#[test] fn stale_drafts_and_changed_selection_block_discussion() {
 let db=db();checked(&db,"s");db.execute("UPDATE cowrite_state SET current_id=''",[]).unwrap();assert!(discussion(&db,"p","a","s","suggestion-1").is_err());
 db.execute("UPDATE cowrite_state SET current_id='a'",[]).unwrap();let old=preview(&db,"p","a").unwrap();db.execute("UPDATE artifacts SET content='新正文' WHERE id='a'",[]).unwrap();
 assert_eq!(preview(&db,"p","a").unwrap()["advice"]["staleText"],true);assert!(discussion(&db,"p","a","s","suggestion-1").is_err());assert!(start(&db,"p","a","new",TEXT,old["basis"].as_str().unwrap()).is_err());
}
#[test] fn effective_voice_uses_artifact_chapter_and_never_sends_reference_originals() {
 let db=db();db.execute_batch("INSERT INTO cowrite_chapters VALUES('c1','p',1,'第一章','a','now');INSERT INTO cowrite_chapters VALUES('c2','p',2,'第二章','','now');INSERT INTO cowrite_chapter_drafts VALUES('a','c1');INSERT INTO cowrite_chapter_focus VALUES('p','c2');").unwrap();
 for(scope,title)in[("","全书文风"),("c1","本章文风"),("c2","另一章文风")]{db.execute("INSERT INTO cowrite_voice_choices VALUES('p',?1,'v',?2,'now')",params![scope,json!({"id":"v","title":title,"content":title,"updatedAt":"now"}).to_string()]).unwrap();}
 db.execute("INSERT INTO cowrite_voice_references VALUES('p','ref',?1)",[json!({"id":"ref","title":"参考书","content":"不应发送的参考原文"}).to_string()]).unwrap();
 let b=basis(&db,"p","a").unwrap().to_string();assert!(b.contains("本章文风"));assert!(!b.contains("另一章文风")&&!b.contains("不应发送的参考原文")&&!b.contains("全书文风"));
 checked(&db,"s");db.execute("UPDATE cowrite_voice_choices SET snapshot_json=?1 WHERE scope='c1'",[json!({"id":"v","title":"新文风","content":"新文风","updatedAt":"later"}).to_string()]).unwrap();assert_eq!(preview(&db,"p","a").unwrap()["advice"]["staleBasis"],true);assert!(discussion(&db,"p","a","s","suggestion-1").is_err());
}
#[test] fn requests_are_idempotent_and_failed_refresh_keeps_previous() {
 let db=db();checked(&db,"s");let p=preview(&db,"p","a").unwrap();assert!(start(&db,"p","a","s",TEXT,p["basis"].as_str().unwrap()).unwrap().is_some());
 begin(&db,"f");db.execute("UPDATE cowrite_writing_advice SET status='failed',error='模拟失败' WHERE id='f'",[]).unwrap();assert!(start(&db,"p","a","f",TEXT,p["basis"].as_str().unwrap()).is_err());
 assert_eq!(preview(&db,"p","a").unwrap()["advice"]["id"],"s");assert!(discussion(&db,"p","a","f","suggestion-1").is_err());
}
#[test] fn completed_raw_reply_recovers_locally_against_old_snapshots() {
 let db=db();begin(&db,"f");let raw=reply().to_string();db.execute("UPDATE cowrite_writing_advice SET status='failed',raw_text=?1,complete=1,error='模拟保存中断' WHERE id='f'",[&raw]).unwrap();
 db.execute("UPDATE artifacts SET content='新正文' WHERE id='a'",[]).unwrap();let a=recover(&db,"p","a","f","r").unwrap();assert_eq!(recover(&db,"p","a","f","r2").unwrap(),a);
 assert_eq!(preview(&db,"p","a").unwrap()["advice"]["staleText"],true);assert_eq!(db.query_row("SELECT raw_text FROM cowrite_writing_advice WHERE id='f'",[],|r|r.get::<_,String>(0)).unwrap(),raw);
 assert!(recover(&db,"q","a","f","foreign").is_err());assert!(discussion(&db,"p","a","r","suggestion-1").is_err());
}
#[test] fn both_response_shapes_preserve_raw_and_truncated_responses_never_recover() {
 for protocol in ["chat","responses"] {for truncated in [false,true] {
  let db=db();let b=begin(&db,"s");let raw=reply().to_string();
  let response=if protocol=="chat"{json!({"choices":[{"finish_reason":if truncated{"length"}else{"stop"},"message":{"content":raw}}]})}else{json!({"status":if truncated{"incomplete"}else{"completed"},"output":[{"type":"message","content":[{"type":"output_text","text":raw}]}]})};
  let r=receive(&db,"s",&response,"模拟","本机",TEXT,&serde_json::from_str(&b).unwrap());assert_eq!(r.is_ok(),!truncated);
  assert_eq!(db.query_row("SELECT raw_text FROM cowrite_writing_advice WHERE id='s'",[],|r|r.get::<_,String>(0)).unwrap(),raw);
  if truncated {assert!(!preview(&db,"p","a").unwrap()["attempts"][0]["recoverable"].as_bool().unwrap());assert!(recover(&db,"p","a","s","r").is_err());}
 }}
}
