use super::*;

#[derive(Serialize,Deserialize,Clone)]#[serde(rename_all="camelCase")]
pub struct Confirmation{pub base_id:String,pub base_content:String,pub feedback_ids:Vec<String>,pub goal:String}

pub fn feedback(db:&Connection,project:&str,base:&str,chapter:&str)->Result<Vec<Value>,String>{
 let mut stmt=db.prepare("SELECT t.id,t.input,t.status,t.response_json FROM cowrite_turns t JOIN cowrite_requests r ON r.id=t.id WHERE t.project_id=?1 AND r.base_id=?2 AND COALESCE(json_extract(r.scope_json,'$.chapter.id'),'')=?3 AND COALESCE(json_extract(r.scope_json,'$.discussionArea'),'chapter')='chapter' AND (t.status='failed' OR (t.status='completed' AND COALESCE(json_extract(t.response_json,'$.action'),'') IN ('talk','clarify'))) ORDER BY t.rowid DESC LIMIT 20").map_err(|e|e.to_string())?;
 let mut rows=stmt.query_map(params![project,base,chapter],|r|{let raw:String=r.get(3)?;let reply:Value=serde_json::from_str(&raw).unwrap_or(json!({}));Ok(json!({"id":r.get::<_,String>(0)?,"input":r.get::<_,String>(1)?,"status":r.get::<_,String>(2)?,"plan":reply["rewritePlan"]}))}).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;rows.reverse();Ok(rows)
}
pub fn authorize(db:&Connection,project:&str,current:&str,content:&str,scope:&mut Value,c:&Confirmation)->Result<(),String>{
 if current.is_empty()||c.base_id!=current||c.base_content!=content{return Err("确认页对应的原稿已变化，请重新打开改稿确认；不会改到另一稿".into());}
 if scope["discussionArea"]=="book"||!matches!(c.goal.as_str(),"rewrite"|"expand"|"trim"){return Err("请回到当前稿子确认改稿范围".into());}
 let rows=feedback(db,project,current,scope["chapter"]["id"].as_str().unwrap_or(""))?;
 let mut selected=Vec::new();for id in &c.feedback_ids{if selected.iter().any(|r:&Value|r["id"]==*id){return Err("意见重复，请重新打开确认页".into());}selected.push(rows.iter().find(|r|r["id"]==*id).ok_or("选中的意见已不属于眼前稿件，请重新核对")?.clone());}
 scope["mode"]=json!("whole");scope["label"]=json!(match c.goal.as_str(){"expand"=>"按目标篇幅补充（另存整章）","trim"=>"按目标篇幅精简（另存整章）",_=>"作者确认整稿重写"});
 scope["revisionConfirmation"]=json!(c);scope["revisionFeedback"]=json!(selected);Ok(())
}

// A critique is not blanket consent to rewrite. Keep author feedback in a completed
// discussion even when the model incorrectly returned whole prose.
pub fn prepare_reply(scope:&Value,base:&str,reply:&mut Value){
 if let Some(object)=reply.as_object_mut(){object.remove("rewriteIncomplete");}
 if scope["mode"]=="talk"&&matches!(reply["action"].as_str(),Some("write"|"edit"|"append")){
  *reply=json!({"action":"clarify","reply":"你这次只要求讨论，但模型返回了改稿内容。本次没有修改正文；收到的原文已保留，可以查看后再决定是否另行改稿。","nextStep":"继续讨论你的问题，或明确确认需要修改的范围。","assumptions":[],"memoryChanges":[]});return;
 }
 let whole_attempt=scope["mode"]=="auto"&&reply["action"]=="write";
 let no_change=reply["action"]=="write"&&!base.is_empty()&&reply["draft"].as_str().is_some_and(|draft|compact(draft)==compact(base));
 if whole_attempt||no_change{
  *reply=json!({"action":"clarify","rewriteIncomplete":no_change,"reply":if no_change{"本次改稿未完成：模型返回了与原稿完全相同的文字，没有另存新版本。这不是要求你自己重写，也不需要重说原意见；已勾选的意见与补充仍保留。"}else{"模型这次直接尝试了整章改写，没有先说明改法；为保留你的决定权，本次没有写入正文。你的意见已经保存，可以先讨论改法，再确认是否重写。"},"nextStep":if no_change{"可在改稿确认页沿用原意见再试一次（会再次调用模型），也可以取消后更换写作模型；不会自动重试。"}else{"可以点“先讨论这条意见”，或查看并确认重写范围。"},"assumptions":[],"memoryChanges":[]});
  if !no_change{reply["rewritePlan"]=json!({"summary":"整章修改需要你确认；当前还没有可靠的修改方案","steps":[]});}
 }
 if !reply["rewritePlan"].is_null(){let plan=&reply["rewritePlan"];let valid=plan["summary"].as_str().is_some_and(|s|!s.trim().is_empty()&&s.chars().count()<=1500)&&plan["steps"].as_array().is_some_and(|a|a.len()<=6&&a.iter().all(|s|s.as_str().is_some_and(|s|s.chars().count()<=600)));if !valid{reply.as_object_mut().map(|o|o.remove("rewritePlan"));}}
}

fn compact(text:&str)->String{text.chars().filter(|c|!c.is_whitespace()).collect()}
pub fn audit(base:&str,draft:&str,names:&Value)->Value{
 let mut renamed=base.to_owned();for p in names.as_array().into_iter().flatten(){if p["status"]=="confirmed"{if let(Some(old),Some(new))=(p["previousName"].as_str(),p["name"].as_str()){if !old.is_empty()&&old!=new{renamed=renamed.replace(old,new);}}}}
 let old:Vec<_>=base.chars().collect();let new:Vec<_>=draft.chars().collect();let prefix=old.iter().zip(&new).take_while(|(a,b)|a==b).count();let suffix=old[prefix..].iter().rev().zip(new[prefix..].iter().rev()).take_while(|(a,b)|a==b).count();
 let before_excerpt:String=old[prefix..old.len()-suffix].iter().take(180).collect();let after_excerpt:String=new[prefix..new.len()-suffix].iter().take(180).collect();
 let unchanged_paragraphs=draft.lines().filter(|s|!s.trim().is_empty()&&base.lines().any(|b|b==*s)).count();
 json!({"kind":if compact(base)==compact(draft){"unchanged"}else if !base.is_empty()&&renamed!=base&&renamed==draft{"names_only"}else{"text_changed"},"beforeCount":length::count(base),"afterCount":length::count(draft),"beforeExcerpt":before_excerpt,"afterExcerpt":after_excerpt,"unchangedParagraphs":unchanged_paragraphs,"scopeNote":"下面是去掉相同首尾后的首处差异节选，不是全部修改清单，也不代表意见已落实。"})
}
pub fn honest_result(base:&str,context:&Value,reply:&mut Value){
 if reply["action"]!="write"{return;}
 let check=audit(base,reply["draft"].as_str().unwrap_or(""),&context["characterNames"]);
 reply["modelCommentary"]=reply["reply"].clone();reply["changeCheck"]=check.clone();
 if check["kind"]=="unchanged"{*reply=json!({"action":"clarify","rewriteIncomplete":true,"changeCheck":check,"reply":"本次改稿未完成：正文没有实质文字变化（或仅空白不同）。原稿与意见保留，没有生成重复版本。","nextStep":"可沿用原意见再试或更换模型；不会自动再次调用。","assumptions":[],"memoryChanges":[]});return;}
 reply["reply"]=json!(if check["kind"]=="names_only"{"这次实际只更新了人物姓名或称呼，其余文字没有变化。不能把它当作情节、节奏或吸引力已经改善；旧稿保留。"}else{"新候选稿已保存，旧稿保留。实际改动可在“看看改了哪里”核对；是否解决了你的意见，由你阅读后决定。"});
 reply["nextStep"]=json!("先看新稿和实际差异；满意可以采用为工作稿，不满意继续说意见。采用不等于定稿。");
 reply["lengthCheck"]=length::measure(reply["draft"].as_str().unwrap_or(""),&context["editScope"]["lengthTarget"]);
 reply["revisionFeedback"]=context["editScope"]["revisionFeedback"].clone();
 apply_length_status(reply);
}

pub fn apply_length_status(reply:&mut Value){
 if reply["action"]!="write"||!reply["lengthCheck"]["target"].is_object(){return;}
 let report=&reply["lengthCheck"];let status=report["status"].as_str().unwrap_or("");if !matches!(status,"short"|"long"){reply["lengthRequirementMet"]=json!(true);return;}
 let message=format!("生成时{}字，目标{}～{}字，篇幅要求尚未完成。",report["count"],report["target"]["min"],report["target"]["max"]);
 if reply["lengthWarning"]==message{return;}
 reply["lengthRequirementMet"]=json!(false);reply["lengthWarning"]=json!(message);
 if reply["changeCheck"]["kind"]!="names_only"{reply["reply"]=json!(format!("已保存为待核对候选，旧稿保留。{}这不等于本章已经完成。",message));}
 reply["nextStep"]=json!("可在正文上方点击篇幅提示，选择补充、精简或保留当前篇幅；不会自动凑字或截断。");
}

#[tauri::command]pub fn load_cowrite_rewrite(app:AppHandle,project_id:String)->Result<Value,String>{
 let db=database(&app)?;ensure_state(&db,&project_id)?;
 let (id,rev):(String,i64)=db.query_row("SELECT current_id,revision FROM cowrite_state WHERE project_id=?1",[&project_id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())?;
 let(title,content,_)=versions::read_draft(&db,&project_id,&id)?;let c=chapters::active(&db,&project_id)?;let chapter=c.as_ref().and_then(|c|c["id"].as_str()).unwrap_or("");
 Ok(json!({"baseId":id,"baseContent":content,"title":title,"revision":rev,"chapterId":chapter,"feedback":feedback(&db,&project_id,&id,chapter)?,"length":length::summary(&db,&project_id,chapter,&id,&content)?}))
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn discussion_cannot_save_prose_even_if_model_ignores_it(){let mut db=super::super::tests::test_db();ensure_state(&db,"p").unwrap();let scope=json!({"mode":"talk"});begin_turn(&mut db,"p","question","整稿重写是什么意思？",0,"","",&scope).unwrap();let mut r=json!({"action":"write","draft":"擅自写出的正文"});prepare_reply(&scope,"",&mut r);let r=validate_reply(r,"talk").unwrap();complete_turn(&mut db,"p","question",0,"",r).unwrap();assert_eq!(db.query_row("SELECT COUNT(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),0);}
 #[test]fn length_failure_is_explicit_and_idempotent(){let mut r=json!({"action":"write","draft":"短文","reply":"全部完成"});honest_result("",&json!({"editScope":{"lengthTarget":{"min":2000,"max":4000}}}),&mut r);assert_eq!(r["lengthRequirementMet"],false);assert!(r["reply"].as_str().unwrap().contains("篇幅要求尚未完成"));assert_eq!(r["lengthCheck"]["count"],2);let old=r.clone();apply_length_status(&mut r);assert_eq!(r,old);assert_eq!(r["modelCommentary"],"全部完成");}
 #[test]fn critique_then_confirmed_rewrite_preserves_original_and_feedback(){
  let mut db=super::super::tests::test_db();let chapter=chapters::open(&mut db,"p","first","",0).unwrap();
  db.execute("INSERT INTO artifacts VALUES('base','p','chapter','开篇','原稿正文','final','{}','now','now')",[]).unwrap();db.execute("UPDATE cowrite_state SET current_id='base'",[]).unwrap();
  let mut scope=json!({"mode":"auto","chapter":chapter,"discussionArea":"chapter"});
  begin_turn(&mut db,"p","opinion","没有吸引力",1,"base","原稿正文",&scope).unwrap();let mut r=json!({"action":"write","draft":"未获确认的重写","reply":"改好了"});prepare_reply(&scope,"原稿正文",&mut r);let r=validate_reply(r,"auto").unwrap();complete_turn(&mut db,"p","opinion",1,"",r).unwrap();
  assert_eq!(db.query_row("SELECT count(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),1);
  let c=Confirmation{base_id:"base".into(),base_content:"原稿正文".into(),feedback_ids:vec!["opinion".into()],goal:"rewrite".into()};authorize(&db,"p","base","原稿正文",&mut scope,&c).unwrap();
  scope["lengthTarget"]=length::target(&db,"p",chapter["id"].as_str().unwrap()).unwrap();begin_turn(&mut db,"p","rewrite","确认另写一稿",2,"base","原稿正文",&scope).unwrap();
  let mut r=json!({"action":"write","title":"开篇","draft":"少年发现门外站着失踪的哥哥。","reply":"已改善","nextStep":"核对"});prepare_reply(&scope,"原稿正文",&mut r);let mut r=validate_reply(r,"write").unwrap();editing::assemble("原稿正文",&scope,&mut r).unwrap();honest_result("原稿正文",&json!({"editScope":scope}),&mut r);let saved=complete_turn(&mut db,"p","rewrite",2,"",r).unwrap();
  assert_eq!(saved["revisionFeedback"][0]["input"],"没有吸引力");assert_eq!(saved["lengthCheck"]["status"],"short");assert_eq!(versions::read_draft(&db,"p","base").unwrap().1,"原稿正文");assert_eq!(versions::read_draft(&db,"p","base").unwrap().2,"final");assert_ne!(saved["artifactId"],"base");assert!(chapters::list(&db,"p").unwrap()[0]["usedId"].as_str().unwrap().is_empty());
 }
 #[test]fn whole_attempt_becomes_discussion_without_prose(){let mut r=json!({"action":"write","draft":"擅自整章重写","reply":"改好了"});prepare_reply(&json!({"mode":"auto"}),"原稿",&mut r);assert_eq!(r["action"],"clarify");assert!(r["draft"].is_null());assert!(r["rewritePlan"].is_object());let mut local=json!({"action":"edit","replacement":"局部修改"});prepare_reply(&json!({"mode":"range"}),"原文",&mut local);assert_eq!(local["action"],"edit");}
 #[test]fn unchanged_and_name_only_are_not_advertised_as_rewrites(){let mut r=json!({"action":"write","draft":"原文","reply":"强化情节"});prepare_reply(&json!({"mode":"whole"}),"原文",&mut r);assert_eq!(r["action"],"clarify");let context=json!({"characterNames":[{"status":"confirmed","previousName":"主角","name":"林舟"}]});let mut r=json!({"action":"write","draft":"林舟走进教堂。","reply":"大幅加强冲突"});honest_result("主角走进教堂。",&context,&mut r);assert_eq!(r["changeCheck"]["kind"],"names_only");assert!(!r["reply"].as_str().unwrap().contains("大幅加强"));assert_eq!(r["modelCommentary"],"大幅加强冲突");}
 #[test]fn failed_feedback_can_be_selected_but_other_versions_cannot(){let mut db=super::super::tests::test_db();ensure_state(&db,"p").unwrap();db.execute("INSERT INTO artifacts VALUES('a','p','chapter','稿','原稿','draft','{}','now','now')",[]).unwrap();begin_turn(&mut db,"p","f","没有吸引力",0,"a","原稿",&json!({"chapter":{"id":"c"}})).unwrap();db.execute("UPDATE cowrite_turns SET status='failed' WHERE id='f'",[]).unwrap();assert_eq!(feedback(&db,"p","a","c").unwrap().len(),1);assert!(feedback(&db,"p","other","c").unwrap().is_empty());assert!(feedback(&db,"q","a","c").unwrap().is_empty());let mut scope=json!({"chapter":{"id":"c"}});let mut consent=Confirmation{base_id:"a".into(),base_content:"原稿".into(),feedback_ids:vec!["f".into()],goal:"rewrite".into()};authorize(&db,"p","a","原稿",&mut scope,&consent).unwrap();assert_eq!(scope["revisionFeedback"][0]["input"],"没有吸引力");assert_eq!(scope["mode"],"whole");consent.base_content="已变化".into();assert!(authorize(&db,"p","a","原稿",&mut scope,&consent).is_err());consent.base_content="原稿".into();consent.feedback_ids=vec!["foreign".into()];assert!(authorize(&db,"p","a","原稿",&mut scope,&consent).is_err());}
}
