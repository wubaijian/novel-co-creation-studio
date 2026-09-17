use super::*;
static ACTIVE:std::sync::Mutex<Vec<String>>=std::sync::Mutex::new(Vec::new());
struct Guard(String);
impl Guard{fn new(p:&str)->Result<Self,String>{let mut a=ACTIVE.lock().map_err(|_|"资料整理状态暂不可读")?;if a.iter().any(|s|s==p){return Err("本书正在整理正文资料，请等待后重新载入；不会重复调用".into());}a.push(p.into());Ok(Self(p.into()))}}
impl Drop for Guard{fn drop(&mut self){if let Ok(mut a)=ACTIVE.lock(){a.retain(|s|s!=&self.0);}}}

fn text<'a>(v:&'a Value,key:&str,max:usize)->Option<&'a str>{v[key].as_str().map(str::trim).filter(|s|!s.is_empty()&&s.chars().count()<=max)}
pub(super) fn validate(v:Value,content:&str,basis:&Value,names:&[Value])->Result<Value,String>{
 let rows=v["facts"].as_array().ok_or("未收到可识别的资料清单；原回复已保留，正文没有改动")?;
 let mut facts=Vec::new();let mut warnings=Vec::new();
 for f in rows.iter().take(60){
  let checked=(||->Option<Value>{
   let kind=text(f,"kind",30)?;if !matches!(kind,"character"|"item"|"place"|"organization"|"event"|"rule"){return None;}
   let name=text(f,"name",60)?;let field=text(f,"field",60)?;let value=text(f,"value",600)?;let quote=text(f,"quote",800)?;
   if !content.contains(quote)||!content.contains(name)||quote.chars().count()<3{return None;}
   let (target,ambiguous)=match_identity(names,kind,name);
   let mut concerns=Vec::new();
   if ambiguous{concerns.push("名称可能对应已有对象，请选择关联对象，或确认是新对象。".to_string());}
   if f["targetId"].as_str().is_some_and(|s|!s.is_empty()&&s!=target){concerns.push("AI建议了尚未确认的别名关联，不会自动合并。".into());}
   if f["certainty"]!="explicit"{concerns.push("可能是人物说法、推测或尚未发生的事，需要你核对，不能当作客观事实。".into());}
   let conflicts=f["conflicts"].as_array();
   if conflicts.is_none(){concerns.push("未提供完整的冲突检查。".into());}
   let mut verified=Vec::new();
   for c in conflicts.into_iter().flatten(){
    if let (Some(key),Some(q))=(c["sourceKey"].as_str(),text(c,"quote",800)){
     if let Some(source)=basis.as_array().into_iter().flatten().find(|s|s["sourceKey"]==key&&s["content"].as_str().is_some_and(|s|s.contains(q))){verified.push(json!({"sourceKey":key,"title":source["title"],"quote":q}));}
    }
    concerns.push("可能与旧资料矛盾；检查依据与正文后决定，不覆盖旧设定。".into());
   }
   if let Some(reason)=text(f,"concern",600){concerns.push(reason.into());}
   if !matches!(f["change"].as_str(),Some("new"|"supplement"|"duplicate")){concerns.push("可能改变已有事实，需作者核对。".into());}
   if kind=="rule"{concerns.push("世界规则可能影响多章，需你明确确认。".into());}
   Some(json!({"kind":kind,"name":name,"field":field,"value":value,"quote":quote,"targetId":target,"needsReview":!concerns.is_empty(),"concern":concerns.join(" "),"conflicts":verified}))
  })();
  if let Some(f)=checked{if !facts.iter().any(|old:&Value|old["kind"]==f["kind"]&&old["name"]==f["name"]&&old["field"]==f["field"]&&old["value"]==f["value"]){facts.push(f);}}else{warnings.push("一条资料缺少有效名称、内容或原句，未入档；其他可核对内容保留。".to_string());}
 }
 if rows.len()>60{warnings.push("本次超过60条，只保留前60条中的可用资料，不能视为完整提取。".into());}
 if v["complete"]!=true{warnings.push("模型未确认已完整阅读提取；这份清单可能有遗漏。".into());}
 warnings.sort();warnings.dedup();Ok(json!({"facts":facts,"warnings":warnings}))
}

pub(super) fn finish(db:&mut Connection,p:&str,id:&str,mut result:Value)->Result<(),String>{
 let tx=db.transaction().map_err(|e|e.to_string())?;
 let (artifact,snapshot):(String,String)=tx.query_row("SELECT artifact_id,snapshot FROM prose_runs WHERE id=?1 AND project_id=?2 AND status='running'",params![id,p],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|"资料请求状态已变化，请重新载入")?;
 // Copy exact author decisions across identical extractions, never across changed facts.
 let prior=records(&tx,p)?;
 for f in result["facts"].as_array_mut().into_iter().flatten(){
  if prior.iter().any(|old|old["status"]=="recorded"&&old["artifactId"]!=artifact&&old["kind"]==f["kind"]&&(old["name"]==f["name"]||(!f["targetId"].as_str().unwrap_or("").is_empty()&&old["targetId"]==f["targetId"]))&&old["field"]==f["field"]&&old["value"]!=f["value"]){
   f["needsReview"]=json!(true);f["concern"]=json!("同一对象的这项信息与已沿用正文记录不同，可能是时间变化或冲突，请核对后决定。");
  }
 }
 for (i,f) in result["facts"].as_array().into_iter().flatten().enumerate(){
  if let Some(old)=prior.iter().find(|old|old["artifactId"]==artifact&&old["name"]==f["name"]&&old["field"]==f["field"]&&old["quote"]==f["quote"]&&old["extractedValue"]==f["value"]){
   tx.execute("INSERT OR IGNORE INTO prose_decisions SELECT ?1,project_id,decision,value,target_id,basis,updated_at FROM prose_decisions WHERE fact_id=?2 AND project_id=?3",params![format!("{id}:{i}"),old["id"].as_str().unwrap(),p]).map_err(|e|e.to_string())?;
  }
 }
 tx.execute("UPDATE prose_runs SET status='completed',result=?2,error='' WHERE id=?1",params![id,result.to_string()]).map_err(|e|e.to_string())?;
 // A late extraction is preserved against the OLD snapshot, never attached to newer prose.
 if versions::read_draft(&tx,p,&artifact).is_ok_and(|(_,c,_)|c==snapshot){register_entities(&tx,p)?;}
 tx.commit().map_err(|e|e.to_string())
}

async fn execute(app:&AppHandle,p:&str,id:&str)->Result<(),String>{
 let result=async{
  let (artifact,snapshot,basis,names,known,provider)={let db=database(app)?;
   let (artifact,snapshot,basis):(String,String,String)=db.query_row("SELECT artifact_id,snapshot,basis FROM prose_runs WHERE id=?1 AND project_id=?2 AND status='running'",params![id,p],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|e|e.to_string())?;
   let names=identities(&db,p)?;let mut known=source_rows(&db,p)?;filter_basis(&mut known,&basis);let provider=selected_task_provider(app,&db,"drafting")?.ok_or("请先配置写作模型；正文已保存，不受影响")?;(artifact,snapshot,basis,names,known,provider)};
  let basis:Value=serde_json::from_str(&basis).map_err(|_|"资料依据无法读取")?;
  let context=json!({"draft":{"id":artifact,"content":snapshot},"formal":basis,"knownIdentities":names,"proseRecords":known});
  if context.to_string().chars().count()>150000{return Err("正文和对照资料超过15万字，未截断发送；正文已保存".into());}
  let key=credential(&provider.id)?.get_password().map_err(|_|"无法读取模型密钥，请检查模型设置；正文已保存")?;
  let data=provider_response(&provider,&key,include_str!("prompt.txt"),&context).await?;
  let mut db=database(app)?;db.execute("UPDATE prose_runs SET raw=?2 WHERE id=?1",params![id,replies::visible_text(&data)]).map_err(|e|e.to_string())?;
  let v=validate(replies::parse(&response_text(&data)?)?,&snapshot,&basis,&names)?;
  finish(&mut db,p,id,v)
 }.await;
 if let Err(e)=&result{let db=database(app)?;db.execute("UPDATE prose_runs SET status='failed',error=?2 WHERE id=?1",params![id,e]).map_err(|e|e.to_string())?;}result
}

fn start(db:&Connection,p:&str,a:&str,id:&str,content:&str,basis:&str)->Result<bool,String>{
 let (_,now,_)=versions::read_draft(db,p,a)?;
 if now!=content||formal(db,p)?!=basis{return Err("正文或正式设定已变化，请重新载入；未发送旧内容".into());}
 let prior:Option<(String,String,String,String,String)>=db.query_row("SELECT project_id,artifact_id,snapshot,basis,status FROM prose_runs WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(|e|e.to_string())?;
 if let Some((pp,aa,c,b,status))=prior{if pp==p&&aa==a&&c==content&&b==basis&&status=="completed"{return Ok(false);}return Err("这个整理请求已有记录，请载入查看；不会重复调用".into());}
 if content.trim().is_empty(){return Err("先保存正文，再整理资料".into());}
 db.execute("INSERT INTO prose_runs(id,project_id,artifact_id,snapshot,basis,status,created_at) VALUES(?1,?2,?3,?4,?5,'running',?6)",params![id,p,a,content,basis,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;Ok(true)
}

#[tauri::command]pub async fn extract_prose_records(app:AppHandle,project_id:String,artifact_id:String,request_id:String,expected_content:String,expected_basis:String)->Result<(),String>{
 if Uuid::parse_str(&request_id).is_err(){return Err("整理请求编号无效".into());}let _guard=Guard::new(&project_id)?;
 if start(&database(&app)?,&project_id,&artifact_id,&request_id,&expected_content,&expected_basis)?{execute(&app,&project_id,&request_id).await?;}Ok(())
}

// Opt-in only; enqueue after the prose transaction has committed. No errors from
// indexing can turn a successful novel save into a failed save.
pub fn after_save(app:&AppHandle,p:&str,a:&str){
 let queue=(||->Result<bool,String>{let db=database(app)?;if !enabled(&db,p){return Ok(false);}let (_,content,_)=versions::read_draft(&db,p,a)?;
  let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM prose_runs WHERE project_id=?1 AND artifact_id=?2 AND snapshot=?3)",params![p,a,content],|r|r.get(0)).map_err(|e|e.to_string())?;
  if exists||content.trim().is_empty(){return Ok(false);}
  db.execute("INSERT INTO prose_runs(id,project_id,artifact_id,snapshot,basis,status,created_at) VALUES(?1,?2,?3,?4,'','queued',?5)",params![Uuid::new_v4().to_string(),p,a,content,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;Ok(true)})();
 match queue{Ok(true)=>kick(app,p),Ok(false)=>{},Err(e)=>log::warn!("正文已保存，自动资料整理未入队：{e}")}
}
fn kick(app:&AppHandle,p:&str){
 let app=app.clone();let p=p.to_string();tauri::async_runtime::spawn(async move{
  // Wait for another extraction to finish; never block prose generation.
  let guard=loop{if let Ok(g)=Guard::new(&p){break g;}std::future::ready(()).await;tauri::async_runtime::spawn_blocking(||std::thread::sleep(std::time::Duration::from_millis(500))).await.ok();};
  let result=async{loop{
   let next={let db=database(&app)?;if !enabled(&db,&p){db.execute("UPDATE prose_runs SET status='cancelled',error='已关闭自动整理，未发送模型' WHERE project_id=?1 AND status='queued'",[&p]).map_err(|e|e.to_string())?;break;}
    let row:Option<(String,String,String)>=db.query_row("SELECT id,artifact_id,snapshot FROM prose_runs WHERE project_id=?1 AND status='queued' ORDER BY rowid LIMIT 1",[&p],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|e|e.to_string())?;
    if let Some((id,a,c))=row{
     if !versions::read_draft(&db,&p,&a).is_ok_and(|(_,text,_)|text==c){db.execute("UPDATE prose_runs SET status='cancelled',error='原稿已变化，未发送' WHERE id=?1",[&id]).map_err(|e|e.to_string())?;continue;}
     let basis=formal(&db,&p)?;db.execute("UPDATE prose_runs SET basis=?2,status='running' WHERE id=?1",params![id,basis]).map_err(|e|e.to_string())?;Some(id)
    }else{None}};
   let Some(id)=next else{break;};let _=execute(&app,&p,&id).await;
  }Ok::<(),String>(())}.await;drop(guard);if let Err(e)=result{log::warn!("后台正文资料整理未完成：{e}");}
 });
}
