use super::*;

// The model resolves natural-language intent in the same generation call.
// Only a validated single-draft revision may archive its exact source version.
pub(super) fn complete(db:&mut Connection,r:&Generate,context:&Value,value:Value)->Result<(),String>{
 let action=value["action"].as_str().ok_or("回复缺少处理方式，原草稿保留")?;
 let target=value["targetId"].as_str().unwrap_or("");
 let summary=value["summary"].as_str().unwrap_or("").trim();
 if summary.is_empty()||summary.chars().count()>1200{return Err("回复缺少修改说明或说明过长，原草稿保留".into());}
 let count=value["cards"].as_array().ok_or("回复缺少草稿列表，原内容保留")?.len();
 let mut effective=r.clone();effective.mode="new".into();effective.target_id=String::new();
 match action{
  "clarify"=>{
   let q=value["question"].as_str().unwrap_or("").trim();
   if count!=0||!target.is_empty()||q.is_empty()||q.chars().count()>400{return Err("澄清回复格式不完整，原草稿保留".into());}
  },
  "draft"=>{
   if count!=1{return Err("本次应直接给一份完整草稿，不应要求选择；原草稿保留".into());}
   if !target.is_empty(){
    let candidates=context["previous"].as_array().ok_or("缺少原草稿依据")?;
    let source=candidates.iter().find(|c|c["id"]==target&&matches!(c["status"].as_str(),Some("candidate"|"kept"))).ok_or("修改对象不在本次有效草稿中，未改动任何内容")?;
    effective.mode="revise".into();effective.target_id=target.into();effective.expected_revision=source["revision"].as_i64().ok_or("原草稿版本缺失")?;
   }
  },
  "options"=>{if !(2..=6).contains(&count)||!target.is_empty(){return Err("多方向回复需为2至6份候选，且不可覆盖原草稿".into());}},
  _=>return Err("未知回复方式，原草稿保留".into())
 }
 if action!="clarify"&&!value["question"].as_str().unwrap_or("").is_empty(){return Err("草稿与澄清问题混杂，原内容保留".into());}
 let rows=validate(value,count)?;
 finish(db,&effective,&rows)
}

#[cfg(test)]mod tests{
 use super::*;use super::super::tests::{fixture,request,start,row};
 #[test]fn refinement_archives_only_source_and_keeps_complete_version(){
  let mut db=fixture();let seed=request("seed");start(&db,&seed);finish(&mut db,&seed,&[row("地形")]).unwrap();let source=cards(&db,"p","world").unwrap();
  let r=request("refine");start(&db,&r);let v=json!({"action":"draft","targetId":source[0]["id"],"summary":"增加奇幻地形，保留大陆结构","question":"","cards":[row("细化后的地形")]});
  complete(&mut db,&r,&json!({"previous":source}),v.clone()).unwrap();complete(&mut db,&r,&json!({"previous":source}),v).unwrap();
  let now=cards(&db,"p","world").unwrap();assert_eq!(now.len(),2);assert_eq!(now.iter().filter(|c|c["status"]=="archived").count(),1);
 }
 #[test]fn clarify_and_options_do_not_archive_and_wrong_target_is_rejected(){
  let mut db=fixture();let seed=request("seed");start(&db,&seed);finish(&mut db,&seed,&[row("a"),row("b")]).unwrap();let previous=cards(&db,"p","world").unwrap();
  let r=request("clarify");start(&db,&r);complete(&mut db,&r,&json!({"previous":previous}),json!({"action":"clarify","summary":"确认细化对象","question":"你想细化哪份，还是合并？","targetId":"","cards":[]})).unwrap();assert_eq!(cards(&db,"p","world").unwrap().len(),2);
  let r=request("bad");start(&db,&r);assert!(complete(&mut db,&r,&json!({"previous":previous}),json!({"action":"draft","summary":"细化","targetId":"foreign","cards":[row("x")]})).is_err());
  assert!(complete(&mut db,&r,&json!({"previous":previous}),json!({"action":"draft","summary":"细化","targetId":"","cards":[row("x"),row("y")]})).is_err());
  complete(&mut db,&r,&json!({"previous":previous}),json!({"action":"options","summary":"作者要求比较","targetId":"","cards":[row("x"),row("y")]})).unwrap();assert_eq!(cards(&db,"p","world").unwrap().iter().filter(|c|c["status"]=="archived").count(),0);
 }
 #[test]fn long_refinement_and_stale_source_are_safe(){
  let mut db=fixture();let seed=request("seed");start(&db,&seed);finish(&mut db,&seed,&[row("原稿")]).unwrap();let previous=cards(&db,"p","world").unwrap();
  let r=request("long");start(&db,&r);let mut full=row("细化稿");full["content"]=json!("保留并细化".repeat(1000));
  let v=json!({"action":"draft","targetId":previous[0]["id"],"summary":"保留原稿并细化","cards":[full]});
  db.execute("UPDATE brainstorm_cards SET revision=1",[]).unwrap();assert!(complete(&mut db,&r,&json!({"previous":previous}),v.clone()).is_err());assert_eq!(cards(&db,"p","world").unwrap().len(),1);
  let fresh=cards(&db,"p","world").unwrap();complete(&mut db,&r,&json!({"previous":fresh}),v).unwrap();let now=cards(&db,"p","world").unwrap();assert_eq!(now[0]["content"].as_str().unwrap().chars().count(),5000);
 }
}
