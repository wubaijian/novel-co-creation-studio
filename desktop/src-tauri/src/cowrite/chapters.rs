use super::*;

pub fn init(db:&Connection)->Result<(),String>{
    db.execute_batch("CREATE TABLE IF NOT EXISTS cowrite_chapters(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,number INTEGER NOT NULL,title TEXT NOT NULL DEFAULT '',current_id TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,UNIQUE(project_id,number));
        CREATE TABLE IF NOT EXISTS cowrite_chapter_drafts(artifact_id TEXT PRIMARY KEY,chapter_id TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS cowrite_chapter_focus(project_id TEXT PRIMARY KEY,chapter_id TEXT NOT NULL DEFAULT '');
        CREATE TABLE IF NOT EXISTS cowrite_chapter_usage(chapter_id TEXT PRIMARY KEY,artifact_id TEXT NOT NULL DEFAULT '');").map_err(|e|e.to_string())
}

pub fn list(db:&Connection,project:&str)->Result<Vec<Value>,String>{
    let mut stmt=db.prepare("SELECT id,number,title,current_id FROM cowrite_chapters WHERE project_id=?1 ORDER BY number").map_err(|e|e.to_string())?;
    let rows=stmt.query_map([project],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    rows.into_iter().map(|(id,number,title,current)|{
        let mut stmt=db.prepare("SELECT a.id FROM cowrite_chapter_drafts d JOIN artifacts a ON a.id=d.artifact_id WHERE d.chapter_id=?1 AND a.project_id=?2 AND a.status NOT IN ('trashed','rejected','deprecated') ORDER BY a.created_at DESC,a.rowid DESC").map_err(|e|e.to_string())?;
        let ids=stmt.query_map(params![id,project],|r|r.get::<_,String>(0)).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
        // An alternate arriving after the author moved on is not silently chosen.
        let current=if ids.contains(&current){current}else{String::new()};
        let used:String=db.query_row("SELECT artifact_id FROM cowrite_chapter_usage WHERE chapter_id=?1",[&id],|r|r.get(0)).unwrap_or_default();
        let used=if ids.contains(&used){used}else{String::new()};
        Ok(json!({"id":id,"number":number,"title":title,"currentId":current,"usedId":used,"draftIds":ids}))
    }).collect()
}

pub fn active(db:&Connection,project:&str)->Result<Option<Value>,String>{
    let id:String=db.query_row("SELECT chapter_id FROM cowrite_chapter_focus WHERE project_id=?1",[project],|r|r.get(0)).unwrap_or_default();
    Ok(list(db,project)?.into_iter().find(|c|c["id"]==id))
}

fn focus(db:&Connection,project:&str,id:&str)->Result<(),String>{
    db.execute("INSERT INTO cowrite_chapter_focus(project_id,chapter_id) VALUES(?1,?2) ON CONFLICT(project_id) DO UPDATE SET chapter_id=excluded.chapter_id",params![project,id]).map_err(|e|e.to_string())?;Ok(())
}

pub fn select_version(db:&Connection,project:&str,id:&str)->Result<(),String>{
    let chapter:String=db.query_row("SELECT c.id FROM cowrite_chapters c JOIN cowrite_chapter_drafts d ON d.chapter_id=c.id WHERE c.project_id=?1 AND d.artifact_id=?2",params![project,id],|r|r.get(0)).unwrap_or_default();
    focus(db,project,&chapter)?;
    if !chapter.is_empty(){db.execute("UPDATE cowrite_chapters SET current_id=?2 WHERE id=?1",params![chapter,id]).map_err(|e|e.to_string())?;}
    Ok(())
}

pub fn use_version(db:&Connection,project:&str,id:&str,previous:&str)->Result<(),String>{
    let chapter:String=db.query_row("SELECT c.id FROM cowrite_chapters c JOIN cowrite_chapter_drafts d ON d.chapter_id=c.id WHERE c.project_id=?1 AND d.artifact_id=?2",params![project,id],|r|r.get(0)).unwrap_or_default();
    if !chapter.is_empty(){db.execute("INSERT INTO cowrite_chapter_usage(chapter_id,artifact_id) VALUES(?1,?2) ON CONFLICT(chapter_id) DO UPDATE SET artifact_id=excluded.artifact_id",params![chapter,previous]).map_err(|e|e.to_string())?;}
    Ok(())
}

// Opening a chapter never generates prose or finalizes the preceding chapter.
// The stable (project,number) key also makes repeat clicks reopen the same chapter.
pub(super) fn open(db:&mut Connection,project:&str,action:&str,id:&str,expected:i64)->Result<Value,String>{
    ensure_state(db,project)?;
    let tx=db.transaction().map_err(|e|e.to_string())?;
    let revision:i64=tx.query_row("SELECT revision FROM cowrite_state WHERE project_id=?1",[project],|r|r.get(0)).map_err(|e|e.to_string())?;
    if revision!=expected{return Err("当前工作位置已变化，请重新载入后再操作".into());}
    let all=list(&tx,project)?;
    let number=match action {
        "first"=>1,
        "select"=>all.iter().find(|c|c["id"]==id).and_then(|c|c["number"].as_i64()).ok_or("找不到当前故事中的这一章")?,
        "next"=>{let previous=all.iter().find(|c|c["id"]==id).ok_or("请先选择要接着写的章节")?;
            if previous["usedId"].as_str().unwrap_or("").is_empty(){return Err("请先采用这一章的一份工作稿，作为下一章的前文；不需要定稿".into());}
            previous["number"].as_i64().unwrap()+1},
        _=>return Err("未知章节操作".into())
    };
    let target=if let Some(chapter)=all.iter().find(|c|c["number"]==number){chapter.clone()}else{
        let new_id=Uuid::new_v4().to_string();
        tx.execute("INSERT INTO cowrite_chapters(id,project_id,number,created_at) VALUES(?1,?2,?3,?4)",params![new_id,project,number,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
        json!({"id":new_id,"number":number,"title":"","currentId":"","draftIds":[]})
    };
    focus(&tx,project,target["id"].as_str().unwrap())?;
    tx.execute("UPDATE cowrite_state SET current_id=?2,revision=revision+1,updated_at=?3 WHERE project_id=?1",params![project,target["currentId"].as_str().unwrap(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
    tx.commit().map_err(|e|e.to_string())?;Ok(target)
}

pub fn context(db:&Connection,project:&str)->Result<Value,String>{
    let Some(chapter)=active(db,project)? else{return Ok(Value::Null);};
    let number=chapter["number"].as_i64().unwrap();
    let mut preceding=Vec::new();
    for c in list(db,project)?.into_iter().filter(|c|c["number"].as_i64().unwrap()<number){
        let id=c["usedId"].as_str().unwrap_or("");
        if id.is_empty(){return Err(format!("第{}章尚未选择使用稿，请回到该章采用一稿作为前文；无需定稿",c["number"]));}
        let(title,content,status)=versions::read_draft(db,project,id)?;
        preceding.push(json!({"chapterId":c["id"],"number":c["number"],"artifactId":id,"title":title,"content":content,"status":status,"basis":"作者明确采用的使用稿，不代表已经定稿"}));
    }
    Ok(json!({"id":chapter["id"],"number":number,"title":chapter["title"],"precedingChapters":preceding}))
}

// Compare the adopted mapping as well as content. A different adopted version
// can replace the old one without deleting or modifying that old artifact.
pub(super) fn unchanged(db:&Connection,project:&str,frozen:&Value)->Result<bool,String>{
    let Some(before)=frozen["precedingChapters"].as_array() else{return Ok(true);};
    let all=list(db,project)?;
    let current:Vec<_>=all.iter().filter(|c|c["number"].as_i64().unwrap_or(0)<frozen["number"].as_i64().unwrap_or(0)).collect();
    if before.len()!=current.len(){return Ok(false);}
    for old in before {
        if !current.iter().any(|c|c["id"]==old["chapterId"]&&c["number"]==old["number"]&&c["usedId"]==old["artifactId"]){return Ok(false);}
        let Ok((_,content,status))=versions::read_draft(db,project,old["artifactId"].as_str().unwrap_or("")) else{return Ok(false);};
        if Some(content.as_str())!=old["content"].as_str()||Some(status.as_str())!=old["status"].as_str(){return Ok(false);}
    }
    Ok(true)
}

// Called inside complete_turn's transaction, using the frozen request target,
// never whichever chapter happens to be selected when a slow response arrives.
pub fn register(db:&Connection,project:&str,id:&str,scope:&Value,make_current:bool,title:&str)->Result<(),String>{
    let Some(chapter)=scope["chapter"]["id"].as_str().filter(|s|!s.is_empty()) else{return Ok(());};
    let valid:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM cowrite_chapters WHERE id=?1 AND project_id=?2)",params![chapter,project],|r|r.get(0)).map_err(|e|e.to_string())?;
    if !valid{return Err("本次生成所属章节已不存在，不能存到其他章节".into());}
    db.execute("INSERT INTO cowrite_chapter_drafts(artifact_id,chapter_id) VALUES(?1,?2)",params![id,chapter]).map_err(|e|e.to_string())?;
    if make_current{db.execute("UPDATE cowrite_chapters SET current_id=?2,title=CASE WHEN title='' THEN ?3 ELSE title END WHERE id=?1",params![chapter,id,title]).map_err(|e|e.to_string())?;}
    Ok(())
}

#[tauri::command]
pub fn open_cowrite_chapter(app:AppHandle,project_id:String,action:String,chapter_id:String,expected_revision:i64)->Result<Value,String>{
    let mut db=database(&app)?;open(&mut db,&project_id,&action,&chapter_id,expected_revision)
}
