use super::*;

pub(super) fn init(db:&Connection)->Result<(),String>{db.execute_batch("CREATE TABLE IF NOT EXISTS cowrite_discussion_notes(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,turn_id TEXT NOT NULL UNIQUE,chapter_id TEXT NOT NULL DEFAULT '',scope TEXT NOT NULL,content TEXT NOT NULL,evidence TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'active',revision INTEGER NOT NULL DEFAULT 1,edits_json TEXT NOT NULL DEFAULT '[]',updated_at TEXT NOT NULL);").map_err(|e|e.to_string())}

// Stable rowid cursor: newer turns cannot shift a previously fetched page.
pub(super) fn page(db:&Connection,project:&str,chapter:Option<&str>,query:&str,before:Option<i64>)->Result<Value,String>{
 let mut stmt=db.prepare("SELECT t.rowid,t.id,t.input,t.status,t.response_json,t.error,t.created_at,COALESCE(r.base_id,''),COALESCE(json_extract(r.scope_json,'$.chapter.id'),''),COALESCE(json_extract(r.scope_json,'$.discussionArea'),'chapter'),COALESCE(json_extract(r.scope_json,'$.requirementScope'),'turn') FROM cowrite_turns t LEFT JOIN cowrite_requests r ON r.id=t.id WHERE t.project_id=?1 AND (?2 IS NULL OR (CASE WHEN json_extract(r.scope_json,'$.discussionArea')='book' THEN '__book__' ELSE COALESCE(json_extract(r.scope_json,'$.chapter.id'),'') END)=?2) AND (?3 IS NULL OR t.rowid<?3) AND (?4='' OR instr(t.input,?4)>0 OR instr(COALESCE(json_extract(t.response_json,'$.reply'),''),?4)>0) ORDER BY t.rowid DESC LIMIT 31").map_err(|e|e.to_string())?;
 let mut rows=stmt.query_map(params![project,chapter,before,query],|r|{let raw:String=r.get(4)?;Ok(json!({"cursor":r.get::<_,i64>(0)?,"id":r.get::<_,String>(1)?,"input":r.get::<_,String>(2)?,"status":r.get::<_,String>(3)?,"response":serde_json::from_str::<Value>(&raw).unwrap_or(json!({})),"error":r.get::<_,String>(5)?,"createdAt":r.get::<_,String>(6)?,"baseId":r.get::<_,String>(7)?,"chapterId":r.get::<_,String>(8)?,"discussionArea":r.get::<_,String>(9)?,"requirementScope":r.get::<_,String>(10)?}))}).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 let has_more=rows.len()>30;rows.truncate(30);let next=if has_more{rows.last().map(|t|t["cursor"].clone()).unwrap_or(Value::Null)}else{Value::Null};rows.reverse();Ok(json!({"turns":rows,"nextCursor":next}))
}

pub(super) fn requirement(input:&str,chapter:bool,requested:Option<&str>)->Result<String,String>{
 match requested.unwrap_or("auto") {"turn"=>return Ok("turn".into()),"book"=>return Ok("book".into()),"chapter"=>return if chapter{Ok("chapter".into())}else{Err("请先进入一章，再选择本章范围".into())},"auto"=>{},_=>return Err("未知的要求范围".into())}
 // Explicit local scope wins over a general style word; never infer global scope from genre.
 if ["这一段","这段","这句话","这句","本段","这次","选中"].iter().any(|w|input.contains(w)){return Ok("turn".into());}
 if ["全书","整本书","以后都","后面都","所有章节"].iter().any(|w|input.split(['，','。','；',',',';','\n']).any(|part|part.find(w).is_some_and(|at|{let before=&part[..at];!["不要","不用","不是","别"].iter().any(|n|before.ends_with(n))}))){return Ok("book".into());}
 if chapter&&["这一章","本章","整章"].iter().any(|w|input.contains(w)){return Ok("chapter".into());}
 Ok("turn".into())
}

pub(super) fn notes(db:&Connection,project:&str)->Result<Vec<Value>,String>{
 let mut stmt=db.prepare("SELECT id,turn_id,chapter_id,scope,content,evidence,status,revision,edits_json,updated_at FROM cowrite_discussion_notes WHERE project_id=?1 ORDER BY rowid DESC").map_err(|e|e.to_string())?;
 let rows=stmt.query_map([project],|r|{let raw:String=r.get(8)?;Ok(json!({"id":r.get::<_,String>(0)?,"turnId":r.get::<_,String>(1)?,"chapterId":r.get::<_,String>(2)?,"scope":r.get::<_,String>(3)?,"content":r.get::<_,String>(4)?,"evidence":r.get::<_,String>(5)?,"status":r.get::<_,String>(6)?,"revision":r.get::<_,i64>(7)?,"edits":serde_json::from_str::<Value>(&raw).unwrap_or(json!([])),"updatedAt":r.get::<_,String>(9)?}))}).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;Ok(rows)
}

pub(super) fn extract(db:&Connection,project:&str,turn:&str,input:&str,scope:&Value,reply:&mut Value)->Result<(),String>{
 let summary=&reply["discussionSummary"];let content=summary["content"].as_str().unwrap_or("").trim();let evidence=summary["evidence"].as_str().unwrap_or("").trim();
 if content.is_empty()||content.chars().count()>1200||evidence.chars().count()<2||!input.contains(evidence){return Ok(());}
 let requirement=scope["requirementScope"].as_str().unwrap_or("turn");
 let id=Uuid::new_v4().to_string();db.execute("INSERT OR IGNORE INTO cowrite_discussion_notes(id,project_id,turn_id,chapter_id,scope,content,evidence,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![id,project,turn,scope["chapter"]["id"].as_str().unwrap_or(""),requirement,content,evidence,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;reply["discussionNoteId"]=json!(id);Ok(())
}

pub(super) fn update(db:&mut Connection,project:&str,id:&str,content:&str,scope:&str,status:&str,revision:i64)->Result<(),String>{
 if content.trim().is_empty()||content.chars().count()>3000||!matches!(scope,"turn"|"chapter"|"book")||!matches!(status,"active"|"withdrawn"){return Err("请填写简短的讨论记要，并选择有效范围".into());}
 let tx=db.transaction().map_err(|e|e.to_string())?;let old=notes(&tx,project)?.into_iter().find(|n|n["id"]==id).ok_or("这条记要不属于当前故事")?;
 if old["revision"]!=revision{return Err("这条记要已更新，请重新打开，原内容未覆盖".into());}
 if scope=="chapter"&&old["chapterId"].as_str().unwrap_or("").is_empty(){return Err("这条讨论不属于某一章，不能设为本章要求".into());}
 let mut edits=old["edits"].as_array().cloned().unwrap_or_default();let mut snapshot=old.clone();snapshot.as_object_mut().unwrap().remove("edits");edits.push(snapshot);
 tx.execute("UPDATE cowrite_discussion_notes SET content=?3,scope=?4,status=?5,revision=revision+1,edits_json=?6,updated_at=?7 WHERE id=?1 AND project_id=?2",params![id,project,content.trim(),scope,status,json!(edits).to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
 tx.execute("UPDATE cowrite_state SET revision=revision+1 WHERE project_id=?1",[project]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())
}

pub(super) fn active_notes(db:&Connection,project:&str,chapter:&str)->Result<Vec<Value>,String>{Ok(notes(db,project)?.into_iter().filter(|n|n["status"]=="active"&&(n["scope"]=="book"||n["scope"]=="chapter"&&!chapter.is_empty()&&n["chapterId"]==chapter)).collect())}

#[tauri::command]pub fn load_cowrite_history(app:AppHandle,project_id:String,chapter_id:Option<String>,query:String,before:Option<i64>)->Result<Value,String>{let db=database(&app)?;page(&db,&project_id,chapter_id.as_deref(),&query,before)}
#[tauri::command]pub fn update_cowrite_note(app:AppHandle,project_id:String,id:String,content:String,scope:String,status:String,revision:i64)->Result<(),String>{let mut db=database(&app)?;update(&mut db,&project_id,&id,&content,&scope,&status,revision)}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn old_chapter_history_has_pages_and_project_safe_search(){let mut db=super::super::tests::test_db();ensure_state(&db,"p").unwrap();for i in 0..100{let c=if i<40{"first"}else{"second"};begin_turn(&mut db,"p",&format!("r{i}"),&format!("原话{i}"),0,"","",&json!({"chapter":{"id":c}})).unwrap();}
  let first=page(&db,"p",Some("first"),"",None).unwrap();assert_eq!(first["turns"].as_array().unwrap().len(),30);let older=page(&db,"p",Some("first"),"",first["nextCursor"].as_i64()).unwrap();assert_eq!(older["turns"].as_array().unwrap().len(),10);assert_eq!(older["turns"][0]["input"],"原话0");assert!(page(&db,"q",None,"原话",None).unwrap()["turns"].as_array().unwrap().is_empty());assert_eq!(page(&db,"p",None,"原话0",None).unwrap()["turns"].as_array().unwrap().len(),1);
 }
 #[test]fn local_notes_do_not_become_global_and_corrections_keep_history(){let mut db=super::super::tests::test_db();ensure_state(&db,"p").unwrap();assert_eq!(requirement("这一段紧凑一点",true,None).unwrap(),"turn");assert_eq!(requirement("全书少用比喻",true,None).unwrap(),"book");
  let mut reply=json!({"discussionSummary":{"content":"紧凑一点","evidence":"紧凑一点"}});extract(&db,"p","t","这一段紧凑一点",&json!({"chapter":{"id":"c"},"requirementScope":"turn"}),&mut reply).unwrap();assert!(active_notes(&db,"p","c").unwrap().is_empty());let id=reply["discussionNoteId"].as_str().unwrap();update(&mut db,"p",id,"本章紧凑一点","chapter","active",1).unwrap();assert_eq!(active_notes(&db,"p","c").unwrap().len(),1);assert!(active_notes(&db,"p","other").unwrap().is_empty());assert!(update(&mut db,"p",id,"过期覆盖","book","active",1).is_err());update(&mut db,"p",id,"本章紧凑一点","chapter","withdrawn",2).unwrap();assert!(active_notes(&db,"p","c").unwrap().is_empty());assert_eq!(notes(&db,"p").unwrap()[0]["edits"].as_array().unwrap().len(),2);assert!(memory::formal(&db,"p").unwrap().is_empty());
 }
 #[test]fn summaries_need_actual_author_evidence(){let db=super::super::tests::test_db();let mut r=json!({"discussionSummary":{"content":"主角是神","evidence":"主角是神"}});extract(&db,"p","t","主角拿起灯",&json!({}),&mut r).unwrap();assert!(notes(&db,"p").unwrap().is_empty());}
 #[test]fn book_discussion_has_separate_history_without_creating_prose(){let mut db=super::super::tests::test_db();ensure_state(&db,"p").unwrap();begin_turn(&mut db,"p","book","全书少用比喻",0,"","",&json!({"mode":"talk","discussionArea":"book","chapter":null,"requirementScope":"book"})).unwrap();complete_turn(&mut db,"p","book",0,"",json!({"action":"talk","reply":"只讨论","discussionSummary":{"content":"全书少用比喻","evidence":"全书少用比喻"}})).unwrap();assert_eq!(page(&db,"p",Some("__book__"),"",None).unwrap()["turns"].as_array().unwrap().len(),1);assert!(page(&db,"p",Some(""),"",None).unwrap()["turns"].as_array().unwrap().is_empty());assert_eq!(active_notes(&db,"p","any-chapter").unwrap().len(),1);assert_eq!(db.query_row("SELECT COUNT(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),0);}
}
