use super::*;

pub fn init(db:&Connection)->Result<(),String>{db.execute_batch("CREATE TABLE IF NOT EXISTS cowrite_received(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,request_id TEXT NOT NULL,raw_text TEXT NOT NULL,provider_label TEXT NOT NULL,model TEXT NOT NULL,finish_reason TEXT NOT NULL,error TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL);CREATE INDEX IF NOT EXISTS cowrite_received_request ON cowrite_received(project_id,request_id,created_at);").map_err(|e|e.to_string())}
pub fn visible_text(data:&Value)->String{
 if let Some(s)=data.get("output_text").and_then(Value::as_str).or_else(||data.pointer("/choices/0/message/content").and_then(Value::as_str)){if !s.trim().is_empty(){return s.to_string();}}
 data["output"].as_array().into_iter().flatten().filter(|v|v["type"]=="message").flat_map(|v|v["content"].as_array().into_iter().flatten()).filter(|v|v["type"]=="output_text").filter_map(|v|v["text"].as_str()).collect::<Vec<_>>().join("\n")
}
pub fn record(db:&Connection,id:&str,project:&str,request:&str,provider:&Provider,data:&Value)->Result<(),String>{
 let raw=visible_text(data);let finish=json!({"status":data["status"],"finishReason":data.pointer("/choices/0/finish_reason")});
 db.execute("INSERT INTO cowrite_received(id,project_id,request_id,raw_text,provider_label,model,finish_reason,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![id,project,request,raw,provider.label,provider.model,finish.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;Ok(())
}
pub fn parse(text:&str)->Result<Value,String>{
 if let Ok(v)=parse_model_json(text){if v.is_object(){return Ok(v);}}
 // Recover only one complete JSON object. Never stitch fragments or accept truncated prose.
 if let(Some(start),Some(end))=(text.find('{'),text.rfind('}')){if end>=start{if let Ok(v)=serde_json::from_str::<Value>(&text[start..=end]){if v.is_object(){return Ok(v);}}}}
 Err("收到的回复无法识别为完整结果。已保留收到的原文，可点“查看收到的回复”；没有改动正文。".into())
}
pub fn prepare(value:&mut Value,title:&str){
 if !value.is_object(){return;}
 if let Some(action)=value["action"].as_str(){let normalized=action.trim().to_ascii_lowercase();if matches!(normalized.as_str(),"talk"|"write"|"edit"|"append"|"clarify"){value["action"]=json!(normalized);}}
 // Normalize only a known whole-prose alias, before permission and no-change checks.
 // The alias never grants whole-draft permission: talk/range/append guards still run.
 if value["action"].as_str().is_some_and(|s|s.trim().eq_ignore_ascii_case("rewrite"))&&value["draft"].as_str().is_some_and(|s|!s.trim().is_empty()){value["action"]=json!("write");}
 if !value["nextStep"].is_string(){value["nextStep"]=json!("");}
 if value["action"]=="write"&&value["title"].as_str().unwrap_or("").trim().is_empty(){value["title"]=json!(if title.trim().is_empty(){"未命名章节"}else{title});}
 if matches!(value["action"].as_str(),Some("write"|"edit"|"append"))&&!value["reply"].is_string(){value["reply"]=json!("收到一份修改候选，仍需核对。");}
}
#[tauri::command]pub fn load_cowrite_response(app:AppHandle,project_id:String,request_id:String)->Result<Value,String>{
 let db=database(&app)?;let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM cowrite_turns WHERE project_id=?1 AND id=?2)",params![project_id,request_id],|r|r.get(0)).map_err(|e|e.to_string())?;if !exists{return Err("这条请求不属于当前故事".into());}
 use rusqlite::OptionalExtension;
 let row=db.query_row("SELECT raw_text,provider_label,model,finish_reason,error,created_at,id FROM cowrite_received WHERE project_id=?1 AND request_id=?2 ORDER BY rowid DESC LIMIT 1",params![project_id,request_id],|r|Ok(json!({"available":true,"text":r.get::<_,String>(0)?,"provider":r.get::<_,String>(1)?,"model":r.get::<_,String>(2)?,"finishReason":r.get::<_,String>(3)?,"error":r.get::<_,String>(4)?,"createdAt":r.get::<_,String>(5)?,"receiptId":r.get::<_,String>(6)?}))).optional().map_err(|e|e.to_string())?;
 let mut result=row.unwrap_or(json!({"available":false,"message":"这次没有可回看的模型原文：可能尚未收到内容，或失败发生在旧版本。你的输入与原稿仍保留。"}));
 if let Some(id)=result["receiptId"].as_str(){result["recovery"]=match recovery::inspect(&db,&project_id,&request_id,id){Ok(r)=>r,Err(e)=>json!({"canSave":false,"message":e})};}Ok(result)
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn raw_incomplete_text_is_saved_without_credentials_or_context(){let db=super::super::tests::test_db();let provider=Provider{id:"fixture".into(),provider_id:"fixture".into(),name:"测试".into(),label:"测试".into(),protocol:"chat-completions".into(),base_url:"http://127.0.0.1".into(),model:"fixture-model".into(),configured:true};let data=json!({"choices":[{"finish_reason":"length","message":{"content":"未完成的虚构回复"}}],"secret":"fictional-secret-not-to-store"});record(&db,"attempt","p","request",&provider,&data).unwrap();assert!(response_text(&data).is_err());let raw:String=db.query_row("SELECT raw_text FROM cowrite_received WHERE id='attempt'",[],|r|r.get(0)).unwrap();assert_eq!(raw,"未完成的虚构回复");assert!(!raw.contains("secret"));}
 #[test]fn optional_fields_do_not_block_real_prose(){let mut r=json!({"action":"talk","reply":"本章需要明确的事件。"});prepare(&mut r,"");assert!(validate_reply(r,"talk").is_ok());let mut r=json!({"action":"write","draft":"新的正文。"});prepare(&mut r,"原章名");assert_eq!(r["title"],"原章名");assert!(validate_reply(r,"write").is_ok());assert!(validate_reply(json!({"reply":"没有行动类型"}),"auto").is_err());}
 #[test]fn recover_only_complete_single_objects(){assert!(parse("说明如下：{\"action\":\"talk\",\"reply\":\"说明\"}").is_ok());assert!(parse("```JSON\n{\"action\":\"talk\"}\n```").is_ok());for s in ["{\"draft\":\"未结束","{} {}","只有正文没有类型"]{assert!(parse(s).is_err());}}
}
