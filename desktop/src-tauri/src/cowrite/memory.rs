use super::*;
use rusqlite::OptionalExtension;

pub fn init(db:&Connection)->Result<(),String>{db.execute_batch("CREATE TABLE IF NOT EXISTS cowrite_memory_changes(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,turn_id TEXT NOT NULL,category TEXT NOT NULL,title TEXT NOT NULL,content TEXT NOT NULL,evidence TEXT NOT NULL,target_id TEXT NOT NULL DEFAULT '',impact TEXT NOT NULL DEFAULT '',status TEXT NOT NULL DEFAULT 'pending',memory_id TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS cowrite_memory_alerts(project_id TEXT NOT NULL,turn_id TEXT NOT NULL,hidden INTEGER NOT NULL DEFAULT 0,updated_at TEXT NOT NULL,PRIMARY KEY(project_id,turn_id));").map_err(|e|e.to_string())}

// Display state only: never rewrite historical replies or infer semantic equivalence.
pub fn alerts(db:&Connection,project:&str)->Result<Vec<Value>,String>{
 let mut stmt=db.prepare("SELECT t.id,t.input,t.response_json,COALESCE(a.hidden,0) FROM cowrite_turns t LEFT JOIN cowrite_memory_alerts a ON a.project_id=t.project_id AND a.turn_id=t.id WHERE t.project_id=?1 AND t.status='completed' ORDER BY t.created_at,t.rowid").map_err(|e|e.to_string())?;
 let rows=stmt.query_map([project],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,bool>(3)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 let mut result=Vec::new();
 for (id,input,raw,hidden) in rows{
  let reply:Value=serde_json::from_str(&raw).unwrap_or(json!({}));
  if reply["memoryWarning"].as_str().unwrap_or("").is_empty(){continue;}
  let proposals=reply["memoryChanges"].as_array();let mut unresolved=proposals.map_or(true,|p|p.is_empty());
  for p in proposals.into_iter().flatten().take(8){
   let content=p["content"].as_str().unwrap_or("").trim();
   let handled=!content.is_empty()&&db.query_row("SELECT EXISTS(SELECT 1 FROM cowrite_memory_changes WHERE project_id=?1 AND trim(content)=?2 AND status IN ('confirmed','dismissed','pending')) OR EXISTS(SELECT 1 FROM memory_items WHERE project_id=?1 AND trim(content)=?2 AND status='confirmed')",params![project,content],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())?;
   if !handled{unresolved=true;}
  }
  result.push(json!({"id":id,"input":input,"status":if hidden{"hidden"}else if unresolved{"unresolved"}else{"handled"}}));
 }
 Ok(result)
}

fn set_alert_hidden(db:&Connection,project:&str,turn:&str,hidden:bool)->Result<(),String>{
 let raw:String=db.query_row("SELECT response_json FROM cowrite_turns WHERE id=?1 AND project_id=?2 AND status='completed'",params![turn,project],|r|r.get(0)).map_err(|_|"找不到本书的这条提醒".to_string())?;
 let reply:Value=serde_json::from_str(&raw).unwrap_or(json!({}));
 if reply["memoryWarning"].as_str().unwrap_or("").is_empty(){return Err("这次讨论没有未入档提醒".into());}
 db.execute("INSERT INTO cowrite_memory_alerts(project_id,turn_id,hidden,updated_at) VALUES(?1,?2,?3,?4) ON CONFLICT(project_id,turn_id) DO UPDATE SET hidden=excluded.hidden,updated_at=excluded.updated_at",params![project,turn,hidden,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;Ok(())
}

#[tauri::command]
pub fn set_cowrite_memory_alert_hidden(app:AppHandle,project_id:String,turn_id:String,hidden:bool)->Result<(),String>{set_alert_hidden(&database(&app)?,&project_id,&turn_id,hidden)}

pub fn formal(db:&Connection,project:&str)->Result<Vec<Value>,String>{
 let mut stmt=db.prepare("SELECT id,category,title,content,updated_at FROM memory_items WHERE project_id=?1 AND status='confirmed' ORDER BY id").map_err(|e|e.to_string())?;
 let rows=stmt.query_map([project],|r|Ok(json!({"id":r.get::<_,String>(0)?,"category":r.get::<_,String>(1)?,"title":r.get::<_,String>(2)?,"content":r.get::<_,String>(3)?,"updatedAt":r.get::<_,String>(4)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;Ok(rows)
}

pub fn list(db:&Connection,project:&str)->Result<Vec<Value>,String>{
 let mut stmt=db.prepare("SELECT id,turn_id,category,title,content,evidence,target_id,impact,status,memory_id FROM cowrite_memory_changes WHERE project_id=?1 ORDER BY created_at DESC,rowid DESC").map_err(|e|e.to_string())?;
 let rows=stmt.query_map([project],|r|Ok(json!({"id":r.get::<_,String>(0)?,"turnId":r.get::<_,String>(1)?,"category":r.get::<_,String>(2)?,"title":r.get::<_,String>(3)?,"content":r.get::<_,String>(4)?,"evidence":r.get::<_,String>(5)?,"targetId":r.get::<_,String>(6)?,"impact":r.get::<_,String>(7)?,"status":r.get::<_,String>(8)?,"memoryId":r.get::<_,String>(9)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;Ok(rows)
}

pub fn extract(db:&Connection,project:&str,turn:&str,input:&str,reply:&mut Value)->Result<(),String>{
 let mut ids=Vec::new();let mut skipped=Vec::new();
 reply.as_object_mut().map(|r|{r.remove("memoryWarning");r.remove("memorySkipped");});
 if let Some(changes)=reply["memoryChanges"].as_array(){for c in changes.iter().take(8){
  let title=c["title"].as_str().unwrap_or("").trim();let content=c["content"].as_str().unwrap_or("").trim();let evidence=c["evidence"].as_str().unwrap_or("").trim();let category=c["category"].as_str().unwrap_or("story");let target=c["targetId"].as_str().unwrap_or("");
  let check=assess(db,project,turn,input,c)?;
  if check["status"]=="blocked"{skipped.push(json!({"title":title,"reason":check["reason"]}));continue;}
  if check["status"]=="existing"{if let Some(id)=check["changeId"].as_str().filter(|s|!s.is_empty()){ids.push(id.to_string());}continue;}
  let id=Uuid::new_v4().to_string();let now=chrono::Utc::now().to_rfc3339();
  db.execute("INSERT INTO cowrite_memory_changes(id,project_id,turn_id,category,title,content,evidence,target_id,impact,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?10)",params![id,project,turn,category,title,content,evidence,target,c["impact"].as_str().unwrap_or("尚未给出影响判断，确认前请核对现有资料。"),now]).map_err(|e|e.to_string())?;ids.push(id);
 }}
 reply["memoryChangeIds"]=json!(ids);if !skipped.is_empty(){reply["memoryWarning"]=json!("有些想法尚未入待确认。可查看具体原因并找回；原话和正文仍保留。");reply["memorySkipped"]=json!(skipped);}
 else if requests_setting_review(input)&&reply["memoryChanges"].as_array().map_or(true,|v|v.is_empty()){
  reply["memoryWarning"]=json!("你要求整理为设定，但这次模型没有返回设定条目。原话已保存，尚未进入待确认，也没有确认入档。");
 }Ok(())
}

// Only this turn or explicitly selected, frozen rewrite feedback may be evidence.
// Never search arbitrary history or accept model-authored source identifiers.
fn source(db:&Connection,project:&str,turn:&str,input:&str,evidence:&str)->Result<Option<Value>,String>{
 if evidence.chars().count()<2{return Ok(None);}
 let raw:String=db.query_row("SELECT r.scope_json FROM cowrite_requests r JOIN cowrite_turns t ON t.id=r.id WHERE t.id=?1 AND t.project_id=?2",params![turn,project],|r|r.get(0)).optional().map_err(|e|e.to_string())?.unwrap_or_default();
 let scope:Value=serde_json::from_str(&raw).unwrap_or(json!({}));
 if input.contains(evidence){return Ok(Some(json!({"turnId":turn,"input":input,"label":"本轮作者原话","scope":scope["requirementScope"]})));}
 let selected=&scope["revisionConfirmation"]["feedbackIds"];
 for f in scope["revisionFeedback"].as_array().into_iter().flatten(){
  let Some(id)=f["id"].as_str() else{continue;};
  if !selected.as_array().is_some_and(|a|a.iter().any(|v|v==id)){continue;}
  let original:Option<(String,String)>=db.query_row("SELECT t.input,r.scope_json FROM cowrite_turns t JOIN cowrite_requests r ON r.id=t.id WHERE t.id=?1 AND t.project_id=?2 AND t.status IN ('completed','failed')",params![id,project],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
  if let Some((original,raw))=original {if f["input"]==original&&original.contains(evidence){let old:Value=serde_json::from_str(&raw).unwrap_or(json!({}));return Ok(Some(json!({"turnId":id,"input":original,"label":"此前作者原话 · 本次改稿时明确选用","scope":old["requirementScope"]})));}}
 }
 Ok(None)
}

fn assess(db:&Connection,project:&str,turn:&str,input:&str,c:&Value)->Result<Value,String>{
 let title=c["title"].as_str().unwrap_or("").trim();let content=c["content"].as_str().unwrap_or("").trim();let evidence=c["evidence"].as_str().unwrap_or("").trim();let category=c["category"].as_str().unwrap_or("story");let target=c["targetId"].as_str().unwrap_or("");
 let blocked=|reason:&str|json!({"status":"blocked","reason":reason});
 if title.is_empty()||content.is_empty()||content.chars().count()>10000||!valid_category(category){return Ok(blocked("整理的标题、内容或分类不完整，不能直接入档。"));}
 let Some(origin)=source(db,project,turn,input,evidence)? else{return Ok(blocked("未能在本轮原话或你勾选的改稿意见中核对引用；不会把AI补写当作你的决定。"));};
 if category=="style"&&origin["scope"]!="book"&&!requests_setting_review(origin["input"].as_str().unwrap_or("")){return Ok(blocked("这条文字要求尚未明确要整理为设定，仍按原讨论范围保留；不会自动升级为全书规则。"));}
 if !target.is_empty(){let valid:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM memory_items WHERE id=?1 AND project_id=?2 AND status='confirmed')",params![target,project],|r|r.get(0)).map_err(|e|e.to_string())?;if !valid{return Ok(blocked("要替换的旧设定已经不存在或不再生效，请重新核对。"));}}
 let existing:Option<(String,String)>=db.query_row("SELECT id,status FROM cowrite_memory_changes WHERE project_id=?1 AND content=?2 ORDER BY created_at DESC,rowid DESC LIMIT 1",params![project,content],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
 if let Some((id,status))=existing{return Ok(json!({"status":"existing","reason":if status=="dismissed"{"你已选择不采用，不会重新放入待确认。"}else if status=="confirmed"{"已经确认，不重复添加。"}else{"已经在待确认里，不重复添加。"},"changeId":id,"changeStatus":status,"source":origin}));}
 let formal:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM memory_items WHERE project_id=?1 AND content=?2 AND status='confirmed')",params![project,content],|r|r.get(0)).map_err(|e|e.to_string())?;
 Ok(if formal{json!({"status":"existing","reason":"相同内容已经是正式设定。","source":origin})}else{json!({"status":"ready","reason":"原话出处已核对；AI的整理含义仍需你审阅。","source":origin})})
}

// Explicit filing is permission to stage a review, never permission to confirm
// or to change the saved discussion scope. Ignore quoted dialogue and negation.
fn requests_setting_review(input:&str)->bool{
 let mut plain=String::new();let mut closing=None;
 for c in input.chars(){
  if let Some(end)=closing{if c==end{closing=None;}continue;}
  if let Some(end)=match c{'“'=>Some('”'),'‘'=>Some('’'),'「'=>Some('」'),'『'=>Some('』'),'"'=>Some('"'),_=>None}{closing=Some(end);continue;}
  if !c.is_whitespace(){plain.push(c);}
 }
 plain.split(['。','！','!','？','?','；',';','，',',','\n']).any(|clause|{
  let filing=["写进","写入","记入","加入","加进","添加到","放进","整理成","整理为","保存为","记到"].iter().any(|verb|
   ["设定","正式设定","本书设定","全书设定","故事设定"].iter().any(|noun|clause.contains(&format!("{verb}{noun}"))));
  filing&&!["不要","不用","不必","别","暂不","先不","不想","不需要","不应该","不可以","不能","无需","只是举例","比如说","假如","如果","是否","怎么","如何","为什么"].iter().any(|word|clause.contains(word))
 })
}

fn recovery_preview(db:&Connection,project:&str,request:&str)->Result<Value,String>{
 let (input,scope):(String,String)=db.query_row("SELECT t.input,r.scope_json FROM cowrite_turns t JOIN cowrite_requests r ON r.id=t.id WHERE t.id=?1 AND t.project_id=?2 AND t.status='completed'",params![request,project],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|"找不到本书已完成的这次讨论".to_string())?;
 let raw:String=db.query_row("SELECT raw_text FROM cowrite_received WHERE project_id=?1 AND request_id=?2 ORDER BY created_at DESC,rowid DESC LIMIT 1",params![project,request],|r|r.get(0)).optional().map_err(|e|e.to_string())?.unwrap_or_default();
 let reply=replies::parse(&raw).unwrap_or(json!({}));let mut items=Vec::new();
 for (index,c) in reply["memoryChanges"].as_array().into_iter().flatten().take(8).enumerate(){let mut item=assess(db,project,request,&input,c)?;item["index"]=json!(index);let mut safe=json!({});for field in ["title","content","evidence","category","targetId","impact"]{safe[field]=json!(c[field].as_str().unwrap_or(if field=="category"{"story"}else{""}));}item["proposal"]=safe;items.push(item);}
 let basis=json!({"raw":raw,"scope":scope,"formal":formal(db,project)?}).to_string();
 Ok(json!({"requestId":request,"input":input,"basis":basis,"items":items}))
}

fn recover(db:&mut Connection,project:&str,request:&str,basis:&str,indexes:&[usize])->Result<Value,String>{
 let tx=db.transaction().map_err(|e|e.to_string())?;let preview=recovery_preview(&tx,project,request)?;
 if preview["basis"]!=basis{return Err("原回复或正式设定已变化，请重新载入后核对。未新增待确认内容。".into());}
 if indexes.is_empty(){return Err("请先选择要放入待确认的想法。".into());}
 let mut changes=Vec::new();let mut seen=std::collections::HashSet::new();
 for index in indexes{if !seen.insert(index){continue;}let row=preview["items"].as_array().and_then(|a|a.iter().find(|r|r["index"].as_u64()==Some(*index as u64))).ok_or("找不到选中的想法")?;if row["status"]=="blocked"{return Err("选中的想法尚不能核对出处，不会入档。".into());}changes.push(row["proposal"].clone());}
 let mut reply=json!({"memoryChanges":changes});extract(&tx,project,request,preview["input"].as_str().unwrap_or(""),&mut reply)?;
 tx.commit().map_err(|e|e.to_string())?;Ok(reply)
}

#[tauri::command]
pub fn preview_cowrite_memory_recovery(app:AppHandle,project_id:String,request_id:String)->Result<Value,String>{let db=database(&app)?;recovery_preview(&db,&project_id,&request_id)}
#[tauri::command]
pub fn recover_cowrite_memory(app:AppHandle,project_id:String,request_id:String,basis:String,indexes:Vec<usize>)->Result<Value,String>{let mut db=database(&app)?;recover(&mut db,&project_id,&request_id,&basis,&indexes)}

fn valid_category(category:&str)->bool{matches!(category,"premise"|"story"|"character"|"relationship"|"world"|"rules"|"plot"|"ending"|"style")}

pub(super) fn review(db:&Connection,project:&str,id:&str)->Result<Value,String>{
 let change=list(db,project)?.into_iter().find(|c|c["id"]==id).ok_or("找不到这条待确认内容")?;
 let confirmed=formal(db,project)?;
 let mut stmt=db.prepare("SELECT id,kind,title,content FROM artifacts WHERE project_id=?1 AND status NOT IN ('trashed','rejected','deprecated') ORDER BY updated_at DESC").map_err(|e|e.to_string())?;
 let materials=stmt.query_map([project],|r|Ok(json!({"id":r.get::<_,String>(0)?,"kind":r.get::<_,String>(1)?,"title":r.get::<_,String>(2)?,"content":r.get::<_,String>(3)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 // Corpus token binds the confirmation to all formal records, not merely the suggested replacement.
 let turn=change["turnId"].as_str().unwrap_or("");let input:String=db.query_row("SELECT input FROM cowrite_turns WHERE project_id=?1 AND id=?2",params![project,turn],|r|r.get(0)).optional().map_err(|e|e.to_string())?.unwrap_or_default();
 let origin=source(db,project,turn,&input,change["evidence"].as_str().unwrap_or(""))?;
 Ok(json!({"change":change,"source":origin,"formal":confirmed,"basis":serde_json::to_string(&confirmed).map_err(|e|e.to_string())?,"materials":materials}))
}

#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Decision{pub change_id:String,pub accept:bool,pub basis:String,pub title:String,pub content:String,pub category:String,pub target_id:String,pub checked:bool}

pub(super) fn resolve(db:&mut Connection,project:&str,d:Decision)->Result<(),String>{
 let tx=db.transaction().map_err(|e|e.to_string())?;
 let change=list(&tx,project)?.into_iter().find(|c|c["id"]==d.change_id).ok_or("这条内容不属于当前故事")?;
 if change["status"]!="pending"{return Err("这条内容已经处理，请刷新查看".into());}
 let now=chrono::Utc::now().to_rfc3339();
 if !d.accept {tx.execute("UPDATE cowrite_memory_changes SET status='dismissed',updated_at=?2 WHERE id=?1",params![d.change_id,now]).map_err(|e|e.to_string())?;return tx.commit().map_err(|e|e.to_string());}
 if !d.checked||d.title.trim().is_empty()||d.content.trim().is_empty()||!valid_category(&d.category){return Err("请核对内容、旧设定和影响，再勾选确认".into());}
 if d.content.chars().count()>10000{return Err("单条设定过长，请拆成较小的内容".into());}
 let current=formal(&tx,project)?;
 if serde_json::to_string(&current).map_err(|e|e.to_string())?!=d.basis{return Err("正式设定在你审阅期间发生了变化，请关闭并重新打开这条内容核对；本次没有修改设定".into());}
 let old=if d.target_id.is_empty(){None}else{Some(current.iter().find(|m|m["id"]==d.target_id).ok_or("被替换的设定已不再有效，请重新审阅")?.clone())};
 if old.is_none()&&current.iter().any(|m|m["content"]==d.content.trim()){return Err("相同内容已经是正式设定，无需重复添加；可以选择‘不采用这条’".into());}
 if old.is_some(){tx.execute("UPDATE memory_items SET status='deprecated',updated_at=?3 WHERE id=?1 AND project_id=?2",params![d.target_id,project,now]).map_err(|e|e.to_string())?;}
 let id=Uuid::new_v4().to_string();
 tx.execute("INSERT INTO memory_items(id,project_id,category,title,content,status,source_text,reason,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,'confirmed',?6,?7,?8,?8)",params![id,project,d.category,d.title.trim(),d.content.trim(),change["evidence"].as_str().unwrap_or(""),format!("连续共创：作者逐项审阅确认；来源请求 {}",change["turnId"].as_str().unwrap_or("")),now]).map_err(|e|e.to_string())?;
 tx.execute("UPDATE cowrite_memory_changes SET status='confirmed',memory_id=?2,title=?3,content=?4,category=?5,target_id=?6,updated_at=?7 WHERE id=?1",params![d.change_id,id,d.title.trim(),d.content.trim(),d.category,d.target_id,now]).map_err(|e|e.to_string())?;
 tx.execute("UPDATE cowrite_state SET revision=revision+1,updated_at=?2 WHERE project_id=?1",params![project,now]).map_err(|e|e.to_string())?;
 tx.execute("UPDATE projects SET updated_at=?2 WHERE id=?1",params![project,now]).map_err(|e|e.to_string())?;
 record_creation_event(&tx,project,"setting_confirmed",d.title.trim(),d.content.trim(),"memory",&id,"confirmed",&json!({"cowriteChangeId":d.change_id,"previous":old,"impact":change["impact"],"authorReviewed":true}).to_string())?;
 tx.commit().map_err(|e|e.to_string())
}

#[tauri::command]
pub fn review_cowrite_memory(app:AppHandle,project_id:String,change_id:String)->Result<Value,String>{let db=database(&app)?;review(&db,&project_id,&change_id)}
#[tauri::command]
pub fn resolve_cowrite_memory(app:AppHandle,project_id:String,decision:Decision)->Result<(),String>{let mut db=database(&app)?;resolve(&mut db,&project_id,decision)}

#[cfg(test)] mod tests{
 use super::*;
 #[test]fn alert_status_tracks_resolution_without_changing_history(){
  let db=Connection::open_in_memory().unwrap();init(&db).unwrap();
  db.execute_batch("CREATE TABLE cowrite_turns(id TEXT,project_id TEXT,input TEXT,status TEXT,response_json TEXT,created_at TEXT);CREATE TABLE memory_items(project_id TEXT,content TEXT,status TEXT);").unwrap();
  let raw=json!({"memoryWarning":"old warning","memoryChanges":[{"content":"规则一"}]}).to_string();
  db.execute("INSERT INTO cowrite_turns VALUES('t','p','原话','completed',?1,'now')",[&raw]).unwrap();
  assert_eq!(alerts(&db,"p").unwrap()[0]["status"],"unresolved");
  db.execute("INSERT INTO cowrite_memory_changes(id,project_id,turn_id,category,title,content,evidence,status,created_at,updated_at) VALUES('c','p','t','world','规则','规则一','原话','pending','now','now')",[]).unwrap();
  for status in ["pending","confirmed","dismissed"]{db.execute("UPDATE cowrite_memory_changes SET status=?1",[status]).unwrap();assert_eq!(alerts(&db,"p").unwrap()[0]["status"],"handled");}
  let mixed=json!({"memoryWarning":"old warning","memoryChanges":[{"content":"规则一"},{"content":"规则二"}]}).to_string();
  db.execute("UPDATE cowrite_turns SET response_json=?1",[&mixed]).unwrap();
  assert_eq!(alerts(&db,"p").unwrap()[0]["status"],"unresolved");
  assert!(set_alert_hidden(&db,"other","t",true).is_err());
  set_alert_hidden(&db,"p","t",true).unwrap();assert_eq!(alerts(&db,"p").unwrap()[0]["status"],"hidden");
  set_alert_hidden(&db,"p","t",false).unwrap();assert_eq!(alerts(&db,"p").unwrap()[0]["status"],"unresolved");
  db.execute("INSERT INTO memory_items VALUES('p','规则二','confirmed')",[]).unwrap();assert_eq!(alerts(&db,"p").unwrap()[0]["status"],"handled");
  assert_eq!(db.query_row("SELECT response_json FROM cowrite_turns",[],|r|r.get::<_,String>(0)).unwrap(),mixed);
  db.execute("UPDATE cowrite_turns SET response_json=?1",[json!({"memoryWarning":"没有条目"}).to_string()]).unwrap();assert_eq!(alerts(&db,"p").unwrap()[0]["status"],"unresolved");
 }
 #[test]fn explicit_filing_is_only_review_permission_and_ignores_negation_and_quotes(){
  for input in ["将西幻语境写进设定里面","请把这点加入全书设定","不要改正文，把用词要求整理为设定","将这句话“不要用中式称谓”写进设定"]{assert!(requests_setting_review(input),"{input}");}
  for input in ["这一章少用比喻","不要将西幻语境写进设定","别把这条写入设定","我不想将这些写进设定","怎么把用词写进设定？","角色说：‘只是举例’","角色说：“将西幻语境写进设定里面”","如果把这些写进设定会怎样"]{assert!(!requests_setting_review(input),"{input}");}
 }
 fn style_fixture()->Connection{
  let db=fixture();
  db.execute("UPDATE cowrite_turns SET input='将西幻语境写进设定里面' WHERE id='old'",[]).unwrap();
  let raw=json!({"memoryChanges":[{"category":"style","title":"西幻用词","content":"本书用词符合西幻语境","evidence":"将西幻语境写进设定里面"}]}).to_string();
  db.execute("UPDATE cowrite_received SET request_id='old',raw_text=?1 WHERE id='r'",[raw]).unwrap();db
 }
 #[test]fn explicit_style_request_can_be_recovered_without_changing_scope_or_formal_records(){
  let mut db=style_fixture();let preview=recovery_preview(&db,"p","old").unwrap();
  assert_eq!(preview["items"][0]["status"],"ready");
  let before_scope:String=db.query_row("SELECT scope_json FROM cowrite_requests WHERE id='old'",[],|r|r.get(0)).unwrap();
  let saved=recover(&mut db,"p","old",preview["basis"].as_str().unwrap(),&[0]).unwrap();
  let again=recover(&mut db,"p","old",preview["basis"].as_str().unwrap(),&[0]).unwrap();
  assert_eq!(saved["memoryChangeIds"],again["memoryChangeIds"]);assert!(formal(&db,"p").unwrap().is_empty());
  assert_eq!(list(&db,"p").unwrap().len(),1);assert_eq!(list(&db,"p").unwrap()[0]["status"],"pending");
  assert_eq!(before_scope,db.query_row("SELECT scope_json FROM cowrite_requests WHERE id='old'",[],|r|r.get::<_,String>(0)).unwrap());
  assert_eq!(recovery_preview(&db,"p","old").unwrap()["items"][0]["changeStatus"],"pending");
  db.execute("UPDATE cowrite_memory_changes SET status='dismissed'",[]).unwrap();
  assert_eq!(recovery_preview(&db,"p","old").unwrap()["items"][0]["changeStatus"],"dismissed");
 }
 #[test]fn new_style_filing_stages_but_never_silently_confirms_and_missing_items_are_reported(){
  let db=style_fixture();let mut reply=json!({"memoryChanges":[{"category":"style","title":"西幻用词","content":"本书用词符合西幻语境","evidence":"将西幻语境写进设定里面"}]});
  extract(&db,"p","old","将西幻语境写进设定里面",&mut reply).unwrap();
  assert_eq!(reply["memoryChangeIds"].as_array().unwrap().len(),1);assert!(reply["memoryWarning"].is_null());assert!(formal(&db,"p").unwrap().is_empty());
  let mut missing=json!({"reply":"已经记录好了"});extract(&db,"p","old","将西幻语境写进设定里面",&mut missing).unwrap();
  assert!(missing["memoryWarning"].as_str().unwrap().contains("没有返回设定条目"));
 }
 fn fixture()->Connection{
  let db=super::super::tests::test_db();ensure_state(&db,"p").unwrap();db.execute("INSERT INTO projects VALUES('q','now')",[]).unwrap();
  for (id,project,input,scope) in [("old","p","我觉得基层应该是好的",json!({"requirementScope":"turn"})),("other","q","我觉得基层应该是好的",json!({})),("rewrite","p","请按意见重写",json!({"revisionConfirmation":{"feedbackIds":["old"]},"revisionFeedback":[{"id":"old","input":"我觉得基层应该是好的"}]}))]{
   db.execute("INSERT INTO cowrite_turns(id,project_id,input,status,base_revision,created_at,updated_at) VALUES(?1,?2,?3,'completed',0,'now','now')",params![id,project,input]).unwrap();
   db.execute("INSERT INTO cowrite_requests VALUES(?1,'','',?2)",params![id,scope.to_string()]).unwrap();
  }
  let raw=json!({"memoryChanges":[{"category":"world","title":"基层底色","content":"基层是好的，属于待确认想法。","evidence":"基层应该是好的"},{"category":"world","title":"模型猜测","content":"主角有宝剑","evidence":"没有说过宝剑"}]}).to_string();
  db.execute("INSERT INTO cowrite_received(id,project_id,request_id,raw_text,provider_label,model,finish_reason,created_at) VALUES('r','p','rewrite',?1,'fixture','fixture','stop','now')",[raw]).unwrap();db
 }
 #[test]fn selected_historical_feedback_has_verified_provenance(){let db=fixture();let p=recovery_preview(&db,"p","rewrite").unwrap();assert_eq!(p["items"][0]["status"],"ready");assert_eq!(p["items"][0]["source"]["turnId"],"old");assert_eq!(p["items"][1]["status"],"blocked");assert!(list(&db,"p").unwrap().is_empty());assert!(recovery_preview(&db,"q","rewrite").is_err());}
 #[test]fn unselected_cross_project_and_forged_feedback_are_rejected(){let db=fixture();for scope in [json!({"revisionFeedback":[{"id":"old","input":"我觉得基层应该是好的"}]}),json!({"revisionConfirmation":{"feedbackIds":["other"]},"revisionFeedback":[{"id":"other","input":"我觉得基层应该是好的"}]}),json!({"revisionConfirmation":{"feedbackIds":["old"]},"revisionFeedback":[{"id":"old","input":"伪造：基层应该是好的"}]})]{db.execute("UPDATE cowrite_requests SET scope_json=?1 WHERE id='rewrite'",[scope.to_string()]).unwrap();assert_eq!(recovery_preview(&db,"p","rewrite").unwrap()["items"][0]["status"],"blocked");}}
 #[test]fn recovery_is_explicit_atomic_and_retry_safe(){let mut db=fixture();let p=recovery_preview(&db,"p","rewrite").unwrap();let basis=p["basis"].as_str().unwrap();assert!(recover(&mut db,"p","rewrite",basis,&[0,1]).is_err());assert!(list(&db,"p").unwrap().is_empty());assert!(recover(&mut db,"p","rewrite","stale",&[0]).is_err());let first=recover(&mut db,"p","rewrite",basis,&[0,0]).unwrap();let again=recover(&mut db,"p","rewrite",basis,&[0]).unwrap();assert_eq!(first["memoryChangeIds"],again["memoryChangeIds"]);assert_eq!(list(&db,"p").unwrap().len(),1);assert_eq!(list(&db,"p").unwrap()[0]["status"],"pending");assert!(formal(&db,"p").unwrap().is_empty());assert_eq!(review(&db,"p",first["memoryChangeIds"][0].as_str().unwrap()).unwrap()["source"]["input"],"我觉得基层应该是好的");}
 #[test]fn dismissed_memory_is_not_resurrected(){let mut db=fixture();let p=recovery_preview(&db,"p","rewrite").unwrap();let basis=p["basis"].as_str().unwrap();recover(&mut db,"p","rewrite",basis,&[0]).unwrap();db.execute("UPDATE cowrite_memory_changes SET status='dismissed'",[]).unwrap();recover(&mut db,"p","rewrite",basis,&[0]).unwrap();assert_eq!(list(&db,"p").unwrap().len(),1);assert_eq!(list(&db,"p").unwrap()[0]["status"],"dismissed");}
 #[test]fn historical_local_style_is_not_promoted_to_book_style(){let db=fixture();let c=json!({"category":"style","title":"文风","content":"善良文风","evidence":"基层应该是好的"});assert_eq!(assess(&db,"p","rewrite","请按意见重写",&c).unwrap()["status"],"blocked");db.execute("UPDATE cowrite_requests SET scope_json='{\"requirementScope\":\"book\"}' WHERE id='old'",[]).unwrap();assert_eq!(assess(&db,"p","rewrite","请按意见重写",&c).unwrap()["status"],"ready");}
 #[test]fn changed_formal_basis_blocks_recovery(){let mut db=fixture();let p=recovery_preview(&db,"p","rewrite").unwrap();db.execute("INSERT INTO memory_items VALUES('m','p','world','规则','已经改变','confirmed','原话','','now','now')",[]).unwrap();assert!(recover(&mut db,"p","rewrite",p["basis"].as_str().unwrap(),&[0]).is_err());assert!(list(&db,"p").unwrap().is_empty());}
 #[test]fn new_reply_automatically_stages_verified_feedback_not_formal_memory(){let db=fixture();let mut reply=json!({"memoryChanges":[{"category":"world","title":"基层底色","content":"基层是好的","evidence":"基层应该是好的"}]});extract(&db,"p","rewrite","请按意见重写",&mut reply).unwrap();assert_eq!(list(&db,"p").unwrap().len(),1);assert!(formal(&db,"p").unwrap().is_empty());assert!(reply["memoryWarning"].is_null());}
 #[test]fn malformed_proposal_cannot_crash_preview_or_be_recovered(){let db=fixture();db.execute("UPDATE cowrite_received SET raw_text=?1 WHERE id='r'",[json!({"memoryChanges":[{"title":{"bad":true},"content":["bad"],"evidence":32}]}).to_string()]).unwrap();let p=recovery_preview(&db,"p","rewrite").unwrap();assert_eq!(p["items"][0]["status"],"blocked");assert!(p["items"][0]["proposal"]["title"].is_string());}
 #[test]#[ignore="explicit opt-in read-only saved-request diagnostic"]fn inspect_saved_request_read_only(){let path=std::env::var("NOVEL_MEMORY_AUDIT_DB").unwrap();let project=std::env::var("NOVEL_MEMORY_AUDIT_PROJECT").unwrap();let request=std::env::var("NOVEL_MEMORY_AUDIT_REQUEST").unwrap();let db=Connection::open_with_flags(path,rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();let p=recovery_preview(&db,&project,&request).unwrap();assert!(p["items"].as_array().unwrap().iter().any(|i|i["status"]=="ready"));println!("Saved reply verified: at least one recoverable proposal, no writes performed.");}
 #[test] fn evidence_and_confirmation_are_required_and_old_memory_is_preserved(){
  let mut db=super::super::tests::test_db();ensure_state(&db,"p").unwrap();
  db.execute("INSERT INTO memory_items VALUES('m','p','character','人物','旧设定','confirmed','原话','','now','now')",[]).unwrap();
  let mut reply=json!({"memoryChanges":[{"category":"character","title":"人物","content":"新设定","evidence":"可以动摇","targetId":"m","impact":"可能影响人物弧线"},{"category":"world","title":"AI猜测","content":"猜测","evidence":"不在原话中"}]});
  extract(&db,"p","turn","我觉得可以动摇",&mut reply).unwrap();assert_eq!(list(&db,"p").unwrap().len(),1);assert_eq!(formal(&db,"p").unwrap()[0]["content"],"旧设定");
  let id=reply["memoryChangeIds"][0].as_str().unwrap().to_string();let r=review(&db,"p",&id).unwrap();
  let decision=|basis:String|Decision{change_id:id.clone(),accept:true,basis,title:"人物".into(),content:"新设定".into(),category:"character".into(),target_id:"m".into(),checked:true};
  assert!(resolve(&mut db,"p",decision("stale".into())).is_err());assert_eq!(formal(&db,"p").unwrap()[0]["content"],"旧设定");
  resolve(&mut db,"p",decision(r["basis"].as_str().unwrap().into())).unwrap();assert_eq!(formal(&db,"p").unwrap()[0]["content"],"新设定");
  assert_eq!(db.query_row("SELECT content FROM memory_items WHERE id='m'",[],|r|r.get::<_,String>(0)).unwrap(),"旧设定");
  assert!(resolve(&mut db,"p",decision(r["basis"].as_str().unwrap().into())).is_err());
 }
}
