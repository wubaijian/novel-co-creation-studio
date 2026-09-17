use super::*;
use rusqlite::OptionalExtension;

pub fn init(db: &Connection) -> Result<(), String> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS character_names(character_id TEXT PRIMARY KEY,project_id TEXT NOT NULL,previous_name TEXT NOT NULL,name TEXT NOT NULL,status TEXT NOT NULL,updated_at TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS character_name_runs(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,args_json TEXT NOT NULL,snapshot_json TEXT NOT NULL,result_json TEXT NOT NULL DEFAULT 'null',status TEXT NOT NULL,error TEXT NOT NULL DEFAULT '',updated_at TEXT NOT NULL);").map_err(|e|e.to_string())
}

fn placeholder(name: &str) -> bool {
    matches!(name.trim(), "主角"|"男主"|"女主"|"男主角"|"女主角"|"主人公"|"反派"|"配角"|"未命名人物"|"未命名"|"人物A"|"人物B"|"人物甲"|"人物乙")
}

// Keep the stable profile ID and original appellation; old discussions stay attached.
pub(crate) fn aliases(db:&Connection,project:&str,id:&str)->Vec<String>{
    db.query_row("SELECT previous_name FROM character_names WHERE project_id=?1 AND character_id=?2 AND status='confirmed'",params![project,id],|r|r.get::<_,String>(0)).ok().into_iter().collect()
}
pub(crate) fn alias_exists(db:&Connection,project:&str,name:&str)->bool{
    db.query_row("SELECT EXISTS(SELECT 1 FROM character_names n JOIN character_profiles p ON p.id=n.character_id AND p.project_id=n.project_id WHERE n.project_id=?1 AND n.previous_name=?2 AND n.status='confirmed' AND p.status='active')",params![project,name],|r|r.get(0)).unwrap_or(false)
}

pub(super) fn list(db:&Connection,project:&str)->Result<Vec<Value>,String>{
    let mut stmt=db.prepare("SELECT p.id,p.name,p.role,p.updated_at,COALESCE(n.status,''),COALESCE(n.previous_name,'') FROM character_profiles p LEFT JOIN character_names n ON n.character_id=p.id AND n.project_id=p.project_id WHERE p.project_id=?1 AND p.status='active' ORDER BY CASE p.role WHEN 'protagonist' THEN 0 WHEN 'opponent' THEN 1 ELSE 2 END,p.created_at").map_err(|e|e.to_string())?;
    let rows=stmt.query_map([project],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,String>(5)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    Ok(rows.into_iter().map(|(id,name,role,updated,status,previous)|{
        let status=if status.is_empty(){if placeholder(&name){"unnamed"}else{"existing"}}else{&status};
        json!({"id":id,"name":name,"role":role,"updatedAt":updated,"status":status,"previousName":previous})
    }).collect())
}

pub(super) fn needs_review(rows:&[Value])->bool{rows.iter().any(|p|p["status"]=="unnamed")}

fn choose(db:&mut Connection,project:&str,id:&str,name:&str,defer:bool,expected:i64,expected_name:&str)->Result<(),String>{
    ensure_state(db,project)?;
    let name=name.trim();
    if !defer&&(name.is_empty()||name.chars().count()>40||name.chars().any(char::is_control)){return Err("名字或称呼请填写1至40个字，不要包含换行".into());}
    let tx=db.transaction().map_err(|e|e.to_string())?;
    let current=list(&tx,project)?.into_iter().find(|p|p["id"]==id).ok_or("人物不属于当前故事，或已停用")?;
    let old=current["name"].as_str().unwrap();
    if current["status"]=="confirmed" {
        if !defer&&old==name{return Ok(());}
        return Err("这个人物已经确认姓名；不能用首次取名覆盖。请先讨论改名的影响。".into());
    }
    let revision:i64=tx.query_row("SELECT revision FROM cowrite_state WHERE project_id=?1",[project],|r|r.get(0)).map_err(|e|e.to_string())?;
    if revision!=expected||old!=expected_name{return Err("人物或资料已变化，请重新载入后核对名字".into());}
    let target=if defer{old}else{name};
    let collision:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM character_profiles WHERE project_id=?1 AND name=?2 AND id<>?3 UNION ALL SELECT 1 FROM character_names WHERE project_id=?1 AND previous_name=?2 AND character_id<>?3 AND status='confirmed')",params![project,target,id],|r|r.get(0)).map_err(|e|e.to_string())?;
    if collision{return Err("本书另一个人物已使用这个名字或旧称呼，请换一个，避免混淆".into());}
    let now=chrono::Utc::now().to_rfc3339();
    tx.execute("INSERT INTO character_names VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(character_id) DO UPDATE SET name=excluded.name,status=excluded.status,updated_at=excluded.updated_at",params![id,project,old,target,if defer{"deferred"}else{"confirmed"},now]).map_err(|e|e.to_string())?;
    if !defer{
        tx.execute("UPDATE character_profiles SET name=?3,updated_at=?4 WHERE id=?1 AND project_id=?2",params![id,project,target,now]).map_err(|e|e.to_string())?;
        let content=if old==target{format!("作者确认这个人物今后使用称呼“{target}”，不另起姓名。人物档案ID：{id}。")}else{format!("作者确认原称“{old}”的这个人物姓名为“{target}”。旧讨论和设定中的“{old}”仍指同一个人物，不是新增人物；以后创作统一使用确认姓名，旧正文暂不改动。人物档案ID：{id}。")};
        tx.execute("INSERT INTO memory_items(id,project_id,category,title,content,status,source_text,reason,created_at,updated_at) VALUES(?1,?2,'character',?3,?4,'confirmed',?5,'作者在人物取名面板明确确认',?6,?6)",params![Uuid::new_v4().to_string(),project,format!("{target}｜姓名与原称呼"),content,format!("确认“{old}”使用姓名或称呼：{target}"),now]).map_err(|e|e.to_string())?;
    }
    tx.execute("UPDATE cowrite_state SET revision=revision+1,updated_at=?2 WHERE project_id=?1",params![project,now]).map_err(|e|e.to_string())?;
    tx.commit().map_err(|e|e.to_string())
}

#[tauri::command]
pub fn load_character_naming(app:AppHandle,project_id:String)->Result<Value,String>{
    let db=database(&app)?;ensure_state(&db,&project_id)?;ensure_character_profiles(&db,&project_id)?;
    let revision:i64=db.query_row("SELECT revision FROM cowrite_state WHERE project_id=?1",[&project_id],|r|r.get(0)).map_err(|e|e.to_string())?;
    let provider=selected_task_provider(&app,&db,"drafting")?;
    Ok(json!({"characters":list(&db,&project_id)?,"revision":revision,"provider":provider.map(|p|json!({"id":p.id,"label":p.label,"model":p.model}))}))
}
#[tauri::command]
pub fn confirm_character_name(app:AppHandle,project_id:String,character_id:String,name:String,defer:bool,expected_revision:i64,expected_name:String)->Result<(),String>{
    let _guard=RequestGuard::acquire(&project_id)?;
    let mut db=database(&app)?;choose(&mut db,&project_id,&character_id,&name,defer,expected_revision,&expected_name)
}

#[derive(Deserialize,Serialize,Clone)]
#[serde(rename_all="camelCase")]
pub struct NameRequest{request_id:String,character_id:String,preferences:String,previous:Vec<Value>,provider_id:String}

fn candidates(value:&Value)->Result<Value,String>{
    let rows=value["candidates"].as_array().ok_or("模型没有返回名字候选，可以重试；人物未改动")?;
    if rows.is_empty()||rows.len()>5{return Err("请让模型返回1至5个候选名字".into());}
    let mut seen=Vec::new();
    for row in rows{
        let name=row["name"].as_str().unwrap_or("").trim();let reason=row["reason"].as_str().unwrap_or("").trim();
        if name.is_empty()||name.chars().count()>40||name.chars().any(char::is_control)||reason.is_empty()||reason.chars().count()>600||seen.contains(&name){return Err("候选名字格式不完整或有重复，可以重试；不会自动采用".into());}seen.push(name);
    }
    Ok(json!(rows.iter().map(|r|json!({"name":r["name"].as_str().unwrap().trim(),"reason":r["reason"].as_str().unwrap().trim()})).collect::<Vec<_>>()))
}

#[tauri::command]
pub async fn suggest_character_names(app:AppHandle,project_id:String,request:NameRequest)->Result<Value,String>{
    if Uuid::parse_str(&request.request_id).is_err()||request.preferences.chars().count()>4000||request.previous.len()>5||serde_json::to_string(&request.previous).unwrap_or_default().chars().count()>5000{return Err("取名要求过长或请求编号无效".into());}
    let _guard=RequestGuard::acquire(&project_id)?;
    let (snapshot,provider)={
        let db=database(&app)?;ensure_state(&db,&project_id)?;
        let args=serde_json::to_string(&request).map_err(|e|e.to_string())?;
        let prior:Option<(String,String,String,String)>=db.query_row("SELECT args_json,snapshot_json,status,result_json FROM character_name_runs WHERE id=?1 AND project_id=?2",params![request.request_id,project_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(|e|e.to_string())?;
        if let Some((old,_,status,result))=&prior{if old!=&args{return Err("重试要求已改变，请重新推荐".into());}if status=="completed"{return serde_json::from_str(result).map_err(|e|e.to_string());}}
        let provider=selected_task_provider(&app,&db,"drafting")?.ok_or("请先配置写作模型；自己填写或暂用称呼不需要API")?;
        if provider.id!=request.provider_id{return Err("模型设置已变化，请重新载入后推荐".into());}
        let p=json!({"id":provider.id,"model":provider.model,"baseUrl":provider.base_url,"protocol":provider.protocol});
        let snapshot=if let Some((_,raw,_,_))=prior{
            let s:Value=serde_json::from_str(&raw).map_err(|_|"无法读取上次取名材料")?;
            if s["provider"]!=p{return Err("模型配置已变化，请发起新一轮推荐".into());}s
        }else{
            let profiles=list(&db,&project_id)?;
            let person=profiles.iter().find(|c|c["id"]==request.character_id).ok_or("请先选择本书人物")?;
            if person["status"]=="confirmed"{return Err("这个人物已确认姓名，不再自动推荐替换名".into());}
            let sources:Vec<_>=context::catalogue(&db,&project_id)?.into_iter().filter(|s|s["authority"]=="confirmed"&&!matches!(s["kind"].as_str(),Some("voice"|"voice_sample"|"reference"))).collect();
            let seed:String=db.query_row("SELECT initial_idea FROM projects WHERE id=?1",[&project_id],|r|r.get(0)).map_err(|e|e.to_string())?;
            json!({"provider":p,"context":{"person":person,"characters":profiles,"storySeed":seed,"confirmedSources":sources,"preferences":request.preferences,"previousCandidates":request.previous}})
        };
        if snapshot.to_string().chars().count()>80000{return Err("取名材料超过8万字，请先精简设定或自己填写名字；未截断后发送".into());}
        let changed=db.execute("INSERT INTO character_name_runs(id,project_id,args_json,snapshot_json,status,updated_at) VALUES(?1,?2,?3,?4,'running',?5) ON CONFLICT(id) DO UPDATE SET status='running',error='' WHERE character_name_runs.project_id=excluded.project_id AND character_name_runs.args_json=excluded.args_json",params![request.request_id,project_id,args,snapshot.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
        if changed!=1{return Err("取名请求编号已使用，请重新推荐".into());}(snapshot,provider)
    };
    let result=async{
        let key=credential(&provider.id)?.get_password().map_err(|_|"无法读取模型密钥，请检查模型设置")?;
        candidates(&call_json_provider(&provider,&key,include_str!("naming_prompt.txt"),&snapshot["context"]).await?)
    }.await;
    let db=database(&app)?;
    match &result{
        Ok(rows)=>{db.execute("UPDATE character_name_runs SET result_json=?3,status='completed',error='',updated_at=?4 WHERE id=?1 AND project_id=?2",params![request.request_id,project_id,rows.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;},
        Err(error)=>{db.execute("UPDATE character_name_runs SET status='failed',error=?3 WHERE id=?1 AND project_id=?2",params![request.request_id,project_id,error]).map_err(|e|e.to_string())?;}
    }result
}

#[cfg(test)]
mod tests{
    use super::*;
    fn db()->Connection{let db=super::super::tests::test_db();db.execute_batch("CREATE TABLE character_profiles(id TEXT PRIMARY KEY,project_id TEXT,name TEXT,role TEXT,status TEXT,created_at TEXT,updated_at TEXT);CREATE UNIQUE INDEX names ON character_profiles(project_id,name);INSERT INTO character_profiles VALUES('hero','p','主角','protagonist','active','now','now');").unwrap();ensure_state(&db,"p").unwrap();db}
    #[test]fn confirmation_keeps_identity_and_old_memory(){let mut db=db();db.execute("INSERT INTO memory_items VALUES('old','p','character','主角｜信念','主角坚信正义','confirmed','','','now','now')",[]).unwrap();choose(&mut db,"p","hero","林舟",false,0,"主角").unwrap();ensure_character_profiles(&db,"p").unwrap();assert_eq!(list(&db,"p").unwrap().len(),1);assert!(alias_exists(&db,"p","主角"));assert_eq!(aliases(&db,"p","hero"),vec!["主角"]);assert_eq!(list(&db,"p").unwrap()[0]["name"],"林舟");assert_eq!(db.query_row("SELECT content FROM memory_items WHERE id='old'",[],|r|r.get::<_,String>(0)).unwrap(),"主角坚信正义");assert_eq!(db.query_row("SELECT count(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),0);choose(&mut db,"p","hero","林舟",false,0,"主角").unwrap();assert_eq!(db.query_row("SELECT count(*) FROM memory_items",[],|r|r.get::<_,i64>(0)).unwrap(),2);assert!(choose(&mut db,"p","hero","别名",false,1,"林舟").is_err());}
    #[test]fn defer_is_not_canon_and_can_name_later(){let mut db=db();assert!(needs_review(&list(&db,"p").unwrap()));choose(&mut db,"p","hero","",true,0,"主角").unwrap();assert!(!needs_review(&list(&db,"p").unwrap()));assert_eq!(db.query_row("SELECT count(*) FROM memory_items",[],|r|r.get::<_,i64>(0)).unwrap(),0);choose(&mut db,"p","hero","林舟",false,1,"主角").unwrap();assert_eq!(list(&db,"p").unwrap()[0]["status"],"confirmed");}
    #[test]fn invalid_stale_foreign_duplicate_names_do_not_write(){let mut db=db();db.execute("INSERT INTO character_profiles VALUES('other','p','叶青','supporting','active','now','now')",[]).unwrap();for (project,id,name,rev,old) in [("p","hero","",0,"主角"),("p","hero","甲\n乙",0,"主角"),("p","hero","林舟",8,"主角"),("p","hero","林舟",0,"错误称呼"),("p","hero","叶青",0,"主角"),("p","foreign","林舟",0,"主角"),("foreign","hero","林舟",0,"主角")]{assert!(choose(&mut db,project,id,name,false,rev,old).is_err());}assert_eq!(list(&db,"p").unwrap()[0]["name"],"主角");assert_eq!(db.query_row("SELECT count(*) FROM character_names",[],|r|r.get::<_,i64>(0)).unwrap(),0);}
    #[test]fn name_candidates_are_proposals_only(){assert!(candidates(&json!({"candidates":[{"name":"甲","reason":"简短"},{"name":"甲","reason":"重复"}]})).is_err());assert!(candidates(&json!({"candidates":[{"name":"甲"}]})).is_err());assert_eq!(candidates(&json!({"candidates":[{"name":" 林舟 ","reason":" 简单 "}]})).unwrap(),json!([{"name":"林舟","reason":"简单"}]));assert!(!placeholder("光明之神"));}
}
