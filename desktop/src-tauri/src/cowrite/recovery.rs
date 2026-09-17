use super::*;

struct Receipt { raw:String, scope:Value, base:String, base_id:String, title:String, status:String, provider:String, model:String, finished:Value }
fn receipt(db:&Connection,project:&str,request:&str,id:&str)->Result<Receipt,String>{
 let (raw,scope,base,base_id,status,provider,model,finished):(String,String,String,String,String,String,String,String)=db.query_row("SELECT c.raw_text,r.scope_json,r.base_content,r.base_id,t.status,c.provider_label,c.model,c.finish_reason FROM cowrite_received c JOIN cowrite_turns t ON t.id=c.request_id AND t.project_id=c.project_id JOIN cowrite_requests r ON r.id=t.id WHERE c.project_id=?1 AND c.request_id=?2 AND c.id=?3",params![project,request,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?))).map_err(|_|"找不到这次请求的原回复")?;
 let(title,_,_)=versions::read_draft(db,project,&base_id)?;
 Ok(Receipt{raw,scope:serde_json::from_str(&scope).map_err(|_|"原改稿范围无法读取")?,base,base_id,title,status,provider,model,finished:serde_json::from_str(&finished).map_err(|_|"无法确认原回复是否完整")?})
}
fn candidate(r:&Receipt)->Result<Value,String>{
 if r.scope["mode"]!="whole"||!r.scope["revisionConfirmation"].is_object()||r.scope["discussionArea"]=="book"{return Err("仅支持恢复已经明确确认的整稿重写；不会扩大原来的讨论或局部修改权限。".into());}
 if r.finished["finishReason"]!="stop"&&r.finished["status"]!="completed"{return Err("这份原回复未确认完整，不能当作完整候选稿恢复。".into());}
 if r.finished["finishReason"]=="length"||r.finished["status"]=="incomplete"{return Err("模型回复被截断，不能恢复为完整稿。".into());}
 let mut v=replies::parse(&r.raw)?;replies::prepare(&mut v,&r.title);
 revision::prepare_reply(&r.scope,&r.base,&mut v);let mut v=validate_reply(v,"write")?;
 if v["rewriteIncomplete"]==true{return Ok(v);}
 editing::assemble(&r.base,&r.scope,&mut v)?;
 if v["action"]!="write"{return Err("这份回复没有可恢复的新正文；不是需要你亲自重写。".into());}
 let mut context=r.scope["contextSnapshot"].clone();context["editScope"]=r.scope.clone();revision::honest_result(&r.base,&context,&mut v);
 // Recovery is prose only: model-proposed canon and discussion extraction are not replayed.
 v["memoryChanges"]=json!([]);if let Some(o)=v.as_object_mut(){o.remove("discussionSummary");o.remove("artifactId");}
 v["provider"]=json!(r.provider);v["model"]=json!(r.model);v["sourceManifest"]=context["sources"].as_array().map(|s|context::manifest(s)).unwrap_or(json!([]));
 v["editScope"]=r.scope.clone();Ok(v)
}
pub fn inspect(db:&Connection,project:&str,request:&str,id:&str)->Result<Value,String>{
 let r=receipt(db,project,request,id)?;
 if r.status=="completed"{return Ok(json!({"canSave":false,"message":"这条请求已有保存结果，不需要重复恢复。"}));}
 if r.status=="running"{return Err("这次请求还在处理中，请等待结束后再查看。".into());}
 let v=candidate(&r)?;
 let current=versions::read_draft(db,project,&r.base_id)?.1;
 let can_save=v["action"]=="write"&&current==r.base;
 let feedback=r.scope["revisionFeedback"].as_array().into_iter().flatten().filter_map(|f|f["input"].as_str()).collect::<Vec<_>>();
 Ok(json!({"canSave":can_save,"message":if current!=r.base{"原稿文字已变化，暂不恢复，请先核对版本；不会覆盖新文字。"}else if v["rewriteIncomplete"]==true{"这次返回的正文没有实质变化，不能当作完成重写。原意见仍保留，可回到“按意见重写”沿用，不必重新描述。"}else{"收到的稿子有文字变化，可以先查看，再保存为备用候选。文字变了不代表已解决你的意见；不会采用或替换当前稿。"},"draft":v["draft"],"title":v["title"],"check":v["changeCheck"],"feedback":feedback,"sourceWarning":"使用这次回复生成时的资料，不代表按最新设定重新写过。","reply":v["reply"]}))
}
fn save(db:&mut Connection,project:&str,request:&str,id:&str)->Result<Value,String>{
 let r=receipt(db,project,request,id)?;
 if r.status=="completed"{let raw:String=db.query_row("SELECT response_json FROM cowrite_turns WHERE id=?1 AND project_id=?2",params![request,project],|r|r.get(0)).map_err(|e|e.to_string())?;return serde_json::from_str(&raw).map_err(|_|"已保存结果无法读取".into());}
 if r.status!="failed"{return Err("请求尚未结束，不能同时恢复。".into());}
 if versions::read_draft(db,project,&r.base_id)?.1!=r.base{return Err("原稿已经改变，不能恢复到变化后的稿件上。".into());}
 let mut v=candidate(&r)?;if v["action"]!="write"{return Err("这份回复没有实际改动，不保存重复版本。原稿和意见均保留。".into());}
 v["recoveredFromReceipt"]=json!(id);v["recoveryNote"]=json!("从已收到的原回复恢复为备用候选，没有调用模型，未采用或切换当前稿。原始回复及当时的失败原因仍保留。");
 // -1 forces alternate-only registration, even if the current draft still matches.
 complete_turn(db,project,request,-1,"",v)
}
#[tauri::command]pub fn recover_cowrite_response(app:AppHandle,project_id:String,request_id:String,receipt_id:String)->Result<Value,String>{let _guard=RequestGuard::acquire(&project_id)?;save(&mut database(&app)?,&project_id,&request_id,&receipt_id)}

#[cfg(test)]mod tests;
