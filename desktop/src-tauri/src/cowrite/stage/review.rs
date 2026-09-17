use super::*;

fn short(v:&Value,key:&str,max:usize)->Option<String>{v[key].as_str().filter(|s|!s.trim().is_empty()&&s.chars().count()<=max).map(str::to_owned)}
fn quote(text:&str,q:&str,max:usize)->Option<String>{(!q.trim().is_empty()&&q.chars().count()<=max&&text.contains(q)).then(||q.to_string())}
fn evidence(row:&Value,snap:&Value)->Option<Value>{
 let c=snap["chapters"].as_array()?.iter().find(|c|c["chapterId"]==row["chapterId"])?;
 let q=quote(c["content"].as_str()?,row["quote"].as_str()?,400)?;
 Some(json!({"chapterId":c["chapterId"],"number":c["number"],"title":c["title"],"quote":q}))
}
pub(super) fn validate(v:Value,snap:&Value)->Result<Value,String>{
 if v["completed"]!=true{return Err("模型没有确认完成这段阅读，原回复已保留；正文未改动。".into());}
 let overview=short(&v,"overview",500).ok_or("没有收到可读的阶段概括，原回复已保留。")?;
 let mut warnings=Vec::new();let mut progress=Vec::new();
 for row in v["progress"].as_array().into_iter().flatten().take(5){if let (Some(mut e),Some(t))=(evidence(row,snap),short(row,"text",250)){e["text"]=json!(t);progress.push(e);}else{warnings.push("一条进展概括缺少可核对的原文依据，已略去。".to_string());}}
 if progress.is_empty(){return Err("这次没有可核对的阶段进展，不能当作检查通过。原回复已保留。".into());}
 let mut findings=Vec::new();
 if let Some(rows)=v["findings"].as_array(){for row in rows.iter().take(12){
  let checked=(||->Option<Value>{let kind=row["kind"].as_str()?;if !["conflict","plan_change","new_direction","uncertain","reading"].contains(&kind){return None;}
   let title=short(row,"title",60)?;let reason=short(row,"reason",250)?;let suggestion=short(row,"suggestion",250)?;let raw=row["evidence"].as_array()?;if raw.is_empty()||raw.len()>2{return None;}
   let quotes:Vec<Value>=raw.iter().map(|e|evidence(e,snap)).collect::<Option<_>>()?;
   let mut f=json!({"kind":kind,"title":title,"reason":reason,"suggestion":suggestion,"evidence":quotes});
   let key=row["sourceKey"].as_str().unwrap_or("");let q=row["sourceQuote"].as_str().unwrap_or("");let mut formal=false;
   if !key.is_empty()||!q.is_empty()||kind=="plan_change"||kind=="new_direction"{
    let s=snap["sources"].as_array()?.iter().find(|s|s["sourceKey"]==key)?;let q=quote(s["content"].as_str().unwrap_or(""),q,600).or_else(||quote(s["evidence"].as_str().unwrap_or(""),q,600))?;
    formal=s["authority"]=="confirmed";f["source"]=json!({"key":key,"title":s["title"],"authority":s["authority"],"quote":q});
   }
   if kind=="conflict"&&!formal&&!(quotes.len()==2&&quotes[0]["chapterId"]!=quotes[1]["chapterId"]){return None;}Some(f)
  })();if let Some(f)=checked{findings.push(f);if findings.len()==3{break;}}else{warnings.push("一条发现的原文或资料依据无法核对，未作为偏离结论。".into());}
 }if rows.len()>3{warnings.push("仅展示最多三条可核对发现，不要求全部修改。".into());}}else{warnings.push("模型未提供可读的对照结果，暂不能判断是否偏离。".into());}
 let mut may_leave=Vec::new();for row in v["mayLeave"].as_array().into_iter().flatten().take(3){if let (Some(mut e),Some(t))=(evidence(row,snap),short(row,"text",250)){e["text"]=json!(t);may_leave.push(e);}else{warnings.push("一条悬念说明缺少原文依据，已略去。".into());}}
 warnings.sort();warnings.dedup();Ok(json!({"schemaVersion":1,"overview":overview,"progress":progress,"findings":findings,"mayLeave":may_leave,"warnings":warnings}))
}
fn opinions(db:&Connection,project:&str,key:&str)->Result<Value,String>{
 let mut rows=history(db,project,Some(key))?;rows.sort_by_key(|r|std::cmp::Reverse(r["updatedAt"].as_str().unwrap_or("").to_string()));
 Ok(json!(rows.into_iter().filter(|r|!r["decision"].as_str().unwrap_or("").trim().is_empty()).take(20).map(|r|json!({"reviewId":r["id"],"range":r["snapshot"]["scope"]["title"],"authorDecision":r["decision"],"decidedAt":r["updatedAt"],"aiOverviewForContext":r["result"]["overview"],"issues":r["result"]["findings"].as_array().into_iter().flatten().map(|f|json!({"kind":f["kind"],"title":f["title"],"reason":f["reason"]})).collect::<Vec<_>>(),"rule":"这是作者对此次回看的处理意见，最近修改的优先；不代表设定或正文已更新，旧AI概括和问题描述可能误读。"})).collect::<Vec<_>>()))
}
pub(super) fn start(db:&Connection,project:&str,key:&str,id:&str,expected:&str)->Result<Option<Value>,String>{
 if snapshot(db,project,key)?.to_string()!=expected{return Err("采用稿、范围或对照资料已经变化，请重新载入后回看。".into());}
 let row:Option<(String,String,String,String,String)>=db.query_row("SELECT project_id,scope_key,snapshot_json,status,result_json FROM cowrite_stage_reviews WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(|e|e.to_string())?;
 if let Some((p,k,s,status,result))=row{if p!=project||k!=key||s!=expected{return Err("回看请求不属于当前范围".into());}if status=="completed"{return Ok(Some(serde_json::from_str(&result).map_err(|_|"保存的回看结果无法读取")?));}return Err("这次尝试已经记录，请先载入已有回复，不会自动重复调用模型。".into());}
 let now=chrono::Utc::now().to_rfc3339();db.execute("INSERT INTO cowrite_stage_reviews(id,project_id,scope_key,snapshot_json,opinions_json,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,'running',?6,?6)",params![id,project,key,expected,opinions(db,project,key)?.to_string(),now]).map_err(|e|e.to_string())?;Ok(None)
}
pub(super) fn receive(db:&Connection,id:&str,data:&Value,provider:&str,model:&str,snap:&Value)->Result<Value,String>{
 db.execute("UPDATE cowrite_stage_reviews SET raw_text=?2,provider=?3,model=?4 WHERE id=?1 AND status='running'",params![id,replies::visible_text(data),provider,model]).map_err(|e|e.to_string())?;
 let text=response_text(data)?;db.execute("UPDATE cowrite_stage_reviews SET complete=1 WHERE id=?1 AND status='running'",[id]).map_err(|e|e.to_string())?;
 let checked=validate(replies::parse(&text)?,snap)?;
 let n=db.execute("UPDATE cowrite_stage_reviews SET status='completed',result_json=?2,error='',updated_at=?3 WHERE id=?1 AND status='running'",params![id,checked.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;if n!=1{return Err("回看状态已变化，请重新载入".into());}Ok(checked)
}
pub(super) fn recover(db:&Connection,project:&str,id:&str,new_id:&str)->Result<Value,String>{
 let r=history(db,project,None)?.into_iter().find(|r|r["id"]==id).ok_or("找不到这次回看的原回复")?;
 if r["recoverable"]!=true{return Err("这份回复无需恢复，或尚不能确认完整。".into());}
 let existing:Option<String>=db.query_row("SELECT result_json FROM cowrite_stage_reviews WHERE project_id=?1 AND status='completed' AND json_extract(result_json,'$.recoveredFrom')=?2 ORDER BY rowid DESC LIMIT 1",params![project,id],|r|r.get(0)).optional().map_err(|e|e.to_string())?;if let Some(s)=existing{return serde_json::from_str(&s).map_err(|_|"恢复结果无法读取".into());}
 let mut checked=validate(replies::parse(r["rawText"].as_str().unwrap_or(""))?,&r["snapshot"])?;checked["recoveredFrom"]=json!(id);
 let now=chrono::Utc::now().to_rfc3339();db.execute("INSERT INTO cowrite_stage_reviews(id,project_id,scope_key,snapshot_json,opinions_json,status,result_json,raw_text,complete,provider,model,created_at,updated_at) SELECT ?2,project_id,scope_key,snapshot_json,opinions_json,'completed',?3,raw_text,1,provider,model,?4,?4 FROM cowrite_stage_reviews WHERE id=?1 AND project_id=?5",params![id,new_id,checked.to_string(),now,project]).map_err(|e|e.to_string())?;Ok(checked)
}
fn current_review(db:&Connection,project:&str,id:&str)->Result<Value,String>{
 let r=history(db,project,None)?.into_iter().find(|r|r["id"]==id&&r["status"]=="completed").ok_or("找不到已完成的回看")?;
 if snapshot(db,project,r["key"].as_str().unwrap_or(""))?!=r["snapshot"]{return Err("这次回看对应的正文或资料已经改变。请按最新内容重看，再记录决定或带回讨论。".into());}Ok(r)
}
pub(super) fn decide(db:&Connection,project:&str,id:&str,text:&str,expected:&str)->Result<(),String>{
 if text.trim().is_empty()||text.chars().count()>2000{return Err("请用2000字以内说明你的处理意见".into());}let r=current_review(db,project,id)?;if r["decision"]!=expected{return Err("保存的处理意见已变化，请重新载入，未覆盖原意见。".into());}
 let n=db.execute("UPDATE cowrite_stage_reviews SET decision=?3,updated_at=?4 WHERE id=?1 AND project_id=?2 AND decision=?5",params![id,project,text.trim(),chrono::Utc::now().to_rfc3339(),expected]).map_err(|e|e.to_string())?;if n!=1{return Err("处理意见已改变，请重新载入；没有覆盖原意见。".into());}Ok(())
}
pub(super) fn discussion(db:&Connection,project:&str,id:&str)->Result<String,String>{
 let r=current_review(db,project,id)?;let result=&r["result"];let findings=result["findings"].as_array().map(|rows|rows.iter().map(|f|format!("{}：{}\n可选思路：{}\n原文：{}{}",f["title"].as_str().unwrap_or(""),f["reason"].as_str().unwrap_or(""),f["suggestion"].as_str().unwrap_or(""),f["evidence"].as_array().into_iter().flatten().map(|e|format!("第{}章：{}",e["number"],e["quote"].as_str().unwrap_or(""))).collect::<Vec<_>>().join("；"),if f["source"].is_object(){format!("\n原要求：{}",f["source"]["quote"].as_str().unwrap_or(""))}else{String::new()})).collect::<Vec<_>>().join("\n\n")).unwrap_or_default();
 Ok(format!("先讨论，不修改正文或大纲。这是《{}》的阶段回看摘录，不是对当前单章的改稿授权。\nAI阶段概括（可能误读）：{}\n待核对发现：{}\n我已记录的处理意见：{}\n请先基于以上引文讨论：是否值得重新梳理？如果要梳理，给我一个简短的可选方向，也允许我完全自定义。没有这组完整正文时不要声称重新检查过全部章节，不把AI意见当作我确认的设定，不要求现在想完结局或揭晓伏笔。",r["snapshot"]["scope"]["title"].as_str().unwrap_or("阶段"),result["overview"].as_str().unwrap_or(""),findings,r["decision"].as_str().filter(|s|!s.is_empty()).unwrap_or("尚未决定")))
}

#[tauri::command]pub fn save_stage_decision(app:AppHandle,project_id:String,review_id:String,decision:String,expected_decision:String)->Result<(),String>{let _guard=RequestGuard::acquire(&project_id)?;decide(&database(&app)?,&project_id,&review_id,&decision,&expected_decision)}
#[tauri::command]pub fn discuss_stage_review(app:AppHandle,project_id:String,review_id:String)->Result<String,String>{discussion(&database(&app)?,&project_id,&review_id)}
#[tauri::command]pub fn recover_stage_review(app:AppHandle,project_id:String,review_id:String,request_id:String)->Result<Value,String>{if Uuid::parse_str(&request_id).is_err(){return Err("恢复标识无效".into());}let _guard=RequestGuard::acquire(&project_id)?;recover(&database(&app)?,&project_id,&review_id,&request_id)}
#[tauri::command]pub async fn generate_stage_review(app:AppHandle,project_id:String,scope_key:String,request_id:String,expected_snapshot:String)->Result<Value,String>{
 if Uuid::parse_str(&request_id).is_err(){return Err("回看请求标识无效".into());}let _guard=RequestGuard::acquire(&project_id)?;
 if expected_snapshot.chars().count()>150000{return Err("本次完整正文与资料超过当前回看功能15万字符的保护上限，暂不能整组检查；没有截断冒充检查整卷。这不是所选模型的上下文能力上限。".into());}
 let db=database(&app)?;if let Some(r)=start(&db,&project_id,&scope_key,&request_id,&expected_snapshot)?{return Ok(r);}drop(db);
 let result=async{
  let provider={let db=database(&app)?;selected_task_provider(&app,&db,"continuity")?.ok_or("请先配置检查模型；没有模型时不会显示检查通过。")?};let key=credential(&provider.id)?.get_password().map_err(|_|"无法读取检查模型密钥，请查看模型设置")?;
  let snap:Value=serde_json::from_str(&expected_snapshot).map_err(|_|"回看材料无法读取")?;
  let opinions:String=database(&app)?.query_row("SELECT opinions_json FROM cowrite_stage_reviews WHERE id=?1",[&request_id],|r|r.get(0)).map_err(|e|e.to_string())?;
  let mut payload=snap.clone();payload["authorDecisions"]=serde_json::from_str(&opinions).map_err(|_|"原处理意见无法读取")?;
  if payload.to_string().chars().count()>150000{return Err("完整材料与历史处理意见超过本功能保护上限，未调用模型、未截断材料。".into());}
  let data=provider_response(&provider,&key,include_str!("prompt.txt"),&payload).await?;
  receive(&database(&app)?,&request_id,&data,&provider.label,&provider.model,&snap)
 }.await;
 if let Err(error)=&result{database(&app)?.execute("UPDATE cowrite_stage_reviews SET status='failed',error=?2,updated_at=?3 WHERE id=?1 AND status='running'",params![request_id,error,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;}result
}
