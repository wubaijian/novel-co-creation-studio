use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use uuid::Uuid;
mod maintenance;
mod cowrite;
mod editor_safety;
mod preparation;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Project { id: String, title: String, initial_idea: String, stage: String, updated_at: String }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Decision { id: String, title: String, content: String, impact: String, status: String }

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct MemoryItem { id: String, project_id: String, category: String, title: String, content: String, status: String, source_text: String, reason: String, updated_at: String }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Message { id: String, role: String, content: String, payload_json: Option<String> }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StudioData { project: Project, messages: Vec<Message>, decisions: Vec<Decision>, memory_items: Vec<MemoryItem> }

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Provider { id: String, provider_id: String, name: String, label: String, protocol: String, base_url: String, model: String, configured: bool }

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Artifact { id: String, project_id: String, kind: String, title: String, content: String, status: String, metadata_json: String, updated_at: String }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TaskRoute { task: String, provider_id: String }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GuidancePreferences { deferred_focuses: Vec<String> }

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CharacterProfile { id: String, project_id: String, name: String, role: String, status: String, updated_at: String, aliases: Vec<String> }

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SettingDraft { id: String, session_id: String, project_id: String, section: String, category: String, title: String, content: String, status: String, source_text: String, reason: String, conflicts: Vec<Value>, updated_at: String }

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SettingCandidateData { id: String, question_id: String, batch_no: i64, title: String, content: String, impact: String, status: String, feedback: String }

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SettingQuestionData { id: String, semantic_key: String, question: String, original_question: String, reason: String, answer_hint: String, priority: String, status: String, author_answer: String, ai_understanding: String, guidance_level: i64, candidates: Vec<SettingCandidateData>, updated_at: String }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingAnswerInput { question_id: String, answer: String }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingSessionData { session_id: String, section: String, section_label: String, session_no: i64, status: String, round_count: i64, round_limit: i64, stop_reason: String, messages: Vec<Message>, questions: Vec<SettingQuestionData>, draft_items: Vec<SettingDraft>, memory_items: Vec<MemoryItem>, prose_records: Vec<Value>, last_turn: Option<Value> }

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct OutlineChange { id: String, title: String, content: String, change_kind: String, status: String, source_text: String, reason: String, conflict_text: String, updated_at: String }

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct OutlineSnapshot { id: String, title: String, content: String, created_at: String }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OutlineSessionData { session_id: String, artifact_id: String, session_no: i64, status: String, round_count: i64, round_limit: i64, stop_reason: String, messages: Vec<Message>, questions: Vec<SettingQuestionData>, changes: Vec<OutlineChange>, snapshots: Vec<OutlineSnapshot>, last_turn: Option<Value> }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreationEvent { id: String, event_type: String, title: String, summary: String, source_kind: String, source_id: String, status: String, metadata_json: String, created_at: String }

fn database(app: &AppHandle) -> Result<Connection, String> {
  let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
  std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
  let connection = Connection::open(dir.join("novel-studio.sqlite3")).map_err(|e| e.to_string())?;
  maintenance::init(&connection)?;
  cowrite::init(&connection)?;
  connection.execute_batch("PRAGMA foreign_keys=ON;
    CREATE TABLE IF NOT EXISTS projects(id TEXT PRIMARY KEY, title TEXT NOT NULL, initial_idea TEXT NOT NULL DEFAULT '', stage TEXT NOT NULL DEFAULT 'inspiration', created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS messages(id TEXT PRIMARY KEY, project_id TEXT NOT NULL, role TEXT NOT NULL, content TEXT NOT NULL, payload_json TEXT, created_at TEXT NOT NULL, FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
    CREATE TABLE IF NOT EXISTS decisions(id TEXT PRIMARY KEY, project_id TEXT NOT NULL, title TEXT NOT NULL, content TEXT NOT NULL, impact TEXT NOT NULL DEFAULT '', status TEXT NOT NULL, created_at TEXT NOT NULL, FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
    CREATE TABLE IF NOT EXISTS memory_items(id TEXT PRIMARY KEY, project_id TEXT NOT NULL, category TEXT NOT NULL DEFAULT 'story', title TEXT NOT NULL, content TEXT NOT NULL, status TEXT NOT NULL, source_text TEXT NOT NULL DEFAULT '', reason TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL, updated_at TEXT NOT NULL, FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
    CREATE INDEX IF NOT EXISTS memory_project_status_idx ON memory_items(project_id,status,updated_at);
    CREATE TABLE IF NOT EXISTS character_profiles(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,name TEXT NOT NULL,role TEXT NOT NULL DEFAULT 'character',status TEXT NOT NULL DEFAULT 'active',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
    CREATE UNIQUE INDEX IF NOT EXISTS character_profile_name_idx ON character_profiles(project_id,name);
    CREATE TABLE IF NOT EXISTS provider_settings(id TEXT PRIMARY KEY, name TEXT NOT NULL, protocol TEXT NOT NULL, base_url TEXT NOT NULL, model TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS model_profiles(id TEXT PRIMARY KEY, provider_id TEXT NOT NULL, name TEXT NOT NULL, label TEXT NOT NULL, protocol TEXT NOT NULL, base_url TEXT NOT NULL, model TEXT NOT NULL, has_key INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS artifacts(id TEXT PRIMARY KEY, project_id TEXT NOT NULL, kind TEXT NOT NULL, title TEXT NOT NULL, content TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'provisional', metadata_json TEXT NOT NULL DEFAULT '{}', created_at TEXT NOT NULL, updated_at TEXT NOT NULL, FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
    CREATE INDEX IF NOT EXISTS artifacts_project_kind_idx ON artifacts(project_id,kind,updated_at);
    CREATE TABLE IF NOT EXISTS setting_sessions(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,section TEXT NOT NULL,session_no INTEGER NOT NULL,status TEXT NOT NULL DEFAULT 'active',round_limit INTEGER NOT NULL,stop_reason TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
    CREATE UNIQUE INDEX IF NOT EXISTS setting_session_number_idx ON setting_sessions(project_id,section,session_no);
    CREATE TABLE IF NOT EXISTS setting_messages(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,role TEXT NOT NULL,content TEXT NOT NULL,payload_json TEXT,created_at TEXT NOT NULL,FOREIGN KEY(session_id) REFERENCES setting_sessions(id) ON DELETE CASCADE);
    CREATE INDEX IF NOT EXISTS setting_message_session_idx ON setting_messages(session_id,created_at);
    CREATE TABLE IF NOT EXISTS setting_drafts(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,project_id TEXT NOT NULL,section TEXT NOT NULL,category TEXT NOT NULL,title TEXT NOT NULL,content TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'provisional',source_text TEXT NOT NULL DEFAULT '',reason TEXT NOT NULL DEFAULT '',conflict_json TEXT NOT NULL DEFAULT '[]',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,FOREIGN KEY(session_id) REFERENCES setting_sessions(id) ON DELETE CASCADE,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
    CREATE INDEX IF NOT EXISTS setting_draft_session_idx ON setting_drafts(session_id,updated_at);
    CREATE TABLE IF NOT EXISTS setting_questions(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,project_id TEXT NOT NULL,section TEXT NOT NULL,semantic_key TEXT NOT NULL,question TEXT NOT NULL,original_question TEXT NOT NULL DEFAULT '',reason TEXT NOT NULL DEFAULT '',answer_hint TEXT NOT NULL DEFAULT '',priority TEXT NOT NULL DEFAULT 'medium',status TEXT NOT NULL DEFAULT 'open',author_answer TEXT NOT NULL DEFAULT '',ai_understanding TEXT NOT NULL DEFAULT '',guidance_level INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,updated_at TEXT NOT NULL,FOREIGN KEY(session_id) REFERENCES setting_sessions(id) ON DELETE CASCADE,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);
    CREATE UNIQUE INDEX IF NOT EXISTS setting_question_semantic_idx ON setting_questions(session_id,semantic_key);
    CREATE TABLE IF NOT EXISTS setting_candidates(id TEXT PRIMARY KEY,question_id TEXT NOT NULL,batch_no INTEGER NOT NULL,title TEXT NOT NULL,content TEXT NOT NULL,impact TEXT NOT NULL DEFAULT '',status TEXT NOT NULL DEFAULT 'active',feedback TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,FOREIGN KEY(question_id) REFERENCES setting_questions(id) ON DELETE CASCADE);
    CREATE INDEX IF NOT EXISTS setting_candidate_question_idx ON setting_candidates(question_id,batch_no,status);
    CREATE TABLE IF NOT EXISTS outline_sessions(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,artifact_id TEXT NOT NULL,session_no INTEGER NOT NULL,status TEXT NOT NULL DEFAULT 'active',round_limit INTEGER NOT NULL DEFAULT 8,stop_reason TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE,FOREIGN KEY(artifact_id) REFERENCES artifacts(id) ON DELETE CASCADE);
    CREATE UNIQUE INDEX IF NOT EXISTS outline_session_number_idx ON outline_sessions(artifact_id,session_no);
    CREATE TABLE IF NOT EXISTS outline_messages(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,role TEXT NOT NULL,content TEXT NOT NULL,payload_json TEXT,created_at TEXT NOT NULL,FOREIGN KEY(session_id) REFERENCES outline_sessions(id) ON DELETE CASCADE);
    CREATE INDEX IF NOT EXISTS outline_message_session_idx ON outline_messages(session_id,created_at);
    CREATE TABLE IF NOT EXISTS outline_questions(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,semantic_key TEXT NOT NULL,question TEXT NOT NULL,original_question TEXT NOT NULL DEFAULT '',reason TEXT NOT NULL DEFAULT '',answer_hint TEXT NOT NULL DEFAULT '',priority TEXT NOT NULL DEFAULT 'medium',status TEXT NOT NULL DEFAULT 'open',author_answer TEXT NOT NULL DEFAULT '',ai_understanding TEXT NOT NULL DEFAULT '',guidance_level INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,updated_at TEXT NOT NULL,FOREIGN KEY(session_id) REFERENCES outline_sessions(id) ON DELETE CASCADE);
    CREATE UNIQUE INDEX IF NOT EXISTS outline_question_semantic_idx ON outline_questions(session_id,semantic_key);
    CREATE TABLE IF NOT EXISTS outline_candidates(id TEXT PRIMARY KEY,question_id TEXT NOT NULL,batch_no INTEGER NOT NULL,title TEXT NOT NULL,content TEXT NOT NULL,impact TEXT NOT NULL DEFAULT '',status TEXT NOT NULL DEFAULT 'active',feedback TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,FOREIGN KEY(question_id) REFERENCES outline_questions(id) ON DELETE CASCADE);
    CREATE INDEX IF NOT EXISTS outline_candidate_question_idx ON outline_candidates(question_id,batch_no,status);
    CREATE TABLE IF NOT EXISTS outline_changes(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,title TEXT NOT NULL,content TEXT NOT NULL,change_kind TEXT NOT NULL DEFAULT 'add',status TEXT NOT NULL DEFAULT 'pending',source_text TEXT NOT NULL DEFAULT '',reason TEXT NOT NULL DEFAULT '',conflict_text TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,FOREIGN KEY(session_id) REFERENCES outline_sessions(id) ON DELETE CASCADE);
    CREATE INDEX IF NOT EXISTS outline_change_session_idx ON outline_changes(session_id,status,updated_at);
    CREATE TABLE IF NOT EXISTS outline_snapshots(id TEXT PRIMARY KEY,artifact_id TEXT NOT NULL,title TEXT NOT NULL,content TEXT NOT NULL,created_at TEXT NOT NULL,FOREIGN KEY(artifact_id) REFERENCES artifacts(id) ON DELETE CASCADE);
    CREATE INDEX IF NOT EXISTS outline_snapshot_artifact_idx ON outline_snapshots(artifact_id,created_at);
    CREATE TABLE IF NOT EXISTS task_routes(task TEXT PRIMARY KEY, provider_id TEXT NOT NULL DEFAULT '');").map_err(|e| e.to_string())?;
  connection.execute_batch("CREATE TABLE IF NOT EXISTS project_guidance_preferences(project_id TEXT PRIMARY KEY,deferred_json TEXT NOT NULL DEFAULT '[]',updated_at TEXT NOT NULL,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);").map_err(|e|e.to_string())?;
  connection.execute_batch("CREATE TABLE IF NOT EXISTS app_migrations(key TEXT PRIMARY KEY,applied_at TEXT NOT NULL);").map_err(|e|e.to_string())?;
  connection.execute_batch("CREATE TABLE IF NOT EXISTS creation_events(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,event_type TEXT NOT NULL,title TEXT NOT NULL,summary TEXT NOT NULL DEFAULT '',source_kind TEXT NOT NULL DEFAULT '',source_id TEXT NOT NULL DEFAULT '',status TEXT NOT NULL DEFAULT '',metadata_json TEXT NOT NULL DEFAULT '{}',dedupe_key TEXT NOT NULL UNIQUE,created_at TEXT NOT NULL,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);CREATE INDEX IF NOT EXISTS creation_event_project_idx ON creation_events(project_id,created_at);CREATE TABLE IF NOT EXISTS deviation_reviews(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,review_kind TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'pending',final_chapter_count INTEGER NOT NULL DEFAULT 0,result_json TEXT NOT NULL DEFAULT '{}',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE);").map_err(|e|e.to_string())?;
  let outline_context_migrated:i64=connection.query_row("SELECT COUNT(*) FROM app_migrations WHERE key='outline_candidates_context_v2'",[],|row|row.get(0)).unwrap_or(0);
  if outline_context_migrated==0{
    connection.execute("UPDATE outline_candidates SET status='rejected',feedback='旧版方向未读取完整设定，升级后已停用' WHERE status='active'",[]).map_err(|e|e.to_string())?;
    connection.execute("INSERT INTO app_migrations(key,applied_at) VALUES('outline_candidates_context_v2',?1)",[chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
  }
  let has_key_column = {
    let mut statement = connection.prepare("PRAGMA table_info(model_profiles)").map_err(|e| e.to_string())?;
    let columns = statement.query_map([], |row| row.get::<_, String>(1)).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    columns.iter().any(|name| name == "has_key")
  };
  if !has_key_column {
    connection.execute("ALTER TABLE model_profiles ADD COLUMN has_key INTEGER NOT NULL DEFAULT 0", []).map_err(|e| e.to_string())?;
    connection.execute("UPDATE model_profiles SET has_key=1 WHERE base_url<>'' AND model<>'' AND NOT (id='openai' AND base_url='https://api.openai.com/v1' AND model='gpt-5-mini')", []).map_err(|e| e.to_string())?;
  }
  let question_columns = {
    let mut statement = connection.prepare("PRAGMA table_info(setting_questions)").map_err(|e| e.to_string())?;
    let columns = statement.query_map([], |row| row.get::<_, String>(1)).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    columns
  };
  if !question_columns.iter().any(|name| name == "original_question") {
    connection.execute("ALTER TABLE setting_questions ADD COLUMN original_question TEXT NOT NULL DEFAULT ''", []).map_err(|e| e.to_string())?;
    connection.execute("UPDATE setting_questions SET original_question=question WHERE original_question=''", []).map_err(|e| e.to_string())?;
  }
  if !question_columns.iter().any(|name| name == "guidance_level") {
    connection.execute("ALTER TABLE setting_questions ADD COLUMN guidance_level INTEGER NOT NULL DEFAULT 0", []).map_err(|e| e.to_string())?;
  }
  connection.execute("UPDATE setting_sessions SET round_limit=8 WHERE round_limit<8 AND status IN ('active','review')", []).map_err(|e|e.to_string())?;
  connection.execute("INSERT OR IGNORE INTO memory_items(id,project_id,category,title,content,status,source_text,reason,created_at,updated_at) SELECT 'seed-' || id,id,'premise','故事种子',initial_idea,'provisional',initial_idea,'新建项目时记录的初始想法',created_at,updated_at FROM projects WHERE initial_idea<>''", []).map_err(|e| e.to_string())?;
  connection.execute("INSERT OR IGNORE INTO creation_events(id,project_id,event_type,title,summary,source_kind,source_id,status,metadata_json,dedupe_key,created_at) SELECT lower(hex(randomblob(16))),project_id,'setting_confirmed',title,content,'memory',id,status,'{}','memory:' || id || ':' || status,updated_at FROM memory_items WHERE status='confirmed'", []).map_err(|e|e.to_string())?;
  connection.execute("INSERT OR IGNORE INTO creation_events(id,project_id,event_type,title,summary,source_kind,source_id,status,metadata_json,dedupe_key,created_at) SELECT lower(hex(randomblob(16))),project_id,'setting_status_changed',title,content,'memory',id,status,'{\"category\":\"' || category || '\"}','memory:' || id || ':' || status,updated_at FROM memory_items WHERE status<>'confirmed'", []).map_err(|e|e.to_string())?;
  connection.execute("UPDATE creation_events SET metadata_json=COALESCE((SELECT '{\"category\":\"' || category || '\"}' FROM memory_items WHERE memory_items.id=creation_events.source_id),'{}') WHERE source_kind='memory' AND metadata_json='{}'", []).map_err(|e|e.to_string())?;
  connection.execute("INSERT OR IGNORE INTO creation_events(id,project_id,event_type,title,summary,source_kind,source_id,status,metadata_json,dedupe_key,created_at) SELECT lower(hex(randomblob(16))),project_id,CASE WHEN kind='chapter' AND status='final' THEN 'chapter_finalized' ELSE 'artifact_confirmed' END,title,substr(content,1,500),kind,id,status,metadata_json,'artifact:' || id || ':' || status,updated_at FROM artifacts WHERE status IN ('confirmed','final')", []).map_err(|e|e.to_string())?;
  seed_providers(&connection)?;
  repair_generic_questions(&connection)?;
  cowrite::brainstorm::init(&connection)?;
  Ok(connection)
}

fn record_creation_event(db:&Connection,project_id:&str,event_type:&str,title:&str,summary:&str,source_kind:&str,source_id:&str,status:&str,metadata_json:&str)->Result<(),String>{
  let now=chrono::Utc::now().to_rfc3339();
  db.execute("INSERT INTO creation_events(id,project_id,event_type,title,summary,source_kind,source_id,status,metadata_json,dedupe_key,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",params![Uuid::new_v4().to_string(),project_id,event_type,title,summary,source_kind,source_id,status,metadata_json,Uuid::new_v4().to_string(),now]).map_err(|e|e.to_string())?;
  Ok(())
}

fn seed_providers(db: &Connection) -> Result<(), String> {
  let defaults = [
    ("openai", "GPT", "responses", "https://api.openai.com/v1", "gpt-5-mini"),
    ("zhipu", "智谱", "chat", "", ""),
    ("qwen", "千问", "chat", "", ""),
    ("custom", "自定义兼容接口", "chat", "", ""),
  ];
  for provider in defaults { db.execute("INSERT OR IGNORE INTO provider_settings(id,name,protocol,base_url,model) VALUES(?1,?2,?3,?4,?5)", params![provider.0, provider.1, provider.2, provider.3, provider.4]).map_err(|e| e.to_string())?; }
  db.execute("INSERT OR IGNORE INTO model_profiles(id,provider_id,name,label,protocol,base_url,model,created_at) SELECT id,id,name,name,protocol,base_url,model,datetime('now') FROM provider_settings", []).map_err(|e| e.to_string())?;
  Ok(())
}

fn credential(id: &str) -> Result<keyring::Entry, String> {
  keyring::Entry::new("com.novel.cocreation", &format!("provider:{id}")).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_projects(app: AppHandle) -> Result<Vec<Project>, String> {
  let db = database(&app)?;
  let mut statement = db.prepare("SELECT id,title,initial_idea,stage,updated_at FROM projects ORDER BY updated_at DESC").map_err(|e| e.to_string())?;
  let rows = statement.query_map([], |row| Ok(Project { id: row.get(0)?, title: row.get(1)?, initial_idea: row.get(2)?, stage: row.get(3)?, updated_at: row.get(4)? })).map_err(|e| e.to_string())?;
  rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_project(app: AppHandle, title: String, initial_idea: String) -> Result<Project, String> {
  let db = database(&app)?; let now = chrono::Utc::now().to_rfc3339(); let id = Uuid::new_v4().to_string(); let clean_title = if title.trim().is_empty() { "未命名故事" } else { title.trim() };
  db.execute("INSERT INTO projects(id,title,initial_idea,stage,created_at,updated_at) VALUES(?1,?2,?3,'inspiration',?4,?4)", params![id, clean_title, initial_idea.trim(), now]).map_err(|e| e.to_string())?;
  let seed = json!({"title":"故事种子","content":initial_idea.trim(),"status":"provisional","category":"premise","sourceText":initial_idea.trim(),"reason":"新建项目时记录的初始想法"});
  persist_memory_op(&db, &id, &seed, initial_idea.trim())?;
  record_creation_event(&db,&id,"project_created",clean_title,initial_idea.trim(),"project",&id,"provisional","{}")?;
  Ok(Project { id, title: clean_title.into(), initial_idea: initial_idea.trim().into(), stage: "inspiration".into(), updated_at: now })
}

fn infer_character_subject(title:&str,content:&str)->String{
  let clean=title.trim();
  for separator in ['｜','|'] { if let Some((name,_))=clean.split_once(separator){let name=name.trim();if !name.is_empty()&&name.chars().count()<=18{return name.into();}} }
  if clean.starts_with("主角"){return "主角".into();}
  if let Some((name,_))=clean.split_once('的'){let name=name.trim();if !name.is_empty()&&name.chars().count()<=12{return name.into();}}
  for marker in ["核心欲望","最终选择","继承","未污染","人物档案","人物弧光","立场","目标","秘密","底线"] { if let Some(index)=clean.find(marker){let name=clean[..index].trim();if !name.is_empty()&&name.chars().count()<=12{return name.into();}} }
  if content.trim().starts_with("主角"){return "主角".into();}
  String::new()
}

fn ensure_character_profiles(db:&Connection,project_id:&str)->Result<(),String>{
  let mut statement=db.prepare("SELECT title,content FROM memory_items WHERE project_id=?1 AND category='character' AND status IN ('confirmed','provisional','unresolved')").map_err(|e|e.to_string())?;
  let rows=statement.query_map([project_id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  let now=chrono::Utc::now().to_rfc3339();
  for (title,content) in rows { let name=infer_character_subject(&title,&content); if name.is_empty()||cowrite::naming::alias_exists(db,project_id,&name){continue;} let role=if name=="主角"{"protagonist"}else{"character"}; db.execute("INSERT OR IGNORE INTO character_profiles(id,project_id,name,role,status,created_at,updated_at) VALUES(?1,?2,?3,?4,'active',?5,?5)",params![Uuid::new_v4().to_string(),project_id,name,role,&now]).map_err(|e|e.to_string())?; }
  Ok(())
}

#[tauri::command]
fn list_character_profiles(app:AppHandle,project_id:String)->Result<Vec<CharacterProfile>,String>{
  let db=database(&app)?; ensure_character_profiles(&db,&project_id)?;
  let mut statement=db.prepare("SELECT id,project_id,name,role,status,updated_at FROM character_profiles WHERE project_id=?1 AND status='active' ORDER BY CASE role WHEN 'protagonist' THEN 1 WHEN 'opponent' THEN 2 ELSE 3 END,updated_at").map_err(|e|e.to_string())?;
  let mut profiles=statement.query_map([&project_id],|row|Ok(CharacterProfile{id:row.get(0)?,project_id:row.get(1)?,name:row.get(2)?,role:row.get(3)?,status:row.get(4)?,updated_at:row.get(5)?,aliases:Vec::new()})).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  for profile in &mut profiles {profile.aliases=cowrite::naming::aliases(&db,&project_id,&profile.id);}
  Ok(profiles)
}

#[tauri::command]
fn create_character_profile(app:AppHandle,project_id:String,name:String,role:String)->Result<CharacterProfile,String>{
  let db=database(&app)?; let clean=name.trim(); if clean.is_empty(){return Err("请先填写人物名称或暂定称呼".into());}
  if cowrite::naming::alias_exists(&db,&project_id,clean){return Err("这是本书已有某个人物的旧称呼，请选择原人物，不要重复建档".into());}
  if let Ok(mut existing)=db.query_row("SELECT id,project_id,name,role,status,updated_at FROM character_profiles WHERE project_id=?1 AND name=?2",params![&project_id,clean],|row|Ok(CharacterProfile{id:row.get(0)?,project_id:row.get(1)?,name:row.get(2)?,role:row.get(3)?,status:row.get(4)?,updated_at:row.get(5)?,aliases:Vec::new()})){existing.aliases=cowrite::naming::aliases(&db,&project_id,&existing.id);return Ok(existing);}
  let id=Uuid::new_v4().to_string(); let now=chrono::Utc::now().to_rfc3339(); let clean_role=if matches!(role.as_str(),"protagonist"|"opponent"|"supporting"){role}else{"character".into()};
  db.execute("INSERT INTO character_profiles(id,project_id,name,role,status,created_at,updated_at) VALUES(?1,?2,?3,?4,'active',?5,?5)",params![&id,&project_id,clean,&clean_role,&now]).map_err(|e|e.to_string())?;
  Ok(CharacterProfile{id,project_id,name:clean.into(),role:clean_role,status:"active".into(),updated_at:now,aliases:Vec::new()})
}

#[tauri::command]
fn load_studio(app: AppHandle, project_id: String) -> Result<StudioData, String> {
  let db = database(&app)?;
  let project = db.query_row("SELECT id,title,initial_idea,stage,updated_at FROM projects WHERE id=?1", [&project_id], |row| Ok(Project { id: row.get(0)?, title: row.get(1)?, initial_idea: row.get(2)?, stage: row.get(3)?, updated_at: row.get(4)? })).map_err(|e| e.to_string())?;
  let mut message_statement = db.prepare("SELECT id,role,content,payload_json FROM messages WHERE project_id=?1 ORDER BY created_at").map_err(|e| e.to_string())?;
  let messages = message_statement.query_map([&project_id], |row| Ok(Message { id: row.get(0)?, role: row.get(1)?, content: row.get(2)?, payload_json: row.get(3)? })).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
  let mut decision_statement = db.prepare("SELECT id,title,content,impact,status FROM decisions WHERE project_id=?1 ORDER BY created_at").map_err(|e| e.to_string())?;
  let decisions = decision_statement.query_map([&project_id], |row| Ok(Decision { id: row.get(0)?, title: row.get(1)?, content: row.get(2)?, impact: row.get(3)?, status: row.get(4)? })).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
  let mut memory_statement = db.prepare("SELECT id,project_id,category,title,content,status,source_text,reason,updated_at FROM memory_items WHERE project_id=?1 ORDER BY updated_at DESC").map_err(|e| e.to_string())?;
  let memory_items = memory_statement.query_map([&project_id], |row| Ok(MemoryItem { id: row.get(0)?, project_id: row.get(1)?, category: row.get(2)?, title: row.get(3)?, content: row.get(4)?, status: row.get(5)?, source_text: row.get(6)?, reason: row.get(7)?, updated_at: row.get(8)? })).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
  Ok(StudioData { project, messages, decisions, memory_items })
}

#[tauri::command]
fn list_providers(app: AppHandle) -> Result<Vec<Provider>, String> {
  let db = database(&app)?;
  let mut statement = db.prepare("SELECT id,provider_id,name,label,protocol,base_url,model,has_key FROM model_profiles ORDER BY CASE provider_id WHEN 'openai' THEN 1 WHEN 'zhipu' THEN 2 WHEN 'qwen' THEN 3 ELSE 4 END, created_at").map_err(|e| e.to_string())?;
  let providers = statement.query_map([], |row| {
    let id: String = row.get(0)?; let base_url: String = row.get(5)?; let model: String = row.get(6)?; let has_key: i64 = row.get(7)?; let configured = !base_url.trim().is_empty() && !model.trim().is_empty() && has_key == 1;
    Ok(Provider { id, provider_id: row.get(1)?, name: row.get(2)?, label: row.get(3)?, protocol: row.get(4)?, base_url, model, configured })
  }).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
  Ok(providers)
}

#[tauri::command]
fn save_provider(app: AppHandle, mut provider: Provider, api_key: String) -> Result<Provider, String> {
  let db = database(&app)?; if provider.id.trim().is_empty() { provider.id = Uuid::new_v4().to_string(); }
  if provider.label.trim().is_empty() { provider.label = if provider.model.trim().is_empty() { provider.name.clone() } else { format!("{} · {}", provider.name, provider.model) }; }
  provider.base_url = provider.base_url.trim_end_matches('/').into();
  let mut has_key = db.query_row("SELECT has_key FROM model_profiles WHERE id=?1", [&provider.id], |row| row.get::<_, i64>(0)).unwrap_or(0);
  if !api_key.trim().is_empty() { credential(&provider.id)?.set_password(api_key.trim()).map_err(|e| e.to_string())?; has_key = 1; }
  db.execute("INSERT INTO model_profiles(id,provider_id,name,label,protocol,base_url,model,has_key,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(id) DO UPDATE SET provider_id=excluded.provider_id,name=excluded.name,label=excluded.label,protocol=excluded.protocol,base_url=excluded.base_url,model=excluded.model,has_key=excluded.has_key", params![provider.id, provider.provider_id, provider.name, provider.label, provider.protocol, provider.base_url, provider.model, has_key, chrono::Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
  provider.configured = !provider.base_url.trim().is_empty() && !provider.model.trim().is_empty() && has_key == 1;
  Ok(provider)
}

#[tauri::command]
fn list_artifacts(app: AppHandle, project_id: String, kind: Option<String>) -> Result<Vec<Artifact>, String> {
  let db = database(&app)?;
  let sql = if kind.is_some() { "SELECT id,project_id,kind,title,content,status,metadata_json,updated_at FROM artifacts WHERE project_id=?1 AND kind=?2 ORDER BY updated_at DESC" } else { "SELECT id,project_id,kind,title,content,status,metadata_json,updated_at FROM artifacts WHERE project_id=?1 ORDER BY updated_at DESC" };
  let mut statement = db.prepare(sql).map_err(|e| e.to_string())?;
  let map = |row: &rusqlite::Row| Ok(Artifact { id: row.get(0)?, project_id: row.get(1)?, kind: row.get(2)?, title: row.get(3)?, content: row.get(4)?, status: row.get(5)?, metadata_json: row.get(6)?, updated_at: row.get(7)? });
  let artifacts = if let Some(ref selected_kind) = kind { statement.query_map(params![project_id, selected_kind], map).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>() } else { statement.query_map([project_id], map).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>() };
  artifacts.map_err(|e| e.to_string())
}

#[tauri::command]
fn list_creation_events(app:AppHandle,project_id:String,limit:Option<i64>)->Result<Vec<CreationEvent>,String>{
  let db=database(&app)?;let cap=limit.unwrap_or(80).clamp(1,500);
  let mut statement=db.prepare("SELECT id,event_type,title,summary,source_kind,source_id,status,metadata_json,created_at FROM creation_events WHERE project_id=?1 ORDER BY created_at DESC LIMIT ?2").map_err(|e|e.to_string())?;
  let rows=statement.query_map(params![project_id,cap],|row|Ok(CreationEvent{id:row.get(0)?,event_type:row.get(1)?,title:row.get(2)?,summary:row.get(3)?,source_kind:row.get(4)?,source_id:row.get(5)?,status:row.get(6)?,metadata_json:row.get(7)?,created_at:row.get(8)?})).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  Ok(rows)
}

#[tauri::command]
fn get_writing_progress(app:AppHandle,project_id:String)->Result<Value,String>{
  maintenance::load_maintenance(app,project_id)
}

#[tauri::command]
fn save_artifact(app: AppHandle, artifact: Artifact) -> Result<Artifact, String> {
  let mut db = database(&app)?;
  let tx=db.transaction().map_err(|e|e.to_string())?;
  let saved=persist_artifact(&tx,artifact)?;
  tx.commit().map_err(|e|e.to_string())?;drop(db);if saved.kind=="chapter"{cowrite::prose::after_save(&app,&saved.project_id,&saved.id);}Ok(saved)
}

fn persist_artifact(db:&Connection, mut artifact:Artifact)->Result<Artifact,String>{
  let old=editor_safety::read(db,&artifact.project_id,&artifact.id)?;
  if let Some(ref previous)=old {
    if editor_safety::same(previous,&artifact){return Ok(previous.clone());}
    if artifact.kind=="chapter"&&(previous.content!=artifact.content||previous.title!=artifact.title){
      let mut metadata:Value=serde_json::from_str(&artifact.metadata_json).unwrap_or(json!({}));
      metadata["parentVersionId"]=json!(previous.id);
      if metadata.get("branchSourceId").is_some(){metadata["branchSourceId"]=json!(previous.id);}
      artifact.metadata_json=metadata.to_string();artifact.id.clear();artifact.status="revision".into();
    }
  }
  let now = chrono::Utc::now().to_rfc3339();
  let creating=artifact.id.trim().is_empty();
  if creating { artifact.id = Uuid::new_v4().to_string(); }
  let previous=db.query_row("SELECT status,metadata_json FROM artifacts WHERE id=?1 AND project_id=?2",params![&artifact.id,&artifact.project_id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?))).ok();
  let previous_status=previous.as_ref().map(|value|value.0.as_str());
  db.execute("INSERT INTO artifacts(id,project_id,kind,title,content,status,metadata_json,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?8) ON CONFLICT(id) DO UPDATE SET title=excluded.title,content=excluded.content,status=excluded.status,metadata_json=excluded.metadata_json,updated_at=excluded.updated_at", params![artifact.id, artifact.project_id, artifact.kind, artifact.title, artifact.content, artifact.status, artifact.metadata_json, now]).map_err(|e| e.to_string())?;
  artifact.updated_at = now;
  db.execute("UPDATE projects SET updated_at=?2 WHERE id=?1", params![artifact.project_id, artifact.updated_at]).map_err(|e| e.to_string())?;
  let short=artifact.content.chars().take(500).collect::<String>();
  if creating{record_creation_event(&db,&artifact.project_id,"artifact_created",&artifact.title,&short,&artifact.kind,&artifact.id,&artifact.status,&artifact.metadata_json)?;}
  if previous_status!=Some(artifact.status.as_str())&&matches!(artifact.status.as_str(),"confirmed"|"final"|"trashed"){
    let event_type=if artifact.kind=="chapter"&&artifact.status=="final"{"chapter_finalized"}else if artifact.status=="trashed"{"artifact_trashed"}else{"artifact_confirmed"};
    record_creation_event(&db,&artifact.project_id,event_type,&artifact.title,&short,&artifact.kind,&artifact.id,&artifact.status,&artifact.metadata_json)?;
  }
  if let Some((_,old_metadata))=previous.as_ref(){
    let old:Value=serde_json::from_str(old_metadata).unwrap_or_else(|_|json!({}));let new:Value=serde_json::from_str(&artifact.metadata_json).unwrap_or_else(|_|json!({}));
    if artifact.kind=="outline"&&new.get("nodeType").and_then(Value::as_str)==Some("storyline")&&old.get("lineBeats")!=new.get("lineBeats"){
      record_creation_event(&db,&artifact.project_id,"storyline_updated",&artifact.title,"故事线的出现、推进、转折、暂停或回收位置发生变化",&artifact.kind,&artifact.id,&artifact.status,&artifact.metadata_json)?;
    }
  }
  if artifact.kind=="chapter"&&creating {editor_safety::link_chapter(db,&artifact)?;}
  Ok(artifact)
}

#[tauri::command]
fn list_task_routes(app: AppHandle) -> Result<Vec<TaskRoute>, String> {
  let db = database(&app)?; let tasks = ["interview","setting","character","outline","continuity","drafting","voice","editing"];
  for task in tasks { db.execute("INSERT OR IGNORE INTO task_routes(task,provider_id) VALUES(?1,'')", [task]).map_err(|e| e.to_string())?; }
  let mut statement = db.prepare("SELECT task,provider_id FROM task_routes").map_err(|e| e.to_string())?;
  let routes = statement.query_map([], |row| Ok(TaskRoute { task: row.get(0)?, provider_id: row.get(1)? })).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
  Ok(routes)
}

#[tauri::command]
fn save_task_route(app: AppHandle, task: String, provider_id: String) -> Result<(), String> {
  let db = database(&app)?; db.execute("INSERT INTO task_routes(task,provider_id) VALUES(?1,?2) ON CONFLICT(task) DO UPDATE SET provider_id=excluded.provider_id", params![task, provider_id]).map_err(|e| e.to_string())?; Ok(())
}

fn character_profile_id(section:&str)->Option<&str>{section.strip_prefix("character_profile__").filter(|value|!value.is_empty())}

fn character_focus_name(db:&Connection,section:&str)->Option<String>{let id=character_profile_id(section)?;db.query_row("SELECT name FROM character_profiles WHERE id=?1 AND status='active'",[id],|row|row.get(0)).ok()}

fn setting_section_label(section: &str) -> Result<&'static str, String> {
  if character_profile_id(section).is_some(){return Ok("人物讨论");}
  match section {
    "premise" => Ok("一句话故事与类型承诺"),
    "world" => Ok("世界权力与资源"),
    "rules" => Ok("特殊能力规则"),
    "ending" => Ok("主题与结局方向"),
    "continuity" => Ok("伏笔与时间线"),
    "character_core" => Ok("核心人物"),
    "opposition" => Ok("对立力量"),
    "relationship" => Ok("核心关系"),
    "character_arc" => Ok("人物弧光"),
    _ => Err("未知的创作讨论分区".into()),
  }
}

fn setting_round_limit(_section: &str) -> i64 { 8 }

fn setting_default_category(section: &str) -> &'static str {
  if character_profile_id(section).is_some(){return "character";}
  match section { "premise" => "premise", "world" => "world", "rules" => "rules", "ending" => "theme", "continuity" => "continuity", "character_core" | "opposition" | "character_arc" => "character", "relationship" => "relationship", _ => "story" }
}

fn initial_setting_questions(section: &str) -> Vec<(&'static str,&'static str,&'static str,&'static str,&'static str)> {
  if section=="continuity"{return vec![("first_thread","你想先记住哪个线索，或理清哪两件事的先后？","先记下已有想法，不要求提前安排回收章节","可以只说一个物品、一句承诺或两件事；没想好后续也可以保留","high")];}
  if character_profile_id(section).is_some(){return vec![("character_focus","关于这个人物，你已经想到哪些内容？从你最确定或最感兴趣的一点开始说。","先读取这个人物已有档案，再只补问真正缺失的部分","可以说一个身份、目标、爽点、矛盾、关系或具体画面","high")];}
  match section {
    "premise"=>vec![("protagonist_goal","主角最想得到什么？","决定主线往哪里走","可以说一个具体结果，例如找到某人、证明某事或保护某样东西","high"),("core_obstacle","什么最能阻止主角？","决定故事最主要的冲突","可以是一个人、一套制度、主角自己的弱点或世界规则","high"),("reader_promise","你最希望读者一直获得什么感受？","决定故事需要持续兑现的体验","例如热血、悬疑、压迫感、轻松或悲剧感","medium")],
    "world"=>vec![("power_holder","谁掌握最重要的权力？","决定谁能够制定和执行规则","说出人物、组织或阶层即可","high"),("scarce_resource","这个世界最稀缺的东西是什么？","决定各方为什么争夺","可以是金钱、土地、知识、力量或生存机会","high"),("ordinary_impact","这种秩序怎样影响主角和普通人？","避免世界观只停留在说明书里","说一个生活中能直接感受到的后果即可","medium")],
    "rules"=>vec![("power_source","力量从哪里来？","确定力量体系的根基","例如天生、学习、契约、物品或某种外部存在","high"),("power_limit","这种力量绝对做不到什么？","防止力量解决一切问题","说出一个明确边界即可","high"),("power_cost","使用力量必须付出什么代价？","让能力带来真正的选择和风险","例如身体损伤、记忆、时间、关系或身份暴露","high")],
    "ending"=>vec![("external_outcome","故事结束时，主角的外部目标完成了吗？","确定结局发生了什么","可以回答完成、失败，或以意外方式实现","high"),("gain_and_loss","主角最后得到什么，又失去什么？","确定结局的代价和人物变化","各说一项最重要的得到与失去即可","high"),("final_feeling","你希望读者看完最后一章是什么感觉？","决定结局的表达方式","例如释然、震撼、悲伤、温暖或意犹未尽","medium")],
    "character_core"=>vec![("character_role","这次想先整理哪个人物？把你已经想到的都说出来就行。","先确定讨论对象，再根据已有内容只询问真正缺失的部分","可以只有身份、一个爽点、一幅画面，或者直接粘贴之前的想法","high")],
    "opposition"=>vec![("opponent_identity","这次想整理哪个对手或对立力量？把已经想到的都说出来就行。","先确定冲突由谁推动，再避免重复询问已有内容","可以是一个人、组织、制度或主角自身的问题","high")],
    "relationship"=>vec![("relationship_pair","这次想整理哪两个人之间的关系？把你已经想到的相处方式也一起说出来。","一次只处理一段核心关系，再根据已有内容补齐必要问题","写两个人的名字或身份即可；有关系片段也可以一起说","high")],
    "character_arc"=>vec![("arc_start","这次想看哪个人物可能发生怎样的变化？只说你目前的感觉就行。","先确定人物与变化方向，不提前要求规划完整过程","可以回答改变、坚持、付出代价后仍不改变，或者现在还没想好","high")],
    _=>vec![],
  }
}

fn seed_setting_questions(db:&Connection,session_id:&str,project_id:&str,section:&str,session_no:i64)->Result<(),String>{
  let count:i64=db.query_row("SELECT COUNT(*) FROM setting_questions WHERE session_id=?1",[session_id],|row|row.get(0)).map_err(|e|e.to_string())?;
  if count>0{return Ok(());} let now=chrono::Utc::now().to_rfc3339();
  let has_confirmed_memory={
    let mut statement=db.prepare("SELECT category FROM memory_items WHERE project_id=?1 AND status='confirmed'").map_err(|e|e.to_string())?;
    let categories=statement.query_map([project_id],|row|row.get::<_,String>(0)).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    categories.iter().any(|category|memory_matches_setting(section,category))
  };
  let questions=if session_no>1||(has_confirmed_memory&&!is_character_section(section)){vec![("supplement_change","这一部分已经有一些已确认设定。这次想新增或修改什么？","避免重复询问已经确定的内容，只处理本次变化","直接说新增内容，或者指出要修改的旧设定；没有也可以暂时跳过","high")]}else{initial_setting_questions(section)};
  for (key,question,reason,hint,priority) in questions{db.execute("INSERT OR IGNORE INTO setting_questions(id,session_id,project_id,section,semantic_key,question,original_question,reason,answer_hint,priority,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?6,?7,?8,?9,'open',?10,?10)",params![Uuid::new_v4().to_string(),session_id,project_id,section,key,question,reason,hint,priority,&now]).map_err(|e|e.to_string())?;}
  Ok(())
}

fn memory_matches_setting(section: &str, category: &str) -> bool {
  if character_profile_id(section).is_some(){return category=="character";}
  match section {
    "premise" => matches!(category, "premise" | "story" | "audience"),
    "world" => category == "world",
    "continuity" => matches!(category,"continuity"|"foreshadow"|"timeline"),
    "rules" => matches!(category, "rules" | "ability"),
    "ending" => matches!(category, "theme" | "ending" | "direction" | "tone"),
    "character_core" | "opposition" | "character_arc" => category == "character",
    "relationship" => category == "relationship",
    _ => false,
  }
}

fn setting_session_data(app: &AppHandle, project_id: &str, section: &str) -> Result<SettingSessionData, String> {
  let label = setting_section_label(section)?; let db = database(app)?;
  let latest = db.query_row("SELECT id,session_no,status,round_limit,stop_reason FROM setting_sessions WHERE project_id=?1 AND section=?2 ORDER BY session_no DESC LIMIT 1", params![project_id,section], |row| Ok((row.get::<_,String>(0)?,row.get::<_,i64>(1)?,row.get::<_,String>(2)?,row.get::<_,i64>(3)?,row.get::<_,String>(4)?))).ok();
  let (session_id, session_no, status, round_limit, stop_reason) = if let Some(value) = latest { value } else {
    let id = Uuid::new_v4().to_string(); let now = chrono::Utc::now().to_rfc3339(); let limit = setting_round_limit(section);
    db.execute("INSERT INTO setting_sessions(id,project_id,section,session_no,status,round_limit,created_at,updated_at) VALUES(?1,?2,?3,1,'active',?4,?5,?5)", params![&id,project_id,section,limit,&now]).map_err(|e| e.to_string())?;
    (id,1,"active".into(),limit,String::new())
  };
  let mut message_statement = db.prepare("SELECT id,role,content,payload_json FROM setting_messages WHERE session_id=?1 ORDER BY created_at").map_err(|e| e.to_string())?;
  let messages = message_statement.query_map([&session_id], |row| Ok(Message { id: row.get(0)?, role: row.get(1)?, content: row.get(2)?, payload_json: row.get(3)? })).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
  let last_turn = messages.iter().rev().find_map(|message| message.payload_json.as_ref().and_then(|payload| serde_json::from_str(payload).ok()));
  let round_count = messages.iter().filter(|message| message.role == "user").count() as i64;
  seed_setting_questions(&db,&session_id,project_id,section,session_no)?;
  let mut question_statement=db.prepare("SELECT id,semantic_key,question,original_question,reason,answer_hint,priority,status,author_answer,ai_understanding,guidance_level,updated_at FROM setting_questions WHERE session_id=?1 ORDER BY CASE status WHEN 'pending_confirmation' THEN 1 WHEN 'open' THEN 2 WHEN 'deferred' THEN 3 WHEN 'resolved' THEN 4 ELSE 5 END,CASE priority WHEN 'high' THEN 1 ELSE 2 END,created_at").map_err(|e|e.to_string())?;
  let question_rows=question_statement.query_map([&session_id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,String>(3)?,row.get::<_,String>(4)?,row.get::<_,String>(5)?,row.get::<_,String>(6)?,row.get::<_,String>(7)?,row.get::<_,String>(8)?,row.get::<_,String>(9)?,row.get::<_,i64>(10)?,row.get::<_,String>(11)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  let mut questions=Vec::new(); for row in question_rows { let mut candidate_statement=db.prepare("SELECT id,question_id,batch_no,title,content,impact,status,feedback FROM setting_candidates WHERE question_id=?1 ORDER BY batch_no DESC,created_at").map_err(|e|e.to_string())?; let candidates=candidate_statement.query_map([&row.0],|candidate|Ok(SettingCandidateData{id:candidate.get(0)?,question_id:candidate.get(1)?,batch_no:candidate.get(2)?,title:candidate.get(3)?,content:candidate.get(4)?,impact:candidate.get(5)?,status:candidate.get(6)?,feedback:candidate.get(7)?})).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?; let original_question=if row.3.is_empty(){row.2.clone()}else{row.3}; questions.push(SettingQuestionData{id:row.0,semantic_key:row.1,question:row.2,original_question,reason:row.4,answer_hint:row.5,priority:row.6,status:row.7,author_answer:row.8,ai_understanding:row.9,guidance_level:row.10,candidates,updated_at:row.11}); }
  let mut draft_statement = db.prepare("SELECT id,session_id,project_id,section,category,title,content,status,source_text,reason,conflict_json,updated_at FROM setting_drafts WHERE session_id=?1 ORDER BY updated_at DESC").map_err(|e| e.to_string())?;
  let draft_items = draft_statement.query_map([&session_id], |row| {
    let conflict_json: String = row.get(10)?;
    Ok(SettingDraft { id: row.get(0)?, session_id: row.get(1)?, project_id: row.get(2)?, section: row.get(3)?, category: row.get(4)?, title: row.get(5)?, content: row.get(6)?, status: row.get(7)?, source_text: row.get(8)?, reason: row.get(9)?, conflicts: serde_json::from_str(&conflict_json).unwrap_or_default(), updated_at: row.get(11)? })
  }).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
  let mut memory_statement = db.prepare("SELECT id,project_id,category,title,content,status,source_text,reason,updated_at FROM memory_items WHERE project_id=?1 ORDER BY updated_at DESC").map_err(|e| e.to_string())?;
  let all_items = memory_statement.query_map([project_id], |row| Ok(MemoryItem { id: row.get(0)?, project_id: row.get(1)?, category: row.get(2)?, title: row.get(3)?, content: row.get(4)?, status: row.get(5)?, source_text: row.get(6)?, reason: row.get(7)?, updated_at: row.get(8)? })).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
  let focus_name=character_focus_name(&db,section);
  let focus_aliases=character_profile_id(section).map(|id|cowrite::naming::aliases(&db,project_id,id)).unwrap_or_default();
  let section_confirmed=preparation::confirmed_memory_ids(&db,project_id,section)?;
  let memory_items = all_items.into_iter().filter(|item| {
    if section_confirmed.contains(&item.id){return true;}
    if let Some(name)=focus_name.as_ref(){let subject=infer_character_subject(&item.title,&item.content);(item.category=="character"&&(subject==*name||focus_aliases.contains(&subject)))||(item.category=="relationship"&&std::iter::once(name).chain(focus_aliases.iter()).any(|n|item.title.split(['｜','|']).next().unwrap_or("").split("↔").any(|s|s.trim()==n)))}
    else{memory_matches_setting(section,&item.category)}
  }).collect();
  let prose_records=cowrite::context::catalogue(&db,project_id)?.into_iter().filter(|s|s["kind"]=="prose_record"&&(character_profile_id(section).is_none()||s["section"]==section)).collect();
  Ok(SettingSessionData { session_id, section: section.into(), section_label: label.into(), session_no, status, round_count, round_limit, stop_reason, messages, questions, draft_items, memory_items, prose_records, last_turn })
}

#[tauri::command]
fn load_setting_session(app: AppHandle, project_id: String, section: String) -> Result<SettingSessionData, String> { setting_session_data(&app, &project_id, &section) }

#[tauri::command]
fn start_setting_supplement(app: AppHandle, project_id: String, section: String) -> Result<SettingSessionData, String> {
  setting_section_label(&section)?; let current = setting_session_data(&app, &project_id, &section)?;
  if current.status != "completed" { return Ok(current); }
  let db = database(&app)?; let id = Uuid::new_v4().to_string(); let now = chrono::Utc::now().to_rfc3339(); let next = current.session_no + 1;
  db.execute("INSERT INTO setting_sessions(id,project_id,section,session_no,status,round_limit,created_at,updated_at) VALUES(?1,?2,?3,?4,'active',8,?5,?5)", params![id,project_id,section,next,now]).map_err(|e| e.to_string())?;
  setting_session_data(&app, &project_id, &section)
}

#[tauri::command]
fn finish_setting_session(app: AppHandle, project_id: String, section: String) -> Result<SettingSessionData, String> {
  let current = setting_session_data(&app, &project_id, &section)?; let db = database(&app)?;
  db.execute("UPDATE setting_sessions SET status='review',stop_reason='作者选择集中审阅本部分',updated_at=?2 WHERE id=?1", params![current.session_id,chrono::Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
  setting_session_data(&app, &project_id, &section)
}

#[tauri::command]
fn resume_setting_session(app: AppHandle, project_id: String, section: String) -> Result<SettingSessionData, String> {
  let current = setting_session_data(&app, &project_id, &section)?;
  if current.status != "review" { return Ok(current); }
  let db = database(&app)?;
  let new_limit = if current.round_count >= current.round_limit { current.round_limit + 3 } else { current.round_limit };
  db.execute("UPDATE setting_sessions SET status='active',round_limit=?2,stop_reason='',updated_at=?3 WHERE id=?1", params![current.session_id,new_limit,chrono::Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
  setting_session_data(&app, &project_id, &section)
}

fn valid_memory_status(status: &str) -> &str {
  match status { "confirmed" | "provisional" | "unresolved" | "rejected" | "deprecated" => status, _ => "provisional" }
}

fn canonical_memory_title(category:&str,raw_title:&str,subject_name:&str)->String{
  let title=raw_title.trim(); let subject=subject_name.trim();
  if subject.is_empty()||!matches!(category,"character"|"relationship")||title.starts_with(subject){return title.into();}
  format!("{}｜{}",subject,title)
}

fn persist_setting_draft(db: &Connection, session: &SettingSessionData, project_id: &str, section: &str, op: &Value, fallback_source: &str) -> Result<Option<SettingDraft>, String> {
  let category = op.get("category").and_then(Value::as_str).filter(|value|!value.trim().is_empty()).unwrap_or(setting_default_category(section));
  let subject_name=op.get("subjectName").or_else(||op.get("subject_name")).and_then(Value::as_str).unwrap_or("");
  let normalized_title=canonical_memory_title(category,op.get("title").and_then(Value::as_str).unwrap_or(""),subject_name);
  let title = normalized_title.trim();
  let content = op.get("content").and_then(Value::as_str).unwrap_or("").trim();
  if title.is_empty() || content.is_empty() { return Ok(None); }
  let requested_id = op.get("draftId").or_else(|| op.get("draft_id")).and_then(Value::as_str).unwrap_or("").trim();
  let existing_id = if !requested_id.is_empty() {
    db.query_row("SELECT id FROM setting_drafts WHERE id=?1 AND session_id=?2",params![requested_id,&session.session_id],|row|row.get::<_,String>(0)).ok()
  } else {
    db.query_row("SELECT id FROM setting_drafts WHERE session_id=?1 AND title=?2 ORDER BY updated_at DESC LIMIT 1",params![&session.session_id,title],|row|row.get::<_,String>(0)).ok()
  };
  let id = existing_id.unwrap_or_else(||Uuid::new_v4().to_string());
  let raw_status = op.get("status").and_then(Value::as_str).unwrap_or("provisional");
  let status = match raw_status { "unresolved" => "unresolved", "rejected" | "deprecated" => "rejected", _ => "provisional" };
  let source_text = op.get("sourceText").or_else(||op.get("source_text")).and_then(Value::as_str).unwrap_or(fallback_source).trim();
  let reason = op.get("reason").and_then(Value::as_str).unwrap_or("").trim();
  let mut conflicts = op.get("conflicts").and_then(Value::as_array).cloned().unwrap_or_default();
  if conflicts.is_empty() {
    let existing = db.query_row("SELECT id,title,content FROM memory_items WHERE project_id=?1 AND title=?2 AND status='confirmed' ORDER BY updated_at DESC LIMIT 1",params![project_id,title],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?))).ok();
    if let Some((existing_id,existing_title,existing_content))=existing { if existing_content.trim()!=content { conflicts.push(json!({"existingItemId":existing_id,"existingTitle":existing_title,"description":"新增内容与同名已确认设定不一致","impact":"需要作者决定保留旧设定、采用新设定，或返回对话补充共存条件"})); } }
  }
  let now=chrono::Utc::now().to_rfc3339(); let conflict_json=serde_json::to_string(&conflicts).map_err(|e|e.to_string())?;
  db.execute("INSERT INTO setting_drafts(id,session_id,project_id,section,category,title,content,status,source_text,reason,conflict_json,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?12) ON CONFLICT(id) DO UPDATE SET category=excluded.category,title=excluded.title,content=excluded.content,status=excluded.status,source_text=excluded.source_text,reason=excluded.reason,conflict_json=excluded.conflict_json,updated_at=excluded.updated_at",params![id,&session.session_id,project_id,section,category,title,content,status,source_text,reason,conflict_json,now]).map_err(|e|e.to_string())?;
  Ok(Some(SettingDraft { id, session_id: session.session_id.clone(), project_id: project_id.into(), section: section.into(), category: category.into(), title: title.into(), content: content.into(), status: status.into(), source_text: source_text.into(), reason: reason.into(), conflicts, updated_at: now }))
}

fn persist_memory_op(db: &Connection, project_id: &str, op: &Value, fallback_source: &str) -> Result<Option<MemoryItem>, String> {
  let category = op.get("category").and_then(Value::as_str).unwrap_or("story").trim();
  let subject_name=op.get("subjectName").or_else(||op.get("subject_name")).and_then(Value::as_str).unwrap_or("");
  let normalized_title=canonical_memory_title(category,op.get("title").and_then(Value::as_str).unwrap_or(""),subject_name);
  let title = normalized_title.trim();
  let content = op.get("content").and_then(Value::as_str).unwrap_or("").trim();
  if title.is_empty() || content.is_empty() { return Ok(None); }
  let requested_id = op.get("itemId").or_else(|| op.get("item_id")).and_then(Value::as_str).unwrap_or("").trim();
  let existing_id = if !requested_id.is_empty() {
    db.query_row("SELECT id FROM memory_items WHERE id=?1 AND project_id=?2", params![requested_id, project_id], |row| row.get::<_, String>(0)).ok()
  } else {
    db.query_row("SELECT id FROM memory_items WHERE project_id=?1 AND title=?2 ORDER BY updated_at DESC LIMIT 1", params![project_id, title], |row| row.get::<_, String>(0)).ok()
  };
  let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
  let status = valid_memory_status(op.get("status").and_then(Value::as_str).unwrap_or("provisional"));
  let source_text = op.get("sourceText").or_else(|| op.get("source_text")).and_then(Value::as_str).unwrap_or(fallback_source).trim();
  let reason = op.get("reason").and_then(Value::as_str).unwrap_or("").trim();
  let now = chrono::Utc::now().to_rfc3339();
  db.execute("INSERT INTO memory_items(id,project_id,category,title,content,status,source_text,reason,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?9) ON CONFLICT(id) DO UPDATE SET category=excluded.category,title=excluded.title,content=excluded.content,status=excluded.status,source_text=excluded.source_text,reason=excluded.reason,updated_at=excluded.updated_at", params![id, project_id, category, title, content, status, source_text, reason, now]).map_err(|e| e.to_string())?;
  Ok(Some(MemoryItem { id, project_id: project_id.into(), category: category.into(), title: title.into(), content: content.into(), status: status.into(), source_text: source_text.into(), reason: reason.into(), updated_at: now }))
}

#[tauri::command]
fn update_memory_status(app: AppHandle, project_id: String, memory_id: String, status: String) -> Result<(), String> {
  let db = database(&app)?; let clean = valid_memory_status(&status);
  let before=db.query_row("SELECT title,content,status,category FROM memory_items WHERE id=?1 AND project_id=?2",params![&memory_id,&project_id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,String>(3)?))).ok();
  db.execute("UPDATE memory_items SET status=?3,updated_at=?4 WHERE id=?1 AND project_id=?2", params![memory_id, project_id, clean, chrono::Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
  if let Some((title,content,old,category))=before{if old!=clean{record_creation_event(&db,&project_id,if clean=="confirmed"{"setting_confirmed"}else{"setting_status_changed"},&title,&content,"memory",&memory_id,clean,&json!({"category":category,"previousStatus":old}).to_string())?;}}
  Ok(())
}

#[tauri::command]
fn get_guidance_preferences(app: AppHandle, project_id: String) -> Result<GuidancePreferences, String> {
  let db=database(&app)?;
  let raw=db.query_row("SELECT deferred_json FROM project_guidance_preferences WHERE project_id=?1",[&project_id],|row|row.get::<_,String>(0)).unwrap_or_else(|_|"[]".into());
  let deferred_focuses=serde_json::from_str::<Vec<String>>(&raw).unwrap_or_default();
  Ok(GuidancePreferences{deferred_focuses})
}

#[tauri::command]
fn set_guidance_deferred(app: AppHandle, project_id: String, focus_id: String, deferred: bool) -> Result<GuidancePreferences, String> {
  let db=database(&app)?;
  let raw=db.query_row("SELECT deferred_json FROM project_guidance_preferences WHERE project_id=?1",[&project_id],|row|row.get::<_,String>(0)).unwrap_or_else(|_|"[]".into());
  let mut focuses=serde_json::from_str::<Vec<String>>(&raw).unwrap_or_default();
  if deferred { if !focuses.iter().any(|item|item==&focus_id){focuses.push(focus_id);} } else if focus_id=="*" { focuses.clear(); } else { focuses.retain(|item|item!=&focus_id); }
  let encoded=serde_json::to_string(&focuses).map_err(|e|e.to_string())?; let now=chrono::Utc::now().to_rfc3339();
  db.execute("INSERT INTO project_guidance_preferences(project_id,deferred_json,updated_at) VALUES(?1,?2,?3) ON CONFLICT(project_id) DO UPDATE SET deferred_json=excluded.deferred_json,updated_at=excluded.updated_at",params![project_id,encoded,now]).map_err(|e|e.to_string())?;
  Ok(GuidancePreferences{deferred_focuses:focuses})
}

#[tauri::command]
fn update_setting_draft(app: AppHandle, project_id: String, draft_id: String, title: String, content: String, status: String) -> Result<(), String> {
  let db=database(&app)?; let clean=valid_memory_status(&status);
  let conflict_json: String=db.query_row("SELECT conflict_json FROM setting_drafts WHERE id=?1 AND project_id=?2",params![&draft_id,&project_id],|row|row.get(0)).map_err(|e|e.to_string())?;
  let has_conflict=serde_json::from_str::<Vec<Value>>(&conflict_json).unwrap_or_default().iter().any(|item|item.get("resolution").and_then(Value::as_str).unwrap_or("").is_empty());
  if clean=="confirmed"&&has_conflict{return Err("这条设定仍与旧设定冲突，请先选择处理方式".into());}
  db.execute("UPDATE setting_drafts SET title=?3,content=?4,status=?5,updated_at=?6 WHERE id=?1 AND project_id=?2",params![draft_id,project_id,title.trim(),content.trim(),clean,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?; Ok(())
}

#[tauri::command]
fn resolve_setting_conflict(app: AppHandle, project_id: String, draft_id: String, action: String) -> Result<(), String> {
  let db=database(&app)?;
  let conflict_json: String=db.query_row("SELECT conflict_json FROM setting_drafts WHERE id=?1 AND project_id=?2",params![&draft_id,&project_id],|row|row.get(0)).map_err(|e|e.to_string())?;
  let mut conflicts=serde_json::from_str::<Vec<Value>>(&conflict_json).unwrap_or_default(); let now=chrono::Utc::now().to_rfc3339();
  match action.as_str() {
    "keep_old" => { db.execute("UPDATE setting_drafts SET status='rejected',conflict_json='[]',reason=reason || '；作者选择保留旧设定',updated_at=?3 WHERE id=?1 AND project_id=?2",params![draft_id,project_id,now]).map_err(|e|e.to_string())?; }
    "use_new" => { for conflict in &mut conflicts { conflict["resolution"]=json!("use_new"); } let resolved=serde_json::to_string(&conflicts).map_err(|e|e.to_string())?; db.execute("UPDATE setting_drafts SET status='confirmed',conflict_json=?3,reason=reason || '；作者选择采用新设定并替换旧设定',updated_at=?4 WHERE id=?1 AND project_id=?2",params![draft_id,project_id,resolved,now]).map_err(|e|e.to_string())?; }
    "defer" => { for conflict in &mut conflicts { conflict["resolution"]=json!("defer"); } let resolved=serde_json::to_string(&conflicts).map_err(|e|e.to_string())?; db.execute("UPDATE setting_drafts SET status='unresolved',conflict_json=?3,reason=reason || '；冲突暂未解决',updated_at=?4 WHERE id=?1 AND project_id=?2",params![draft_id,project_id,resolved,now]).map_err(|e|e.to_string())?; }
    _ => return Err("未知的冲突处理方式".into()),
  }
  Ok(())
}

#[tauri::command]
fn confirm_setting_drafts(app: AppHandle, project_id: String, section: String) -> Result<SettingSessionData,String> {
  let current=setting_session_data(&app,&project_id,&section)?; let db=database(&app)?;
  db.execute("UPDATE setting_drafts SET status='confirmed',updated_at=?2 WHERE session_id=?1 AND status='provisional' AND conflict_json='[]'",params![&current.session_id,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
  setting_session_data(&app,&project_id,&section)
}

#[tauri::command]
fn finalize_setting_session(app: AppHandle, project_id: String, section: String) -> Result<SettingSessionData,String> {
  let current=setting_session_data(&app,&project_id,&section)?; if current.status!="review"{return Err("请先进入集中审阅".into());} let db=database(&app)?;
  for draft in &current.draft_items {
    let unresolved_conflict=draft.conflicts.iter().any(|item|item.get("resolution").and_then(Value::as_str).unwrap_or("").is_empty());
    if draft.status=="confirmed"&&unresolved_conflict{return Err(format!("“{}”仍有冲突，请先处理",draft.title));}
    if draft.status=="confirmed" { for conflict in &draft.conflicts { if conflict.get("resolution").and_then(Value::as_str)==Some("use_new") { if let Some(id)=conflict.get("existingItemId").and_then(Value::as_str){db.execute("UPDATE memory_items SET status='deprecated',reason=reason || '；被作者在设定补充中替换',updated_at=?2 WHERE id=?1 AND project_id=?3",params![id,chrono::Utc::now().to_rfc3339(),&project_id]).map_err(|e|e.to_string())?;} } } }
    let op=json!({"itemId":draft.id,"title":draft.title,"content":draft.content,"status":draft.status,"category":draft.category,"sourceText":draft.source_text,"reason":draft.reason});
    persist_memory_op(&db,&project_id,&op,&draft.source_text)?;
    if draft.status=="confirmed"{record_creation_event(&db,&project_id,"setting_confirmed",&draft.title,&draft.content,"memory",&draft.id,"confirmed",&json!({"section":section,"category":draft.category}).to_string())?;}
  }
  db.execute("UPDATE setting_sessions SET status='completed',stop_reason='作者已审阅并归档本部分设定',updated_at=?2 WHERE id=?1",params![&current.session_id,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
  setting_session_data(&app,&project_id,&section)
}

#[tauri::command]
fn save_setting_candidate(app: AppHandle, project_id: String, section: String, title: String, content: String, impact: String, status: String) -> Result<SettingDraft, String> {
  setting_section_label(&section)?;
  let session=setting_session_data(&app,&project_id,&section)?; let db = database(&app)?;
  let op = json!({
    "title": title,
    "content": content,
    "status": if status=="unresolved"{"unresolved"}else{"provisional"},
    "category": setting_default_category(&section),
    "sourceText": "作者从主动推演候选中选择",
    "reason": impact,
  });
  persist_setting_draft(&db,&session,&project_id,&section,&op,"作者从AI候选中选择")?.ok_or_else(|| "候选内容为空，无法保存".into())
}

fn demo_turn(input: &str) -> Value {
  json!({"understanding":format!("我已经把你这次表达的重点记入设定账本：{}。这个话题暂不继续向细节下钻。", input.chars().take(90).collect::<String>()),"confirmed":[],"provisional":[input],"unresolved":["故事基础与全书骨架仍需覆盖"],"question":"为了让故事能够进入设定阶段，目前更值得明确的是：主角在全书中最主要的目标和阻力分别是什么？","questionReason":"当前表达已经足够具体，转向对主线影响更大的缺口","topicSaturated":true,"checkpoint":"","readinessScore":30,"readyToFinish":false,"finishReason":"故事种子已有内容，但故事基础、全书骨架、作品气质与开篇准备尚未稳定","coverage":[{"id":"seed","label":"故事种子","status":"partial","summary":"已记录本轮核心想法"},{"id":"foundation","label":"故事基础","status":"missing","summary":"主角、关系、对立力量和世界边界待明确"},{"id":"spine","label":"全书骨架","status":"missing","summary":"主线选择、代价和结局方向待明确"},{"id":"tone","label":"作品气质","status":"missing","summary":"视角、节奏和情绪待明确"},{"id":"opening","label":"开篇准备","status":"missing","summary":"第一卷目标和开篇状态待明确"}],"candidates":[],"memoryOps":[{"title":"作者本轮核心想法","content":input,"status":"provisional","category":"story","sourceText":input,"reason":"演示模式无法可靠判断语气，先按暂定保存"}],"provider":"demo","model":"内置演示模式"})
}

fn parse_model_json(text: &str) -> Result<Value, String> {
  let clean = text.trim().trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
  serde_json::from_str(clean).map_err(|_| "模型返回的内容不是有效 JSON".into())
}

async fn call_provider(provider: &Provider, api_key: &str, input: &str, context: &str) -> Result<Value, String> {
  let system = r#"你是中文小说创作导演和结构化记忆管理员。作者的自由回答是主要信息来源，绝不能因为作者没有点击候选按钮就忽略其中的设定。
【记忆规则】1.结合已有设定、已否决方向和最近对话理解作者；2.把本轮作者表达拆成最小且可独立修改的记忆项，并补录账本遗漏的历史作者表达；3.明确断言或决定用confirmed，带保留语气用provisional，明确没想好用unresolved，明确否定用rejected，修改旧确认时把旧项标成deprecated并新增新项；4.不得把你的推测存为confirmed。
【提问规则】1.先做全局覆盖检查，再决定是否提问；2.作者回答已经包含明确的人物、规则、因果或影响时，将当前话题视为饱和，不得继续追问更小的装饰性细节；3.只有缺失内容会直接改变人物选择、主线因果、世界硬规则、结局或开篇，才允许在同话题追问；4.详细回答后最多追问一次，同一主题不得连续追问超过两轮；5.当前主题饱和后，转向覆盖地图中影响最大且仍缺失的上层主题；6.不问可以留到正文再决定的外观、材质、天气、招式视觉等细节；7.只有作者表示没想好或主动要方案时才给2到3个候选，否则candidates为空；8.达到开篇所需信息后不再制造新问题，改为建议结束访谈。
【阶段红线】创作访谈不得询问第几章、分卷安排、伏笔位置与回收、具体日期时间、逐句台词、动作调度、衣着天气材质或招式表现。能留到大纲或正文再决定的内容不要现在问。问题必须只从作者已有的人物、爽点、画面、关系、规则或结局方向向外走一步。
【覆盖地图】始终评估五项：seed故事种子；foundation故事基础（主角、目标、核心关系、对立力量、世界边界）；spine全书骨架（导火索、主要选择、代价、高潮/结局方向）；tone作品气质（视角、阅读难度、节奏、情绪）；opening开篇准备（第一卷目标、初始状态、首批节点）。status只能是sufficient/partial/missing。无需填满整个世界；与开篇直接相关的内容稳定即可结束。
【阶段机制】给出0到100的readinessScore。故事种子、故事基础和主线骨架基本稳定，作品气质至少部分明确，且没有阻止开篇的重大冲突时，readyToFinish=true。每第5轮在checkpoint返回简短阶段总结，其他轮返回空字符串。若readyToFinish=true，question只询问作者是继续深入还是生成总结进入故事设定。
只返回JSON对象，字段必须为 understanding, confirmed, provisional, unresolved, question, questionReason, topicSaturated, checkpoint, readinessScore, readyToFinish, finishReason, coverage, candidates, memoryOps。coverage每项为id,label,status,summary。candidates每项为id,title,content,impact。memoryOps每项为itemId,subjectName,title,content,status,category,sourceText,reason；更新已有项时复用上下文中的itemId，否则itemId为空。category为character时subjectName必须是单个人物名或“主角”，title只写该人物的一项具体属性；category为relationship时subjectName使用“人物A ↔ 人物B”。其他类别subjectName为空。记忆status只能是confirmed/provisional/unresolved/rejected/deprecated。category使用premise/world/character/relationship/plot/theme/tone/style/audience/direction/opening之一。sourceText应引用作者原话的简短依据。"#;
  let full_input = format!("{}\n\n【作者本轮输入】\n{}", context, input);
  let client = reqwest::Client::new();
  if provider.protocol == "responses" {
    let response = client.post(format!("{}/responses", provider.base_url.trim_end_matches('/'))).bearer_auth(api_key).json(&json!({"model":provider.model,"instructions":system,"input":full_input,"text":{"format":{"type":"json_object"}}})).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() { return Err(format!("模型接口返回 {}", response.status())); }
    let data: Value = response.json().await.map_err(|e| e.to_string())?; let text = data.get("output_text").and_then(Value::as_str).ok_or("模型没有返回正文")?; parse_model_json(text)
  } else {
    let response = client.post(format!("{}/chat/completions", provider.base_url.trim_end_matches('/'))).bearer_auth(api_key).json(&json!({"model":provider.model,"messages":[{"role":"system","content":system},{"role":"user","content":full_input}],"response_format":{"type":"json_object"}})).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() { return Err(format!("模型接口返回 {}", response.status())); }
    let data: Value = response.json().await.map_err(|e| e.to_string())?; let text = data.pointer("/choices/0/message/content").and_then(Value::as_str).ok_or("模型没有返回正文")?; parse_model_json(text)
  }
}

fn demo_setting_turn(section: &str, input: &str) -> Value {
  json!({"understanding":format!("已经完整保存你在“{}”中的本轮表达：{}",setting_section_label(section).unwrap_or("故事设定"),input),"answerConfirmations":[],"questions":[],"sectionReady":false,"readinessScore":25,"readyReason":"演示模式无法完整判断设定覆盖度","conflicts":[],"memoryOps":[{"title":format!("{}补充",setting_section_label(section).unwrap_or("设定")),"content":input,"status":"provisional","category":setting_default_category(section),"sourceText":input,"reason":"演示模式先保存为会话草稿"}],"provider":"演示模式","model":"内置流程"})
}

async fn call_setting_provider(provider: &Provider, api_key: &str, section: &str, input: &str, context: &str) -> Result<Value, String> {
  let label = setting_section_label(section)?;
  let domain = if character_profile_id(section).is_some(){
    "当前会话已经绑定到一个明确人物。只围绕该人物的故事作用、目标、需要、错误信念、恐惧、底线、秘密、资源、弱点、选择和变化方向工作。提到其他人物时只作为关系或上下文，不得擅自为其建立人物档案，也不得把人物类草稿归给其他人物。如果作者明显想把对方发展成独立人物，只询问是否稍后单独建档，不在本会话创建。"
  }else{match section {
    "character_core" => "围绕人物在主线中的作用、表层目标、深层需要、错误信念、恐惧、底线、秘密、资源、弱点和不可回避的选择工作。作者只想到一个身份、爽点或画面时，就从那里向外走一步；不要要求一次填完整人物表。",
    "opposition" => "围绕对立力量的独立目标、价值理由、资源、行动线、不直接消灭主角的原因及成功后的世界工作。不要把反派简化为性格标签，也不要提前追问完整身世。",
    "relationship" => "一次只整理一段核心关系，围绕为何接近、为何无法分开、为何冲突、双方隐瞒什么、权力如何变化工作。不要一次让作者规划所有人物关系。",
    "character_arc" => "只整理人物开局认知、会动摇它的压力和可能的改变方向。若全书骨架尚未确定，不得要求作者提前规划每一步变化、最终归宿或具体发生章节。",
    _ => "只讨论会直接改变人物选择、主线因果、世界硬规则、结局方向或开篇成立的核心内容。",
  }};
  let mut system = format!(r#"你是中文小说的“{}”共创编辑与会话记录员。作者只负责谈小说，不应判断你此刻属于整理、影响检查还是主动推演。
【本分区重点】{}
【自动工作】每轮必须同时：1.准确复述作者原意；2.提取全部有效设定为会话草稿；3.自动检查与正式设定、其他草稿的影响和冲突；4.理解作者对已有问题的回答；5.只提出真正新增的问题。
【问题账本规则】后端已经保存当前与历史会话的每个问题及状态。resolved代表作者已确认解决，deferred代表作者主动暂缓；绝不能用换词方式重新提出这两类问题。若新情况确实要求修改旧答案，必须复用旧问题的semanticKey，让系统先询问作者是否沿用。questions只返回本轮新发现且确实会影响人物选择、主线因果、世界硬规则、结局或开篇的问题，不要重复整个问题清单。每项包含semanticKey（稳定简短英文主题键）、question（口语化直接问题）、reason（为什么必须现在问）、answerHint（普通作者怎样回答）、priority(high/medium)。问题必须让普通中文读者第一次就看懂，避免“价值正当性、叙事闭环、机制映射”等抽象术语。
【循序引导】先判断作者已经拥有的是人物、爽点、画面、关系、规则还是结局，只从已有想法向外走一步。不要因为作者只给了一个主角，就询问大纲、伏笔或完整世界机制。作者说“不知道、没想好、看不懂”时，不得把原问题换词后重复：先缩小为一个具体场景、一次人物选择或一种直觉感受；仍没想法时才提供2到3个用于激发反应的方向，并允许混合、否定或自行回答。一次最多新增3个彼此相关的必要问题，不追问可以留到正文再决定的细节。
【当前阶段边界】这里仍是核心设定阶段。禁止询问第几章、分卷、伏笔位置与回收、具体日期时间、逐句台词、动作调度、衣着天气材质或招式表现。现在不回答也不妨碍人物选择、主线因果、硬规则、结局方向或开篇成立的内容，必须留到大纲或正文阶段。
【回答理解】对上下文中本轮提交的每个问题回答，在answerConfirmations返回questionId和understanding。understanding只能简洁复述作者说了什么，不能补充推测；作者稍后会亲自点击“理解正确”。
【草稿规则】memoryOps提取作者本轮表达，不能把你的推测放进去。每项包含draftId,subjectName,title,content,status,category,sourceText,reason,conflicts。category为character时subjectName必须是单个人物名或“主角”，每一项title只描述一个可独立确认的人物属性；category为relationship时subjectName使用“人物A ↔ 人物B”。其他类别subjectName为空。status只用provisional/unresolved/rejected；即使作者语气明确，也先作为provisional等待集中审阅。更新已有草稿时复用上下文中的draftId。跨分区内容使用正确category。
【冲突规则】逐条与confirmed正式设定检查。若新内容不可能同时成立，在对应memoryOps.conflicts中列出existingItemId,existingTitle,description,impact，同时汇总到顶层conflicts。不得覆盖或废弃旧设定。问题清单要询问作者是保留旧设定、采用新设定、补充共存条件，还是需要解决方案。
【完成建议】readinessScore为0到100。核心内容足以支持主线与开篇且没有阻塞冲突时sectionReady=true，并用readyReason说明；这只是建议，只有作者点击“完成本部分”并审阅后才能归档。
只返回JSON对象：understanding,answerConfirmations,questions,sectionReady,readinessScore,readyReason,conflicts,memoryOps。"#, label, domain);
  if section=="continuity"{system.push_str("\n【伏笔专属范围】本会话只讨论线索、承诺、时间先后与读者/人物已经知道什么。作者主动讨论伏笔时，可以讨论它可能意味着什么，但不得要求提前决定回收章节、准确日期或未来完整过程。必须明确区分已经写出的事实、作者计划、AI候选，未确定的回收保留为以后再想。memoryOps统一使用continuity类别，并在内容注明事实或计划；只整理作者表达，不替作者编造未来事件。只要当前线索已记清就可建议集中审阅，不必凑满轮次。");}
  let prompt = format!("{}\n\n【作者本轮输入】\n{}",context,input); let client = reqwest::Client::new();
  if provider.protocol == "responses" {
    let response = client.post(format!("{}/responses",provider.base_url.trim_end_matches('/'))).bearer_auth(api_key).json(&json!({"model":provider.model,"instructions":system,"input":prompt,"text":{"format":{"type":"json_object"}}})).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() { return Err(format!("模型接口返回 {}",response.status())); }
    let data: Value = response.json().await.map_err(|e| e.to_string())?; let text = data.get("output_text").and_then(Value::as_str).ok_or("模型没有返回正文")?; parse_model_json(text)
  } else {
    let response = client.post(format!("{}/chat/completions",provider.base_url.trim_end_matches('/'))).bearer_auth(api_key).json(&json!({"model":provider.model,"messages":[{"role":"system","content":system},{"role":"user","content":prompt}],"response_format":{"type":"json_object"}})).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() { return Err(format!("模型接口返回 {}",response.status())); }
    let data: Value = response.json().await.map_err(|e| e.to_string())?; let text = data.pointer("/choices/0/message/content").and_then(Value::as_str).ok_or("模型没有返回正文")?; parse_model_json(text)
  }
}

async fn call_json_helper(provider:&Provider,api_key:&str,system:&str,prompt:&str)->Result<Value,String>{let client=reqwest::Client::new();if provider.protocol=="responses"{let response=client.post(format!("{}/responses",provider.base_url.trim_end_matches('/'))).bearer_auth(api_key).json(&json!({"model":provider.model,"instructions":system,"input":prompt,"text":{"format":{"type":"json_object"}}})).send().await.map_err(|e|e.to_string())?;if !response.status().is_success(){return Err(format!("模型接口返回 {}",response.status()));}let data:Value=response.json().await.map_err(|e|e.to_string())?;let text=data.get("output_text").and_then(Value::as_str).ok_or("模型没有返回正文")?;parse_model_json(text)}else{let response=client.post(format!("{}/chat/completions",provider.base_url.trim_end_matches('/'))).bearer_auth(api_key).json(&json!({"model":provider.model,"messages":[{"role":"system","content":system},{"role":"user","content":prompt}],"response_format":{"type":"json_object"}})).send().await.map_err(|e|e.to_string())?;if !response.status().is_success(){return Err(format!("模型接口返回 {}",response.status()));}let data:Value=response.json().await.map_err(|e|e.to_string())?;let text=data.pointer("/choices/0/message/content").and_then(Value::as_str).ok_or("模型没有返回正文")?;parse_model_json(text)}}

fn is_character_section(section:&str)->bool{character_profile_id(section).is_some()||matches!(section,"character_core"|"opposition"|"relationship"|"character_arc")}

fn selected_setting_provider(app:&AppHandle,db:&Connection,section:&str)->Result<Option<Provider>,String>{let task=if is_character_section(section){"character"}else if section=="continuity"{"continuity"}else{"setting"};let routed:String=db.query_row("SELECT provider_id FROM task_routes WHERE task=?1",[task],|row|row.get(0)).unwrap_or_default();let providers=list_providers(app.clone())?;Ok(providers.iter().find(|provider|provider.id==routed&&provider.configured).cloned().or_else(||providers.iter().find(|provider|provider.configured).cloned()))}

#[tauri::command]
fn update_setting_question_status(app:AppHandle,project_id:String,section:String,question_id:String,action:String)->Result<SettingSessionData,String>{let session=setting_session_data(&app,&project_id,&section)?;let db=database(&app)?;let status=match action.as_str(){"confirm"=>"resolved","clarify"=>"open","defer"=>"deferred","reopen"=>"open",_=>return Err("未知的问题操作".into())};db.execute("UPDATE setting_questions SET status=?3,updated_at=?4 WHERE id=?1 AND session_id=?2",params![question_id,&session.session_id,status,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;setting_session_data(&app,&project_id,&section)}

#[tauri::command]
async fn rephrase_setting_question(app:AppHandle,project_id:String,section:String,question_id:String)->Result<SettingSessionData,String>{let session=setting_session_data(&app,&project_id,&section)?;let db=database(&app)?;let (question,reason,hint):(String,String,String)=db.query_row("SELECT question,reason,answer_hint FROM setting_questions WHERE id=?1 AND session_id=?2",params![&question_id,&session.session_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).map_err(|e|e.to_string())?;let value=if let Some(provider)=selected_setting_provider(&app,&db,&section)?{let key=credential(&provider.id)?.get_password().map_err(|e|e.to_string())?;call_json_helper(&provider,&key,"你负责把小说设定问题改写成普通作者一看就懂的口语。保持原问题含义，不引入新设定，不使用抽象术语。只返回JSON：question,reason,answerHint。",&format!("原问题：{}\n为什么问：{}\n原回答提示：{}",question,reason,hint)).await?}else{json!({"question":format!("换句话说：{}",question),"reason":reason,"answerHint":if hint.is_empty(){"直接说你的直觉即可"}else{&hint}})};db.execute("UPDATE setting_questions SET question=?3,reason=?4,answer_hint=?5,updated_at=?6 WHERE id=?1 AND session_id=?2",params![question_id,&session.session_id,value.get("question").and_then(Value::as_str).unwrap_or(&question),value.get("reason").and_then(Value::as_str).unwrap_or(&reason),value.get("answerHint").or_else(||value.get("answer_hint")).and_then(Value::as_str).unwrap_or(&hint),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;setting_session_data(&app,&project_id,&section)}

fn fallback_guided_question(semantic_key:&str,level:i64,original:&str)->(String,String,String){
  let pair=match semantic_key{
    "protagonist_goal"=>("先不想完整目标。故事开始时，主角眼前最想改变的一件小事是什么？","如果只能留一个结果，主角更想保护某个人、证明自己，还是摆脱现在的生活？也可以说都不是。"),
    "core_obstacle"=>("主角刚准备行动时，谁或什么会第一个拦住他？","先只选阻力来自哪里：一个人、一套规矩，还是主角自己的害怕？"),
    "reader_promise"=>("你脑中有没有一个最想写出来的爽点、画面或情绪？","读者看这段故事时，你更希望他觉得痛快、紧张、感动，还是沉重？"),
    "power_holder"=>("先想普通人的一天：他们最不敢得罪谁？","这个世界里，说一句话最管用的是教会、王国、家族，还是掌握力量的人？"),
    "scarce_resource"=>("大家最容易为了什么东西争起来？","先从三类里凭直觉选：活下去的东西、变强的东西，还是获得身份的东西？"),
    "ordinary_impact"=>("这种秩序在普通人的一天里，会造成哪一个最明显的麻烦？","先想吃饭、工作、出行或看病，其中哪件事最容易受影响？"),
    "power_source"=>("一个人第一次获得这种力量时，具体发生了什么？","力量更像天生觉醒、学习获得、与谁交易，还是捡到某样东西？"),
    "power_limit"=>("有没有一件事，是再强的人也绝对做不到的？","先想力量能不能让人复活、知道一切，或者永远不付代价。哪项必须禁止？"),
    "power_cost"=>("主角每次用完力量后，最可能失去什么？","代价更像身体受伤、失去记忆、伤害关系，还是暴露身份？"),
    "external_outcome"=>("先只看最后一幕：主角正在做什么？","故事最后，主角更接近成功、失败，还是得到一个和最初不同的答案？"),
    "gain_and_loss"=>("结局时，主角身边哪样东西还在，哪样东西已经不在了？","可以只说一个最重要的得到，或者一个最舍不得的失去。"),
    "final_feeling"=>("最后一页合上时，你希望自己先感到什么？","先凭直觉选：释然、震撼、难过、温暖，还是意犹未尽？"),
    "character_role"=>("先不写人物档案。你最先想到他的，是一个身份、一个画面，还是一个让你觉得有意思的特点？","他更像主角、同伴、对手，还是暂时说不清但你很想写的人？"),
    "character_goal"=>("故事刚开始时，他眼前最想改变的一件小事是什么？","先凭直觉选：保护某人、得到力量、证明自己、摆脱处境，还是都不是？"),
    "character_choice"=>("如果只能保住一样东西，他最舍不得放弃什么？","他更怕失去一个人、自己的身份、相信的原则，还是活下去的机会？"),
    "opponent_identity"=>("主角第一次真正受阻时，站在他面前的是谁或什么？","阻力更像一个人、一个组织、一套规矩，还是主角自己的问题？"),
    "opponent_goal"=>("这个对手今天最想办成的一件事是什么？","先不想宏大计划；只说他最想得到、保护或改变什么。"),
    "opponent_reason"=>("如果让对手替自己辩解一句，他会说自己在保护什么？","他更相信秩序、力量、生存、某个人，还是别的东西？"),
    "relationship_pair"=>("你最想先看哪两个人同处一个场景？","可以只写两个名字或身份，其他都先不想。"),
    "relationship_bond"=>("这两个人现在为什么还会待在一起？","他们更像互相需要、不得不合作、彼此亏欠，还是想利用对方？"),
    "relationship_secret"=>("这两个人里，谁有一件事不敢让对方知道？","秘密可以是身份、目的、过去或真实态度；都不是也可以。"),
    "arc_start"=>("这个人物遇到麻烦时，最习惯用什么办法解决？","他更相信力量、规则、自己、别人，还是谁都不能相信？"),
    "arc_pressure"=>("发生什么小事，会第一次让他发现老办法不管用了？","可以只说一次失败、一次背叛或一次不得不求助。"),
    "arc_direction"=>("你希望这个人物最后给你的感觉更像变了，还是一直没变？","现在只选改变、坚持或还没想好，不用解释过程。"),
    "supplement_change"=>("不用整理完整设定。你最近最想补上的一个人物、画面或规则是什么？","如果暂时没有新设定，也可以只说目前哪一处让你觉得不满意。"),
    _=>return simplified_model_question(original),
  };
  let question=if level<=1{pair.0}else{pair.1};
  (question.into(),format!("这是把“{}”缩小成现在就能凭直觉回答的一步",original),if level<=1{"先说一个具体场景，不需要完整设定".into()}else{"可以选一个接近的方向、混合几个方向，或者直接说都不像".into()})
}

#[tauri::command]
async fn guide_setting_question(app:AppHandle,project_id:String,section:String,question_id:String)->Result<SettingSessionData,String>{
  let session=setting_session_data(&app,&project_id,&section)?; if session.status!="active"{return Err("请先返回设定讨论再继续引导".into());}
  let db=database(&app)?;
  let (semantic_key,current,stored_original,reason,hint,level):(String,String,String,String,String,i64)=db.query_row("SELECT semantic_key,question,original_question,reason,answer_hint,guidance_level FROM setting_questions WHERE id=?1 AND session_id=?2 AND status='open'",params![&question_id,&session.session_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?,row.get(5)?))).map_err(|e|e.to_string())?;
  let original=if stored_original.trim().is_empty(){current.clone()}else{stored_original}; let next_level=(level+1).min(2);
  let fallback=fallback_guided_question(&semantic_key,next_level,&original);
  let value=if let Some(provider)=selected_setting_provider(&app,&db,&section)?{
    let key=credential(&provider.id)?.get_password().map_err(|e|e.to_string())?;
    let confirmed=session.memory_items.iter().filter(|item|item.status=="confirmed").map(|item|format!("- {}：{}",item.title,item.content)).collect::<Vec<_>>().join("\n");
    call_json_helper(&provider,&key,"作者对当前小说设定问题没有想法。你要做的不是替作者生成答案，而是把问题向下拆成一个更容易产生直觉的小问题。只问一个具体场景、一次人物选择或一种感受；不用抽象术语，不问完整机制，不要求作者规划大纲或伏笔。第二次引导要比第一次更具体，可以给2到4个宽泛方向帮助反应，但必须允许‘都不是’和自由回答。只返回JSON：question,reason,answerHint。",&format!("原始问题：{}\n当前问题：{}\n当前为什么问：{}\n当前提示：{}\n这是第{}次降低难度。\n已有正式设定：\n{}",original,current,reason,hint,next_level,if confirmed.is_empty(){"暂无"}else{&confirmed})).await?
  }else{json!({"question":fallback.0.clone(),"reason":fallback.1.clone(),"answerHint":fallback.2.clone()})};
  let proposed=value.get("question").and_then(Value::as_str).unwrap_or(&fallback.0); let blocked=future_question_stage(proposed).is_some()||question_is_overloaded(proposed);
  db.execute("UPDATE setting_questions SET question=?3,original_question=?4,reason=?5,answer_hint=?6,guidance_level=?7,updated_at=?8 WHERE id=?1 AND session_id=?2",params![question_id,&session.session_id,if blocked{&fallback.0}else{proposed},&original,if blocked{&fallback.1}else{value.get("reason").and_then(Value::as_str).unwrap_or(&fallback.1)},if blocked{&fallback.2}else{value.get("answerHint").or_else(||value.get("answer_hint")).and_then(Value::as_str).unwrap_or(&fallback.2)},next_level,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
  setting_session_data(&app,&project_id,&section)
}

#[tauri::command]
async fn generate_setting_candidates(app:AppHandle,project_id:String,section:String,question_id:String,feedback:String)->Result<SettingSessionData,String>{let session=setting_session_data(&app,&project_id,&section)?;if session.status!="active"{return Err("请先返回设定讨论再生成方案".into());}let db=database(&app)?;let (question,reason):(String,String)=db.query_row("SELECT question,reason FROM setting_questions WHERE id=?1 AND session_id=?2",params![&question_id,&session.session_id],|row|Ok((row.get(0)?,row.get(1)?))).map_err(|e|e.to_string())?;let last_batch:i64=db.query_row("SELECT COALESCE(MAX(batch_no),0) FROM setting_candidates WHERE question_id=?1",[&question_id],|row|row.get(0)).unwrap_or(0);if last_batch>=2&&feedback.trim().is_empty(){return Err("已经生成过两批方案。请先写一句不喜欢的原因，AI才能有方向地重新生成。".into());}let previous=db.prepare("SELECT title,content,impact,feedback FROM setting_candidates WHERE question_id=?1 ORDER BY batch_no").and_then(|mut statement|statement.query_map([&question_id],|row|Ok(format!("- {}：{}；影响：{}；反馈：{}",row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,String>(3)?)))?.collect::<Result<Vec<_>,_>>()).map_err(|e|e.to_string())?.join("\n");let prompt=format!("当前问题：{}\n为什么要问：{}\n作者对上一批的反馈：{}\n此前已经生成或否决的方案：\n{}\n项目正式设定：\n{}",question,reason,if feedback.trim().is_empty(){"无"}else{feedback.trim()},if previous.is_empty(){"无"}else{&previous},session.memory_items.iter().filter(|item|item.status=="confirmed").map(|item|format!("- {}：{}",item.title,item.content)).collect::<Vec<_>>().join("\n"));let value=if let Some(provider)=selected_setting_provider(&app,&db,&section)?{let key=credential(&provider.id)?.get_password().map_err(|e|e.to_string())?;call_json_helper(&provider,&key,"你为中文小说作者提供2到3个实质不同的设定方案。新一批不能重复被否决方案，必须响应作者反馈。说明每个方案的吸引力、风险和长期影响，不替作者选择。只返回JSON：candidates数组，每项title,content,impact。",&prompt).await?}else{json!({"candidates":[{"title":"直接型方案","content":format!("围绕“{}”采用最直接、低理解门槛的处理。",question),"impact":"容易进入正文，但独特性需要由人物选择补足"},{"title":"代价型方案","content":format!("让“{}”的答案同时带来明确代价。",question),"impact":"戏剧张力更强，但需要控制设定复杂度"},{"title":"关系型方案","content":format!("让“{}”通过人物关系而不是额外规则解决。",question),"impact":"人物感更强，但会改变关系线比重"}]})};db.execute("UPDATE setting_candidates SET status='rejected',feedback=?2 WHERE question_id=?1 AND status='active'",params![&question_id,feedback.trim()]).map_err(|e|e.to_string())?;let batch=last_batch+1;for candidate in value.get("candidates").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().take(3){let title=candidate.get("title").and_then(Value::as_str).unwrap_or("").trim();let content=candidate.get("content").and_then(Value::as_str).unwrap_or("").trim();if title.is_empty()||content.is_empty(){continue;}db.execute("INSERT INTO setting_candidates(id,question_id,batch_no,title,content,impact,status,feedback,created_at) VALUES(?1,?2,?3,?4,?5,?6,'active','',?7)",params![Uuid::new_v4().to_string(),&question_id,batch,title,content,candidate.get("impact").and_then(Value::as_str).unwrap_or(""),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;}setting_session_data(&app,&project_id,&section)}

#[tauri::command]
fn adopt_setting_candidate(app:AppHandle,project_id:String,section:String,candidate_id:String,modification:String)->Result<SettingSessionData,String>{let session=setting_session_data(&app,&project_id,&section)?;let db=database(&app)?;let (question_id,title,content,impact):(String,String,String,String)=db.query_row("SELECT question_id,title,content,impact FROM setting_candidates WHERE id=?1",[&candidate_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?))).map_err(|e|e.to_string())?;let final_content=if modification.trim().is_empty(){content}else{format!("{}\n作者修改：{}",content,modification.trim())};let op=json!({"title":title,"content":final_content,"status":"provisional","category":setting_default_category(&section),"sourceText":"作者从AI候选中选择或修改","reason":impact});persist_setting_draft(&db,&session,&project_id,&section,&op,"作者从AI候选中选择或修改")?;db.execute("UPDATE setting_candidates SET status=CASE WHEN id=?2 THEN 'adopted' ELSE 'rejected' END WHERE question_id=?1 AND status='active'",params![&question_id,&candidate_id]).map_err(|e|e.to_string())?;db.execute("UPDATE setting_questions SET status='pending_confirmation',author_answer=?3,ai_understanding=?3,updated_at=?4 WHERE id=?1 AND session_id=?2",params![question_id,&session.session_id,final_content,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;setting_session_data(&app,&project_id,&section)}

#[tauri::command]
fn dismiss_setting_candidates(app:AppHandle,project_id:String,section:String,question_id:String,feedback:String)->Result<SettingSessionData,String>{let session=setting_session_data(&app,&project_id,&section)?;let db=database(&app)?;db.execute("UPDATE setting_candidates SET status='rejected',feedback=?3 WHERE question_id=?1 AND status='active' AND EXISTS(SELECT 1 FROM setting_questions WHERE id=?1 AND session_id=?2)",params![question_id,&session.session_id,feedback.trim()]).map_err(|e|e.to_string())?;setting_session_data(&app,&project_id,&section)}

fn future_question_stage(question:&str)->Option<&'static str>{
  let outline_terms=["第几章","哪一章","章节顺序","分卷","第几卷","中点事件","场景节拍","伏笔","回收位置","何时回收","出场顺序"];
  if outline_terms.iter().any(|term|question.contains(term)){return Some("故事骨架或章节大纲阶段");}
  let drafting_terms=["具体日期","哪一天","几点钟","当天几点","具体台词","说哪句话","逐句对话","动作细节","镜头调度","穿什么衣服","衣服颜色","天气如何","什么材质","招式名称","招式动作"];
  if drafting_terms.iter().any(|term|question.contains(term)){return Some("写到相关场景时");}
  None
}

fn question_is_overloaded(question:&str)->bool{
  let marks=question.chars().filter(|value|matches!(value,'？'|'?')).count();
  let joins=["分别是什么","分别说明","以及是否","同时说明","并说明为什么","采集、储存、消耗","来源、性质、目标","如何影响、如何改变"];
  question.chars().count()>72||marks>1||joins.iter().any(|term|question.contains(term))
}

fn simplified_model_question(original:&str)->(String,String,String){
  // A generic scene question loses the subject and makes unrelated questions identical.
  // Preserve the actual topic; reduce the required answer, not the author's meaning.
  (original.trim().into(),"这个问题包含几个方面，先回答你已经想到的一点即可，不必一次补齐。".into(),"先说你最有把握的一点；其余可以留空，或选择“这个以后再说”。".into())
}

fn repair_generic_questions(db:&Connection)->Result<(),String>{
  // Idempotent repair of known lossy fallbacks only. IDs, answers, decisions and candidates stay intact.
  for table in ["setting_questions","outline_questions"]{
    db.execute(&format!("UPDATE {table} SET question=original_question,reason='已恢复原问题的具体主题；历史回答和处理状态保持不变。',answer_hint='先说你最有把握的一点；其余可以留空，或选择“这个以后再说”。' WHERE trim(original_question)<>'' AND original_question<>question AND question IN (?1,?2,?3)"),params!["先不想完整机制：这件事第一次真正影响到某个人时，最明显的结果是什么？","先不完整回答。这个问题在故事里第一次出现时，会是一个什么具体场面？","不用解释原理，只说一个人物、一次选择或一个能看见的结果。"]).map_err(|e|e.to_string())?;
  }Ok(())
}

fn apply_interview_question_gate(turn:&mut Value){
  let question=turn.get("question").and_then(Value::as_str).unwrap_or("").trim().to_string(); if question.is_empty(){return;}
  if let Some(stage)=future_question_stage(&question){
    turn["question"]=json!("先不提前安排未来细节。你现在最想继续说的是一个人物、一个爽点、一幅画面，还是一种情绪？");
    turn["questionReason"]=json!(format!("原问题已自动延后到{}；当前只讨论作者已经想到的内容",stage));
    turn["topicSaturated"]=json!(true);
  }else if question_is_overloaded(&question){
    let simplified=simplified_model_question(&question);
    turn["question"]=json!(simplified.0);
    turn["questionReason"]=json!(simplified.1);
  }
}

fn preparation_question_stage(section:&str,question:&str)->Option<&'static str>{
  if section=="continuity"&&!question.contains("第几")&&!question.contains("哪一章")&&!question.contains("回收位置")&&!question.contains("何时回收"){
    let without_topic=question.replace("伏笔", "线索");return future_question_stage(&without_topic);
  }
  future_question_stage(question)
}

fn continuity_preparation_context(db:&Connection,project:&str)->Result<String,String>{
  let mut stmt=db.prepare("SELECT title,content,status FROM artifacts WHERE project_id=?1 AND kind='continuity' AND status NOT IN ('trashed','rejected','deprecated') ORDER BY updated_at DESC LIMIT 40").map_err(|e|e.to_string())?;
  let rows=stmt.query_map([project],|r|Ok(format!("[{}] {}：{}",r.get::<_,String>(2)?,r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  Ok(format!("\n【原有伏笔与时间线资料｜沿用原状态；旧分析不自动升级为事实】\n{}",rows.join("\n")))
}

fn sync_setting_questions(db:&Connection,session:&SettingSessionData,project_id:&str,section:&str,turn:&Value)->Result<(),String>{
  let items=turn.get("questions").and_then(Value::as_array).cloned().unwrap_or_default(); let now=chrono::Utc::now().to_rfc3339();
  let mut active_count:i64=db.query_row("SELECT COUNT(*) FROM setting_questions WHERE session_id=?1 AND status IN ('open','pending_confirmation')",[&session.session_id],|row|row.get(0)).unwrap_or(0);
  let mut history_statement=db.prepare("SELECT semantic_key,question,author_answer,ai_understanding FROM setting_questions WHERE project_id=?1 AND section=?2 AND session_id<>?3 AND status IN ('resolved','deferred','pending_confirmation') ORDER BY updated_at DESC LIMIT 120").map_err(|e|e.to_string())?;
  let historical=history_statement.query_map(params![project_id,section,&session.session_id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,String>(3)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  for (index,item) in items.iter().enumerate(){
    let raw_question=item.get("question").and_then(Value::as_str).unwrap_or("").trim(); if raw_question.is_empty(){continue;}
    let semantic_key=item.get("semanticKey").or_else(||item.get("semantic_key")).and_then(Value::as_str).filter(|value|!value.trim().is_empty()).map(str::to_owned).unwrap_or_else(||format!("new_{}_{}",session.round_count+1,index+1));
    let future_stage=preparation_question_stage(section,raw_question); let overloaded=question_is_overloaded(raw_question); let simplified=if overloaded{Some(simplified_model_question(raw_question))}else{None};
    let question=simplified.as_ref().map(|value|value.0.as_str()).unwrap_or(raw_question);
    let duplicate:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM setting_questions WHERE session_id=?1 AND semantic_key<>?2 AND (trim(question)=?3 OR trim(original_question)=?4))",params![&session.session_id,&semantic_key,question,raw_question],|r|r.get(0)).map_err(|e|e.to_string())?;
    if duplicate{continue;}
    let reason=if let Some(stage)=future_stage{format!("已自动延后到{}：现在不回答也不会阻止继续创作",stage)}else{simplified.as_ref().map(|value|value.1.clone()).unwrap_or_else(||item.get("reason").and_then(Value::as_str).unwrap_or("").into())};
    let hint=simplified.as_ref().map(|value|value.2.as_str()).unwrap_or_else(||item.get("answerHint").or_else(||item.get("answer_hint")).and_then(Value::as_str).unwrap_or("可以直接用自己的话回答"));
    let existing=db.query_row("SELECT id,status,guidance_level FROM setting_questions WHERE session_id=?1 AND semantic_key=?2",params![&session.session_id,&semantic_key],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,i64>(2)?))).ok();
    let was_active=existing.as_ref().map(|value|matches!(value.1.as_str(),"open"|"pending_confirmation")).unwrap_or(false);
    let exceeds_active_limit=!was_active&&active_count>=3;
    let target_status=if future_stage.is_some()||exceeds_active_limit{"later"}else{"open"};
    let reason=if future_stage.is_none()&&exceeds_active_limit{"当前最多保留3个待回答问题；这一项已排到后面，解决现有问题后可重新讨论".into()}else{reason};
    if let Some((id,status,guidance_level))=existing { if matches!(status.as_str(),"resolved"|"deferred"|"deprecated"|"pending_confirmation")||guidance_level>0{continue;} db.execute("UPDATE setting_questions SET question=?3,original_question=CASE WHEN original_question='' THEN question ELSE original_question END,reason=?4,answer_hint=?5,priority=?6,status=?7,guidance_level=CASE WHEN ?8=1 THEN 1 ELSE guidance_level END,updated_at=?9 WHERE id=?1 AND session_id=?2",params![id,&session.session_id,question,&reason,hint,item.get("priority").and_then(Value::as_str).unwrap_or("medium"),target_status,if overloaded{1}else{0},&now]).map_err(|e|e.to_string())?; }
    else if let Some((_,past_question,past_answer,past_understanding))=historical.iter().find(|row|row.0==semantic_key||question_text_similar(&row.1,question)).filter(|row|!row.2.trim().is_empty()){let duplicate_status=if exceeds_active_limit{"later"}else{"pending_confirmation"};let understanding=if past_understanding.trim().is_empty(){past_answer}else{past_understanding};db.execute("INSERT INTO setting_questions(id,session_id,project_id,section,semantic_key,question,original_question,reason,answer_hint,priority,status,author_answer,ai_understanding,guidance_level,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,0,?14,?14)",params![Uuid::new_v4().to_string(),&session.session_id,project_id,section,semantic_key,format!("这个问题以前回答过：{}",past_question),raw_question,format!("过去回答是：{}。请确认继续沿用，或选择修改旧答案。",past_answer),"沿用旧答案，或选择修改后补充",item.get("priority").and_then(Value::as_str).unwrap_or("medium"),duplicate_status,past_answer,understanding,&now]).map_err(|e|e.to_string())?;}
    else { db.execute("INSERT INTO setting_questions(id,session_id,project_id,section,semantic_key,question,original_question,reason,answer_hint,priority,status,guidance_level,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?13)",params![Uuid::new_v4().to_string(),&session.session_id,project_id,section,semantic_key,question,raw_question,&reason,hint,item.get("priority").and_then(Value::as_str).unwrap_or("medium"),target_status,if overloaded{1}else{0},&now]).map_err(|e|e.to_string())?; }
    if (target_status=="open"||historical.iter().any(|row|(row.0==semantic_key||question_text_similar(&row.1,question))&&!row.2.trim().is_empty()))&&!was_active&&!exceeds_active_limit{active_count+=1;}
  }
  Ok(())
}

#[tauri::command]
async fn generate_setting_turn(app: AppHandle, project_id: String, section: String, answers: Vec<SettingAnswerInput>, content: String) -> Result<Value, String> {
  let session = setting_session_data(&app,&project_id,&section)?;
  if session.status != "active" || session.round_count >= session.round_limit { return Err("本次讨论已进入集中审阅，请先完成审阅或返回讨论".into()); }
  if answers.is_empty()&&content.trim().is_empty(){return Err("请至少回答一个问题或填写补充说明".into());}
  let db = database(&app)?; let now = chrono::Utc::now().to_rfc3339(); let mut answer_text=Vec::new();
  for answer in &answers { let clean=answer.answer.trim(); if clean.is_empty(){continue;} let question=db.query_row("SELECT question FROM setting_questions WHERE id=?1 AND session_id=?2",params![&answer.question_id,&session.session_id],|row|row.get::<_,String>(0)).map_err(|e|e.to_string())?; db.execute("UPDATE setting_questions SET status='pending_confirmation',author_answer=?3,ai_understanding='',updated_at=?4 WHERE id=?1 AND session_id=?2",params![&answer.question_id,&session.session_id,clean,&now]).map_err(|e|e.to_string())?; answer_text.push(format!("问题ID={}：{}\n作者回答：{}",answer.question_id,question,clean)); }
  if !content.trim().is_empty(){answer_text.push(format!("补充说明：{}",content.trim()));} let author_message=answer_text.join("\n\n");
  db.execute("INSERT INTO setting_messages(id,session_id,role,content,created_at) VALUES(?1,?2,'user',?3,?4)",params![Uuid::new_v4().to_string(),&session.session_id,&author_message,&now]).map_err(|e| e.to_string())?;
  let studio = load_studio(app.clone(),project_id.clone())?;
  let focused_character=character_focus_name(&db,&section);
  let prose_context=cowrite::context::catalogue(&db,&project_id)?.into_iter().filter(|s|s["kind"]=="prose_record").map(|s|format!("{}：{}",s["title"],s["content"])).collect::<Vec<_>>().join("
");
  let global_memory = studio.memory_items.iter().take(140).map(|item| format!("- [{}] id={} category={} | {}：{}",item.status,item.id,item.category,item.title,item.content)).collect::<Vec<_>>().join("\n");
  let session_drafts=session.draft_items.iter().map(|item|format!("- draftId={} [{}] {}：{}",item.id,item.status,item.title,item.content)).collect::<Vec<_>>().join("\n");
  let history = session.messages.iter().rev().take(20).collect::<Vec<_>>().into_iter().rev().map(|message| format!("{}：{}",if message.role=="user"{"作者"}else{"设定编辑"},message.content)).collect::<Vec<_>>().join("\n");
  let next_round = session.round_count + 1;
  let question_ledger=session.questions.iter().map(|item|format!("- id={} semanticKey={} status={} | 问题：{} | 作者回答：{} | AI理解：{}",item.id,item.semantic_key,item.status,item.question,item.author_answer,item.ai_understanding)).collect::<Vec<_>>().join("\n");
  let old_question_ledger={let mut statement=db.prepare("SELECT semantic_key,question,status,author_answer,ai_understanding FROM setting_questions WHERE project_id=?1 AND section=?2 AND session_id<>?3 AND status IN ('resolved','deferred','pending_confirmation') ORDER BY updated_at DESC LIMIT 80").map_err(|e|e.to_string())?;let rows=statement.query_map(params![&project_id,&section,&session.session_id],|row|Ok(format!("- semanticKey={} [{}] 问题：{} | 过去回答：{} | 过去理解：{}",row.get::<_,String>(0)?,row.get::<_,String>(2)?,row.get::<_,String>(1)?,row.get::<_,String>(3)?,row.get::<_,String>(4)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;rows.join("\n")};
  let mut context = format!("【项目故事种子】\n{}\n\n【当前绑定人物】\n{}\n\n【正式设定账本】\n{}\n\n【本次会话草稿】\n{}\n\n【当前问题账本】\n{}\n\n【历史会话已经回答的问题｜相似内容不得直接重问】\n{}\n\n【本轮提交】\n{}\n\n【本分区会话】第{}次会话，第{}/{}轮\n{}",studio.project.initial_idea,focused_character.as_deref().unwrap_or("未绑定具体人物"),global_memory,if session_drafts.is_empty(){"暂无"}else{&session_drafts},question_ledger,if old_question_ledger.is_empty(){"暂无"}else{&old_question_ledger},author_message,session.session_no,next_round,session.round_limit,if history.is_empty(){"暂无"}else{&history});
  context.push_str(&format!("
【随采用正文沿用的资料，不覆盖作者正式设定】
{prose_context}"));
  if section=="continuity"{context.push_str(&continuity_preparation_context(&db,&project_id)?);}
  let selected = selected_setting_provider(&app,&db,&section)?;
  let mut turn = if let Some(provider)=selected { let key=credential(&provider.id)?.get_password().map_err(|e|e.to_string())?; let mut value=call_setting_provider(&provider,&key,&section,&author_message,&context).await?; value["provider"]=json!(provider.label); value["model"]=json!(provider.model); value } else { demo_setting_turn(&section,&author_message) };
  if turn.get("questions").is_none(){turn["questions"]=json!([]);} if turn.get("conflicts").is_none(){turn["conflicts"]=json!([]);} if turn.get("answerConfirmations").is_none(){turn["answerConfirmations"]=json!([]);} sync_setting_questions(&db,&session,&project_id,&section,&turn)?;
  let confirmations=turn.get("answerConfirmations").or_else(||turn.get("answer_confirmations")).and_then(Value::as_array).cloned().unwrap_or_default(); for answer in &answers { let understanding=confirmations.iter().find(|item|item.get("questionId").or_else(||item.get("question_id")).and_then(Value::as_str)==Some(answer.question_id.as_str())).and_then(|item|item.get("understanding")).and_then(Value::as_str).unwrap_or(answer.answer.trim()); db.execute("UPDATE setting_questions SET ai_understanding=?3,updated_at=?4 WHERE id=?1 AND session_id=?2",params![&answer.question_id,&session.session_id,understanding,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?; }
  let mut raw_ops=turn.get("memoryOps").or_else(||turn.get("memory_ops")).and_then(Value::as_array).cloned().unwrap_or_default();
  if raw_ops.is_empty(){if !content.trim().is_empty(){raw_ops.push(json!({"title":format!("{}补充",setting_section_label(&section)?),"content":content,"status":"provisional","category":setting_default_category(&section),"sourceText":content,"reason":"模型未返回结构化提取，已先完整保存作者原话"}));}else{for answer in &answers{let title=db.query_row("SELECT question FROM setting_questions WHERE id=?1",[&answer.question_id],|row|row.get::<_,String>(0)).unwrap_or_else(|_|format!("{}回答",setting_section_label(&section).unwrap_or("设定")));raw_ops.push(json!({"title":title,"content":answer.answer,"status":"provisional","category":setting_default_category(&section),"sourceText":answer.answer,"reason":"作者对持久化问题的回答"}));}}}
  let top_conflicts=turn.get("conflicts").and_then(Value::as_array).cloned().unwrap_or_default();
  let mut saved_ops=Vec::new(); for mut op in raw_ops { if section=="continuity"{op["category"]=json!("continuity");} if op.get("category").and_then(Value::as_str).unwrap_or("").is_empty(){op["category"]=json!(setting_default_category(&section));} if op.get("category").and_then(Value::as_str)==Some("character"){if let Some(name)=focused_character.as_ref(){op["subjectName"]=json!(name);}} if op.get("conflicts").and_then(Value::as_array).map(|items|items.is_empty()).unwrap_or(true){let title=op.get("title").and_then(Value::as_str).unwrap_or("");let matched=top_conflicts.iter().filter(|item|item.get("newTitle").and_then(Value::as_str)==Some(title)).cloned().collect::<Vec<_>>();if !matched.is_empty(){op["conflicts"]=json!(matched);}} if let Some(item)=persist_setting_draft(&db,&session,&project_id,&section,&op,&author_message)?{saved_ops.push(serde_json::to_value(item).map_err(|e|e.to_string())?);} }
  let hard_limit=next_round>=session.round_limit; let next_status=if hard_limit{"review"}else{"active"}; let stop_reason=if hard_limit{"达到本次讨论轮数上限，请集中审阅已经提取的全部设定"}else{""};
  turn["memoryOps"]=json!(saved_ops); turn["roundCount"]=json!(next_round); turn["roundLimit"]=json!(session.round_limit); turn["sessionCompleted"]=json!(false); turn["reviewRequired"]=json!(hard_limit); turn["stopReason"]=json!(stop_reason);
  db.execute("INSERT INTO setting_messages(id,session_id,role,content,payload_json,created_at) VALUES(?1,?2,'assistant',?3,?4,?5)",params![Uuid::new_v4().to_string(),&session.session_id,turn.get("understanding").and_then(Value::as_str).unwrap_or(""),turn.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
  db.execute("UPDATE setting_sessions SET status=?2,stop_reason=?3,updated_at=?4 WHERE id=?1",params![&session.session_id,next_status,turn.get("stopReason").and_then(Value::as_str).unwrap_or(""),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
  db.execute("UPDATE projects SET updated_at=?2 WHERE id=?1",params![&project_id,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
  Ok(turn)
}

fn outline_node_label(metadata_json:&str)->&'static str{
  match serde_json::from_str::<Value>(metadata_json).ok().and_then(|value|value.get("nodeType").and_then(Value::as_str).map(str::to_owned)).as_deref(){
    Some("book")=>"全书骨架",Some("volume")=>"分卷",Some("phase")=>"剧情阶段",Some("chapter")=>"章节",Some("scene")=>"场景",_=>"故事线"
  }
}

fn selected_task_provider(app:&AppHandle,db:&Connection,task:&str)->Result<Option<Provider>,String>{
  let routed:String=db.query_row("SELECT provider_id FROM task_routes WHERE task=?1",[task],|row|row.get(0)).unwrap_or_default();
  let providers=list_providers(app.clone())?;
  Ok(providers.iter().find(|provider|provider.id==routed&&provider.configured).cloned().or_else(||providers.iter().find(|provider|provider.configured).cloned()))
}

fn outline_context_bundle(app:&AppHandle,db:&Connection,project_id:&str,artifact_id:&str,session:&OutlineSessionData)->Result<String,String>{
  let (title,content,metadata_json):(String,String,String)=db.query_row("SELECT title,content,metadata_json FROM artifacts WHERE id=?1 AND project_id=?2 AND kind='outline'",params![artifact_id,project_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).map_err(|_|"没有找到当前大纲节点".to_string())?;
  let metadata:Value=serde_json::from_str(&metadata_json).unwrap_or_else(|_|json!({}));
  let parent_id=metadata.get("parentId").and_then(Value::as_str).unwrap_or("");
  let linked_storyline_ids=metadata.get("storylineIds").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().filter_map(|value|value.as_str().map(str::to_owned)).collect::<Vec<_>>();
  let mut outline_statement=db.prepare("SELECT id,title,content,status,metadata_json FROM artifacts WHERE project_id=?1 AND kind='outline' AND id<>?2 AND status<>'trashed' ORDER BY updated_at DESC LIMIT 40").map_err(|e|e.to_string())?;
  let outline_rows=outline_statement.query_map(params![project_id,artifact_id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,String>(3)?,row.get::<_,String>(4)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  let mut ancestor_rows:Vec<(String,String,String,String,String)>=Vec::new();let mut cursor=parent_id.to_string();
  for _ in 0..8{if cursor.is_empty(){break;}let row=db.query_row("SELECT id,title,content,status,metadata_json FROM artifacts WHERE id=?1 AND project_id=?2 AND kind='outline' AND status<>'trashed'",params![&cursor,project_id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,String>(3)?,row.get::<_,String>(4)?))).ok();if let Some(row)=row{let meta:Value=serde_json::from_str(&row.4).unwrap_or_else(|_|json!({}));cursor=meta.get("parentId").and_then(Value::as_str).unwrap_or("").to_string();ancestor_rows.push(row);}else{break;}}
  ancestor_rows.reverse();let ancestor_ids=ancestor_rows.iter().map(|row|row.0.clone()).collect::<Vec<_>>();
  let ancestor_chain=ancestor_rows.iter().map(|row|format!("【{}｜{}】\n{}",row.1,row.3,if row.2.trim().is_empty(){"尚未填写"}else{&row.2})).collect::<Vec<_>>().join("\n\n");
  let related_outlines=outline_rows.iter().filter(|row|{if ancestor_ids.contains(&row.0){return false;}let meta:Value=serde_json::from_str(&row.4).unwrap_or_else(|_|json!({}));let row_parent=meta.get("parentId").and_then(Value::as_str).unwrap_or("");linked_storyline_ids.contains(&row.0)||(!parent_id.is_empty()&&row_parent==parent_id)}).map(|row|format!("【{}｜{}】\n{}",row.1,row.3,if row.2.trim().is_empty(){"尚未填写"}else{&row.2})).collect::<Vec<_>>().join("\n\n");
  let studio=load_studio(app.clone(),project_id.into())?;
  let confirmed=studio.memory_items.iter().filter(|item|item.status=="confirmed").take(120).map(|item|format!("- [{}] {}：{}",item.category,item.title,item.content)).collect::<Vec<_>>().join("\n");
  let references=studio.memory_items.iter().filter(|item|matches!(item.status.as_str(),"provisional"|"unresolved")).take(100).map(|item|format!("- [{}｜{}] {}：{}",item.category,item.status,item.title,item.content)).collect::<Vec<_>>().join("\n");
  let selected_ids=metadata.get("characterIds").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().filter_map(|value|value.as_str().map(str::to_owned)).collect::<Vec<_>>();
  let mut profile_statement=db.prepare("SELECT id,name,role FROM character_profiles WHERE project_id=?1 AND status='active'").map_err(|e|e.to_string())?;
  let profiles=profile_statement.query_map([project_id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  let mut selected_names=profiles.iter().filter(|profile|selected_ids.contains(&profile.0)).map(|profile|profile.1.clone()).collect::<Vec<_>>();
  if selected_names.is_empty(){selected_names.extend(profiles.iter().filter(|profile|profile.2=="protagonist").map(|profile|profile.1.clone()));}
  for profile in &profiles {if selected_names.contains(&profile.1){selected_names.extend(cowrite::naming::aliases(&db,project_id,&profile.0));}}
  let character_items=studio.memory_items.iter().filter(|item|matches!(item.category.as_str(),"character"|"relationship")&&!matches!(item.status.as_str(),"rejected"|"deprecated")&&(selected_names.is_empty()||selected_names.iter().any(|name|item.title.contains(name)||item.content.contains(name)||infer_character_subject(&item.title,&item.content)==*name))).take(100).map(|item|format!("- [{}] {}：{}",item.status,item.title,item.content)).collect::<Vec<_>>().join("\n");
  let history=session.messages.iter().rev().take(24).collect::<Vec<_>>().into_iter().rev().map(|message|format!("{}：{}",if message.role=="user"{"作者"}else{"大纲编辑"},message.content)).collect::<Vec<_>>().join("\n");
  let ledger=session.questions.iter().map(|question|format!("- key={} [{}] 问题：{}；作者回答：{}；AI理解：{}",question.semantic_key,question.status,question.question,question.author_answer,question.ai_understanding)).collect::<Vec<_>>().join("\n");
  let mut history_question_statement=db.prepare("SELECT oq.semantic_key,oq.question,oq.status,oq.author_answer,oq.ai_understanding FROM outline_questions oq JOIN outline_sessions os ON os.id=oq.session_id WHERE os.artifact_id=?1 AND oq.session_id<>?2 AND oq.status IN ('resolved','deferred','pending_confirmation') ORDER BY oq.updated_at DESC LIMIT 80").map_err(|e|e.to_string())?;
  let historical_questions=history_question_statement.query_map(params![artifact_id,&session.session_id],|row|Ok(format!("- key={} [{}] 问题：{}；过去回答：{}；过去理解：{}",row.get::<_,String>(0)?,row.get::<_,String>(2)?,row.get::<_,String>(1)?,row.get::<_,String>(3)?,row.get::<_,String>(4)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?.join("\n");
  let changes=session.changes.iter().map(|change|format!("- id={} [{}] {}：{}；冲突：{}",change.id,change.status,change.title,change.content,change.conflict_text)).collect::<Vec<_>>().join("\n");
  Ok(format!("【当前节点】{}（{}）\n{}\n\n【完整上级链｜越靠前越上层】\n{}\n\n【同级、关联故事线与直接相关节点】\n{}\n\n【已确认设定｜硬约束，不得偏离】\n{}\n\n【相关人物档案｜选中人物优先；未选择时自动包含主角】\n人物：{}\n{}\n\n【暂定与未解决内容｜只能作为参考，不得当成事实】\n{}\n\n【当前节点问题账本】\n{}\n\n【历史讨论中已经回答的问题｜相似问题不得直接重问】\n{}\n\n【当前节点待处理变化】\n{}\n\n【当前节点最近讨论】\n{}",title,outline_node_label(&metadata_json),if content.trim().is_empty(){"尚未填写工作草稿"}else{&content},if ancestor_chain.is_empty(){"无上级大纲"}else{&ancestor_chain},if related_outlines.is_empty(){"暂无"}else{&related_outlines},if confirmed.is_empty(){"暂无"}else{&confirmed},if selected_names.is_empty(){"未建立主角档案".into()}else{selected_names.join("、")},if character_items.is_empty(){"暂无独立人物条目"}else{&character_items},if references.is_empty(){"暂无"}else{&references},if ledger.is_empty(){"暂无"}else{&ledger},if historical_questions.is_empty(){"暂无"}else{&historical_questions},if changes.is_empty(){"暂无"}else{&changes},if history.is_empty(){"暂无"}else{&history}))
}

fn seed_outline_questions(db:&Connection,session_id:&str,node_type:&str,has_content:bool,session_no:i64)->Result<(),String>{
  let count:i64=db.query_row("SELECT COUNT(*) FROM outline_questions WHERE session_id=?1",[session_id],|row|row.get(0)).unwrap_or(0);
  if count>0{return Ok(());}
  let questions:Vec<(&str,&str,&str,&str)>=if session_no>1||has_content{vec![
    ("current_change","这次最想给这个大纲节点增加、删掉或改变什么？","先明确本次变化，避免重新盘问已经写好的内容","可以直接指出不满意的地方，也可以只说一个新想法")
  ]}else{match node_type{
    "book"=>vec![("main_drive","这个故事从开始到结束，主角一直在争取什么？","这是全书主线的牵引力","只说最想得到、保护或改变的一件事"),("main_resistance","什么力量会长期阻止主角？","确定主线冲突来自哪里","可以是人物、组织、规则、环境或主角自身"),("decisive_change","走到故事后段，主角必须做出什么无法轻易反悔的选择？","选择和代价决定全书是否真正发生变化","暂时不知道结局也可以，只说最不愿回避的选择")],
    "volume"=>vec![("volume_goal","这一卷里，主角眼前最想办成什么？","一卷需要一个能推进和收束的阶段目标","它可以只是全书目标的一小步"),("volume_turn","这一卷中间发生什么变化，让原来的办法不再够用？","避免整卷只是同一种冲突重复升级","只说一次失败、发现、背叛或关系变化"),("volume_result","这一卷结束时，局面至少发生哪一项不可忽略的变化？","为下一卷建立因果入口","可以是得到、失去、暴露、决裂或目标改变")],
    "phase"=>vec![("phase_goal","这个剧情阶段结束前，主角最需要推进哪一件事？","阶段按剧情变化划分，不按固定章节数划分","只说当前阶段最重要的目标"),("phase_pressure","什么阻力会让这个阶段不能轻易完成？","保证阶段中有持续推进的压力","可以是人物、秘密、规则、关系或资源限制"),("phase_exit","发生什么之后，就说明这个阶段已经结束？","这是可以由作者改写的阶段结束条件","例如确认一个真相、做出一个选择或关系发生变化")],
    "chapter"=>vec![("chapter_goal","这一章主要跟着谁，他在本章最想完成什么？","先确定视角和场景目标，不要求预想全文","只说人物和眼前目标即可"),("chapter_choice","什么阻力迫使他在这一章做出选择？","章节需要因选择而发生变化","选择可以很小，但不能完全没有代价"),("chapter_change","这一章结束时，人物、关系或局面和开头相比哪里不同？","确认本章不是原地踏步","暂时不用设计章尾金句或详细动作")],
    "scene"=>vec![("scene_goal","进入这个场景时，谁最想立刻办成什么？","场景需要明确的行动方向","只说当下目标，不用写动作调度"),("scene_resistance","现场什么人或事让这个目标不能顺利完成？","形成可见的对抗或压力","可以是误会、条件、秘密或另一个人的目标"),("scene_outcome","离开这个场景时，至少有什么发生了变化？","决定场景对后文的作用","可以是信息、关系、决定、资源或危险变化")],
    _=>vec![("line_goal","这条故事线主要由谁推动，他想得到什么？","先确认故事线不是只有事件没有人物动力","只说核心人物和目标"),("line_collision","它会和哪条人物关系或主线发生冲突？","让支线与全书产生因果联系","不知道其他故事线时，可以先说它会妨碍谁"),("line_result","这条故事线最终会改变什么？","判断它是否值得保留","可以改变人物、关系、主线条件或读者认识")]
  }};
  let now=chrono::Utc::now().to_rfc3339();
  for (key,question,reason,hint) in questions{db.execute("INSERT INTO outline_questions(id,session_id,semantic_key,question,original_question,reason,answer_hint,priority,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?4,?5,?6,'high','open',?7,?7)",params![Uuid::new_v4().to_string(),session_id,key,question,reason,hint,&now]).map_err(|e|e.to_string())?;}
  Ok(())
}

fn outline_session_data(app:&AppHandle,project_id:&str,artifact_id:&str)->Result<OutlineSessionData,String>{
  let db=database(app)?;
  let (artifact_project,content,metadata_json):(String,String,String)=db.query_row("SELECT project_id,content,metadata_json FROM artifacts WHERE id=?1 AND kind='outline'",[artifact_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).map_err(|_|"没有找到这个大纲节点，请先保存节点".to_string())?;
  if artifact_project!=project_id{return Err("大纲节点不属于当前项目".into());}
  let latest=db.query_row("SELECT id,session_no,status,round_limit,stop_reason FROM outline_sessions WHERE artifact_id=?1 ORDER BY session_no DESC LIMIT 1",[artifact_id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,i64>(1)?,row.get::<_,String>(2)?,row.get::<_,i64>(3)?,row.get::<_,String>(4)?))).ok();
  let (session_id,session_no,status,round_limit,stop_reason)=if let Some(value)=latest{value}else{let id=Uuid::new_v4().to_string();let now=chrono::Utc::now().to_rfc3339();db.execute("INSERT INTO outline_sessions(id,project_id,artifact_id,session_no,status,round_limit,created_at,updated_at) VALUES(?1,?2,?3,1,'active',8,?4,?4)",params![&id,project_id,artifact_id,&now]).map_err(|e|e.to_string())?;(id,1,"active".into(),8,String::new())};
  let node_type=serde_json::from_str::<Value>(&metadata_json).ok().and_then(|value|value.get("nodeType").and_then(Value::as_str).map(str::to_owned)).unwrap_or_else(||"storyline".into());
  seed_outline_questions(&db,&session_id,&node_type,!content.trim().is_empty(),session_no)?;
  let mut message_statement=db.prepare("SELECT id,role,content,payload_json FROM outline_messages WHERE session_id=?1 ORDER BY created_at").map_err(|e|e.to_string())?;
  let messages=message_statement.query_map([&session_id],|row|Ok(Message{id:row.get(0)?,role:row.get(1)?,content:row.get(2)?,payload_json:row.get(3)?})).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  let round_count=messages.iter().filter(|message|message.role=="user").count() as i64;
  let last_turn=messages.iter().rev().find_map(|message|message.payload_json.as_ref().and_then(|payload|serde_json::from_str(payload).ok()));
  let mut question_statement=db.prepare("SELECT id,semantic_key,question,original_question,reason,answer_hint,priority,status,author_answer,ai_understanding,guidance_level,updated_at FROM outline_questions WHERE session_id=?1 ORDER BY CASE status WHEN 'pending_confirmation' THEN 1 WHEN 'open' THEN 2 WHEN 'deferred' THEN 3 WHEN 'resolved' THEN 4 ELSE 5 END,created_at").map_err(|e|e.to_string())?;
  let question_rows=question_statement.query_map([&session_id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,String>(3)?,row.get::<_,String>(4)?,row.get::<_,String>(5)?,row.get::<_,String>(6)?,row.get::<_,String>(7)?,row.get::<_,String>(8)?,row.get::<_,String>(9)?,row.get::<_,i64>(10)?,row.get::<_,String>(11)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  let mut questions=Vec::new();
  for row in question_rows{let mut candidate_statement=db.prepare("SELECT id,question_id,batch_no,title,content,impact,status,feedback FROM outline_candidates WHERE question_id=?1 ORDER BY batch_no DESC,created_at").map_err(|e|e.to_string())?;let candidates=candidate_statement.query_map([&row.0],|candidate|Ok(SettingCandidateData{id:candidate.get(0)?,question_id:candidate.get(1)?,batch_no:candidate.get(2)?,title:candidate.get(3)?,content:candidate.get(4)?,impact:candidate.get(5)?,status:candidate.get(6)?,feedback:candidate.get(7)?})).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;questions.push(SettingQuestionData{id:row.0,semantic_key:row.1,question:row.2,original_question:row.3,reason:row.4,answer_hint:row.5,priority:row.6,status:row.7,author_answer:row.8,ai_understanding:row.9,guidance_level:row.10,candidates,updated_at:row.11});}
  let mut change_statement=db.prepare("SELECT id,title,content,change_kind,status,source_text,reason,conflict_text,updated_at FROM outline_changes WHERE session_id=?1 ORDER BY updated_at DESC").map_err(|e|e.to_string())?;
  let changes=change_statement.query_map([&session_id],|row|Ok(OutlineChange{id:row.get(0)?,title:row.get(1)?,content:row.get(2)?,change_kind:row.get(3)?,status:row.get(4)?,source_text:row.get(5)?,reason:row.get(6)?,conflict_text:cowrite::conflicts::clean_conflict(&row.get::<_,String>(7)?),updated_at:row.get(8)?})).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  let mut snapshot_statement=db.prepare("SELECT id,title,content,created_at FROM outline_snapshots WHERE artifact_id=?1 ORDER BY created_at DESC").map_err(|e|e.to_string())?;
  let snapshots=snapshot_statement.query_map([artifact_id],|row|Ok(OutlineSnapshot{id:row.get(0)?,title:row.get(1)?,content:row.get(2)?,created_at:row.get(3)?})).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  Ok(OutlineSessionData{session_id,artifact_id:artifact_id.into(),session_no,status,round_count,round_limit,stop_reason,messages,questions,changes,snapshots,last_turn})
}

#[tauri::command]
fn load_outline_session(app:AppHandle,project_id:String,artifact_id:String)->Result<OutlineSessionData,String>{outline_session_data(&app,&project_id,&artifact_id)}

#[tauri::command]
async fn generate_outline_starter(app:AppHandle,project_id:String,artifact_id:String,seed:String,variation:String)->Result<Value,String>{
  let session=outline_session_data(&app,&project_id,&artifact_id)?;
  let db=database(&app)?;
  let metadata_json:String=db.query_row("SELECT metadata_json FROM artifacts WHERE id=?1 AND project_id=?2",params![&artifact_id,&project_id],|row|row.get(0)).map_err(|e|e.to_string())?;
  let node_type=serde_json::from_str::<Value>(&metadata_json).ok().and_then(|value|value.get("nodeType").and_then(Value::as_str).map(str::to_owned)).unwrap_or_else(||"storyline".into());
  let level_rule=match node_type.as_str(){
    "book"=>"只写全书层：故事起点、主角总目标、长期阻力、3到6个关键阶段、重大选择与代价、高潮和结局方向。禁止写章节表和场景细节。",
    "volume"=>"只写当前分卷：开局状态、阶段目标、主要阻力、3到5个关键转折、卷末变化、怎样进入下一阶段。禁止规划后续所有分卷和逐章细节。",
    "phase"=>"只写当前剧情阶段：阶段目标、持续阻力、推进过程和清楚的结束条件。阶段长度不绑定章节数；禁止替作者写满后续章节。",
    "chapter"=>"只写当前章节：视角人物、眼前目标、阻力、行动策略、关键选择、代价、章末变化及承接。禁止替作者规划十几章之后。",
    "scene"=>"只写当前场景：进入状态、人物当下目标、现场阻力、行动与反应、场景转折、离场状态。禁止改动上级章节结果和逐句台词。",
    _=>"只写当前故事线：由谁推动、开始状态、为何发生、关键变化、转折、最终影响，以及它会穿过哪些已存在结构节点。禁止把故事线伪装成分卷或章节表。",
  };
  let context=outline_context_bundle(&app,&db,&project_id,&artifact_id,&session)?;
  let prompt=format!("{}\n\n【作者目前能提供的想法】\n{}\n\n【本次变化要求】\n{}",context,if seed.trim().is_empty(){"作者暂时没有额外想法，请严格从已有设定起草"}else{seed.trim()},if variation.trim().is_empty(){"先给一份最稳妥、最贴合现有设定的完整草案"}else{variation.trim()});
  let system=format!(r#"你是中文长篇小说大纲的起始草案设计师。作者现在可能完全没有想法，你要直接给一份可以阅读、批评和修改的完整当前层级草案，而不是只给抽象标签或继续盘问。
【当前层级边界】{}
【硬约束】已确认设定、上级大纲和人物已确认档案不得违背。不得无依据套用背叛、黑化、牺牲、复仇、守护等通用主题。暂定与未解决内容只能作为假设并明确标注。只生成当前层级，不向下越级填满未来。
草案要有清楚因果，每一段都服务于人物目标、阻力、选择、代价或状态变化。basis列出具体承接的设定标题；assumptions列出AI为了连接内容临时补充、但作者尚未确认的内容；decisions列出仍需作者决定的少量高影响事项。sections把草案拆成可单独采纳的3到8段，每段包含title和content。draft是完整Markdown草案。若当前节点是剧情阶段，额外返回stageGoal和exitCondition，分别是AI建议的阶段目标与结束条件；其他层级返回空字符串。
如果上下文很少，也可以起草，但所有AI原创前提必须放进assumptions，不能伪装成作者设定。
只返回JSON：summary,basis,assumptions,decisions,sections,draft,stageGoal,exitCondition。"#,level_rule);
  let mut value=if let Some(provider)=selected_task_provider(&app,&db,"outline")?{let key=credential(&provider.id)?.get_password().map_err(|e|e.to_string())?;let mut result=call_json_helper(&provider,&key,&system,&prompt).await?;result["provider"]=json!(provider.label);result["model"]=json!(provider.model);result}else{let label=outline_node_label(&metadata_json);json!({"summary":format!("这是一个{}空白起始框架。配置模型后会根据已确认设定生成完整草案。",label),"basis":[],"assumptions":["演示模式没有替作者补充剧情前提"],"decisions":["可以先在任意一项写下直觉，再让AI继续整理"],"sections":[{"title":"当前目标","content":"暂未确定"},{"title":"主要阻力","content":"暂未确定"},{"title":"选择与变化","content":"暂未确定"}],"draft":format!("# {}\n\n## 当前目标\n\n暂未确定\n\n## 主要阻力\n\n暂未确定\n\n## 选择与变化\n\n暂未确定",label),"stageGoal":"","exitCondition":"","provider":"演示模式","model":"内置流程"})};
  if value.get("basis").is_none(){value["basis"]=json!([]);}if value.get("assumptions").is_none(){value["assumptions"]=json!([]);}if value.get("decisions").is_none(){value["decisions"]=json!([]);}if value.get("sections").is_none(){value["sections"]=json!([]);}if value.get("stageGoal").is_none(){value["stageGoal"]=json!("");}if value.get("exitCondition").is_none(){value["exitCondition"]=json!("");}
  Ok(value)
}

fn fallback_idea_target(idea: &str) -> &'static str {
  if idea.contains("文风") || idea.contains("语气") || idea.contains("叙述") { "style" }
  else if idea.contains("结局") || idea.contains("结尾") || idea.contains("最终") || idea.contains("最后") { "ending" }
  else if idea.contains("伏笔") || idea.contains("回收") || idea.contains("时间线") { "continuity" }
  else if idea.contains("故事线") || idea.contains("支线") { "storyline" }
  else if idea.contains("场景") || idea.contains("画面") || idea.contains("这一幕") || idea.contains("开场") { "scene" }
  else if idea.contains("章节") || idea.contains("这一章") || idea.contains("第几章") { "chapter" }
  else if idea.contains("阶段") || idea.contains("这一段剧情") { "phase" }
  else if idea.contains("关系") || idea.contains("相爱") || idea.contains("敌对") || idea.contains("朋友") { "relationship" }
  else if idea.contains("主角") || idea.contains("反派") || idea.contains("人物") || idea.contains("角色") { "character" }
  else if idea.contains("世界") || idea.contains("规则") || idea.contains("力量") || idea.contains("序列") || idea.contains("魔法") { "world" }
  else { "plot" }
}

fn valid_idea_target(target: &str) -> bool {
  matches!(target,"character"|"relationship"|"world"|"plot"|"ending"|"style"|"storyline"|"phase"|"chapter"|"scene"|"continuity")
}

#[tauri::command]
async fn classify_idea(app:AppHandle,project_id:String,idea:String)->Result<Value,String>{
  let clean=idea.trim();
  if clean.is_empty(){return Err("先写下突然想到的内容".into());}
  let db=database(&app)?;
  let studio=load_studio(app.clone(),project_id.clone())?;
  let confirmed=studio.memory_items.iter().filter(|item|item.status=="confirmed").take(80).map(|item|format!("- {}：{}",item.title,item.content)).collect::<Vec<_>>().join("\n");
  let outlines={
    let mut statement=db.prepare("SELECT id,title,content,status,metadata_json FROM artifacts WHERE project_id=?1 AND kind='outline' AND status<>'trashed' ORDER BY updated_at DESC LIMIT 50").map_err(|e|e.to_string())?;
    let rows=statement.query_map([&project_id],|row|Ok(format!("- id={}｜{}｜{}｜元数据={}\n{}",row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(3)?,row.get::<_,String>(4)?,row.get::<_,String>(2)?)))
      .map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    rows.join("\n")
  };
  let prompt=format!("【作者的新想法】\n{}\n\n【已确认设定】\n{}\n\n【现有大纲节点】\n{}",clean,if confirmed.is_empty(){"暂无"}else{&confirmed},if outlines.is_empty(){"暂无"}else{&outlines});
  let system=r#"你是小说项目的灵感整理员。作者会随时丢进来一句还没有归属的新想法。你只判断它现在最适合放在哪里，不把它升级成正式设定，也不替作者扩写未来剧情。
targetType只能是：character（人物）、relationship（人物关系）、world（世界规则）、plot（剧情方向）、ending（结局方向）、style（文风）、storyline（故事线）、phase（剧情阶段）、chapter（章节大纲）、scene（场景想法）、continuity（伏笔或时间事实）。
优先根据想法本身归类；如果同时适合多处，选择当前最直接、最少推断的一处。relatedSourceId只有在现有大纲中能明确找到承接节点时填写，否则返回空字符串。content忠实整理作者原意，不新增事实。只返回JSON：understanding,targetType,title,content,reason,relatedSourceId。"#;
  let fallback=||{
    let target=fallback_idea_target(clean);
    let short=clean.chars().take(18).collect::<String>();
    json!({"understanding":format!("先完整保留这条想法，再由作者确认归属：{}",clean),"targetType":target,"title":if short.is_empty(){"新灵感".into()}else{short},"content":clean,"reason":"根据这句话最直接涉及的内容进行初步归类；作者可以随时改到别处。","relatedSourceId":"","provider":"演示模式","model":"内置归类"})
  };
  let mut value=if let Some(provider)=selected_task_provider(&app,&db,"outline")?{
    let key=credential(&provider.id)?.get_password().map_err(|e|e.to_string())?;
    let mut result=call_json_helper(&provider,&key,system,&prompt).await?;
    result["provider"]=json!(provider.label);result["model"]=json!(provider.model);result
  }else{fallback()};
  let target=value.get("targetType").or_else(||value.get("target_type")).and_then(Value::as_str).unwrap_or("").to_string();
  value["targetType"]=json!(if valid_idea_target(&target){target.as_str()}else{fallback_idea_target(clean)});
  if value.get("title").and_then(Value::as_str).unwrap_or("").trim().is_empty(){value["title"]=json!(clean.chars().take(18).collect::<String>());}
  if value.get("content").and_then(Value::as_str).unwrap_or("").trim().is_empty(){value["content"]=json!(clean);}
  if value.get("relatedSourceId").is_none(){value["relatedSourceId"]=json!(value.get("related_source_id").and_then(Value::as_str).unwrap_or(""));}
  Ok(value)
}

#[tauri::command]
fn save_idea_placement(app:AppHandle,project_id:String,idea:String,target_type:String,title:String,content:String,parent_id:String)->Result<Value,String>{
  if !valid_idea_target(&target_type){return Err("这个归属位置暂不支持".into());}
  let clean_content=if content.trim().is_empty(){idea.trim()}else{content.trim()};
  if clean_content.is_empty(){return Err("没有可保存的灵感内容".into());}
  let clean_title=if title.trim().is_empty(){clean_content.chars().take(18).collect::<String>()}else{title.trim().into()};
  let memory_category=match target_type.as_str(){"character"=>Some("character"),"relationship"=>Some("relationship"),"world"=>Some("world"),"plot"=>Some("plot"),"ending"=>Some("ending"),"style"=>Some("style"),_=>None};
  if let Some(category)=memory_category{
    let db=database(&app)?;
    let op=json!({"title":clean_title,"content":clean_content,"status":"provisional","category":category,"sourceText":idea.trim(),"reason":"作者在灵感收集箱确认归属；尚未升级为正式设定"});
    let item=persist_memory_op(&db,&project_id,&op,idea.trim())?.ok_or("没有生成可保存的灵感条目")?;
    record_creation_event(&db,&project_id,"idea_placed",&item.title,&item.content,"memory",&item.id,&item.status,&json!({"targetType":target_type,"category":category}).to_string())?;
    return Ok(json!({"sourceId":item.id,"sourceKind":"memory","title":item.title,"status":item.status}));
  }
  let (kind,node_type)=if target_type=="continuity"{("continuity","")}else{("outline",target_type.as_str())};
  let artifact=save_artifact(app.clone(),Artifact{id:String::new(),project_id:project_id.clone(),kind:kind.into(),title:clean_title.clone(),content:clean_content.into(),status:"provisional".into(),metadata_json:json!({"nodeType":node_type,"parentId":parent_id,"ideaInbox":true,"originalIdea":idea.trim(),"characterIds":[],"storylineIds":[]}).to_string(),updated_at:String::new()})?;
  let db=database(&app)?;
  record_creation_event(&db,&project_id,"idea_placed",&artifact.title,&artifact.content,&artifact.kind,&artifact.id,&artifact.status,&artifact.metadata_json)?;
  Ok(json!({"sourceId":artifact.id,"sourceKind":artifact.kind,"title":artifact.title,"status":artifact.status}))
}

fn starter_pack_node(pack:&Value,key:&str,fallback_title:&str,fallback_content:&str)->(String,String){
  let node=pack.get(key).unwrap_or(&Value::Null);
  let title=node.get("title").and_then(Value::as_str).filter(|value|!value.trim().is_empty()).unwrap_or(fallback_title).trim().to_string();
  let content=node.get("content").and_then(Value::as_str).filter(|value|!value.trim().is_empty()).unwrap_or(fallback_content).trim().to_string();
  (title,content)
}

#[tauri::command]
async fn generate_story_starter_pack(app:AppHandle,project_id:String,seed:String,variation:String)->Result<Value,String>{
  let studio=load_studio(app.clone(),project_id.clone())?;
  let db=database(&app)?;
  let confirmed=studio.memory_items.iter().filter(|item|item.status=="confirmed").take(100).map(|item|format!("- {}：{}",item.title,item.content)).collect::<Vec<_>>().join("\n");
  let existing={
    let mut statement=db.prepare("SELECT title,content,status,metadata_json FROM artifacts WHERE project_id=?1 AND kind='outline' AND status<>'trashed' ORDER BY updated_at DESC LIMIT 60").map_err(|e|e.to_string())?;
    let rows=statement.query_map([&project_id],|row|Ok(format!("- {}｜{}｜{}\n{}",row.get::<_,String>(0)?,row.get::<_,String>(2)?,row.get::<_,String>(3)?,row.get::<_,String>(1)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    rows.join("\n")
  };
  let prompt=format!("【项目故事种子】\n{}\n\n【作者额外直觉】\n{}\n\n【已确认设定】\n{}\n\n【已有大纲，禁止覆盖】\n{}\n\n【本次改写要求】\n{}",studio.project.initial_idea,if seed.trim().is_empty(){"没有额外想法"}else{seed.trim()},if confirmed.is_empty(){"暂无"}else{&confirmed},if existing.is_empty(){"暂无"}else{&existing},if variation.trim().is_empty(){"生成一条最贴合已有内容、内部因果统一的示范链"}else{variation.trim()});
  let system=r#"你是中文长篇小说的起步架构师。作者可能只有一个人物、爽点、画面，甚至完全没有想法。请直接生成一条纵向贯通、可以被作者批评和改写的示范链，不要给三个互相竞争的方向。
示范链必须包含：全书骨架、第一卷承接、第一剧情阶段、核心故事线、第一章大纲、开场场景。它们必须上下承接：场景服务章节，章节推进阶段，阶段服务第一卷，第一卷服务全书；故事线明确穿过阶段、章节和场景。
已确认设定是硬约束。不得无依据套用背叛、黑化、牺牲、复仇、守护等通用主题。AI原创内容全部列入assumptions，不得伪装成作者决定。每一层只写够开始创作的内容，不预先填满全书未来细节。
每个节点返回title与content；phase额外返回stageGoal与exitCondition。storyline内容需说明开始、推进、转折方向与未来回收，但不要写死所有细节。返回summary、basis、assumptions、decisions，以及book、volume、phase、storyline、chapter、scene六个对象。只返回JSON。"#;
  let mut value=if let Some(provider)=selected_task_provider(&app,&db,"outline")?{
    let key=credential(&provider.id)?.get_password().map_err(|e|e.to_string())?;
    let mut result=call_json_helper(&provider,&key,system,&prompt).await?;
    result["provider"]=json!(provider.label);result["model"]=json!(provider.model);result
  }else{
    json!({"summary":"先建立一条可修改的纵向示范链；当前为演示模式，不会擅自补写具体情节。","basis":[],"assumptions":["演示模式只提供结构占位，所有内容仍需作者补充"],"decisions":["可以从最有感觉的一层开始修改"],"book":{"title":"全书骨架 · AI示范","content":"主角总目标、长期阻力、关键选择与结局方向暂未确定。"},"volume":{"title":"第一卷 · AI示范","content":"第一卷要让主角从初始状态进入第一个不可逆选择。"},"phase":{"title":"第一阶段 · AI示范","content":"围绕一个明确目标推进，达到结束条件后再进入下一阶段。","stageGoal":"让主角面对并做出第一个会改变处境的选择","exitCondition":"主角承担选择造成的结果，故事进入新状态"},"storyline":{"title":"核心故事线 · AI示范","content":"从开场出现，在第一阶段持续推进，并在阶段结束时产生一次明确变化。"},"chapter":{"title":"第1章 · AI示范","content":"建立视角、眼前目标和阻力，以一个改变处境的行动收束。"},"scene":{"title":"开场场景 · AI示范","content":"从主角正在做的一件具体事情开始，让异常或冲突进入现场。"},"provider":"演示模式","model":"内置流程"})
  };
  for key in ["basis","assumptions","decisions"]{if value.get(key).and_then(Value::as_array).is_none(){value[key]=json!([]);}}
  let defaults=[("book","全书骨架 · AI示范","等待作者补充全书方向。"),("volume","第一卷 · AI示范","等待作者补充第一卷变化。"),("phase","第一阶段 · AI示范","等待作者补充阶段目标与结束条件。"),("storyline","核心故事线 · AI示范","等待作者补充故事线。"),("chapter","第1章 · AI示范","等待作者补充第一章。"),("scene","开场场景 · AI示范","等待作者补充开场。")];
  for (key,title,content) in defaults{if !value.get(key).map(Value::is_object).unwrap_or(false){value[key]=json!({"title":title,"content":content});}}
  Ok(value)
}

fn insert_starter_outline(tx:&rusqlite::Transaction<'_>,project_id:&str,node_type:&str,parent_id:&str,base_title:&str,content:&str,extra:Value,pack_suffix:&str,now:&str)->Result<(String,String),String>{
  let exists:i64=tx.query_row("SELECT COUNT(*) FROM artifacts WHERE project_id=?1 AND kind='outline' AND title=?2 AND status<>'trashed'",params![project_id,base_title],|row|row.get(0)).unwrap_or(0);
  let title=if exists>0{format!("{} · AI示范 {}",base_title,pack_suffix)}else{base_title.into()};
  let id=Uuid::new_v4().to_string();
  let mut metadata=json!({"nodeType":node_type,"parentId":parent_id,"characterIds":[],"storylineIds":[],"starterPack":true});
  if let (Some(target),Some(source))=(metadata.as_object_mut(),extra.as_object()){for (key,value) in source{target.insert(key.clone(),value.clone());}}
  tx.execute("INSERT INTO artifacts(id,project_id,kind,title,content,status,metadata_json,created_at,updated_at) VALUES(?1,?2,'outline',?3,?4,'provisional',?5,?6,?6)",params![&id,project_id,&title,content,metadata.to_string(),now]).map_err(|e|e.to_string())?;
  Ok((id,title))
}

#[tauri::command]
fn adopt_story_starter_pack(app:AppHandle,project_id:String,pack:Value)->Result<Vec<Artifact>,String>{
  let (book_title,book_content)=starter_pack_node(&pack,"book","全书骨架 · AI示范","等待作者补充全书方向。");
  let (volume_title,volume_content)=starter_pack_node(&pack,"volume","第一卷 · AI示范","等待作者补充第一卷变化。");
  let (phase_title,phase_content)=starter_pack_node(&pack,"phase","第一阶段 · AI示范","等待作者补充剧情阶段。");
  let (line_title,line_content)=starter_pack_node(&pack,"storyline","核心故事线 · AI示范","等待作者补充核心故事线。");
  let (chapter_title,chapter_content)=starter_pack_node(&pack,"chapter","第1章 · AI示范","等待作者补充第一章。");
  let (scene_title,scene_content)=starter_pack_node(&pack,"scene","开场场景 · AI示范","等待作者补充开场。");
  let mut db=database(&app)?;
  let tx=db.transaction().map_err(|e|e.to_string())?;
  let now=chrono::Utc::now().to_rfc3339();
  let pack_id=Uuid::new_v4().to_string();let suffix=&pack_id[..4];
  let (book_id,_)=insert_starter_outline(&tx,&project_id,"book","",&book_title,&book_content,json!({"starterPackId":pack_id}),suffix,&now)?;
  let (volume_id,_)=insert_starter_outline(&tx,&project_id,"volume",&book_id,&volume_title,&volume_content,json!({"starterPackId":pack_id}),suffix,&now)?;
  let phase_node=pack.get("phase").unwrap_or(&Value::Null);
  let stage_goal=phase_node.get("stageGoal").or_else(||phase_node.get("stage_goal")).and_then(Value::as_str).unwrap_or("");
  let exit_condition=phase_node.get("exitCondition").or_else(||phase_node.get("exit_condition")).and_then(Value::as_str).unwrap_or("");
  let (phase_id,_)=insert_starter_outline(&tx,&project_id,"phase",&volume_id,&phase_title,&phase_content,json!({"starterPackId":pack_id,"stageGoal":stage_goal,"exitCondition":exit_condition}),suffix,&now)?;
  let (chapter_id,_)=insert_starter_outline(&tx,&project_id,"chapter",&phase_id,&chapter_title,&chapter_content,json!({"starterPackId":pack_id}),suffix,&now)?;
  let (scene_id,_)=insert_starter_outline(&tx,&project_id,"scene",&chapter_id,&scene_title,&scene_content,json!({"starterPackId":pack_id}),suffix,&now)?;
  let beats=json!([
    {"id":Uuid::new_v4().to_string(),"positionId":phase_id,"beatType":"appear","planStatus":"planned","summary":"核心故事线在第一阶段进入故事"},
    {"id":Uuid::new_v4().to_string(),"positionId":chapter_id,"beatType":"progress","planStatus":"planned","summary":"第一章推动故事线发生第一次可见变化"},
    {"id":Uuid::new_v4().to_string(),"positionId":scene_id,"beatType":"progress","planStatus":"planned","summary":"开场场景呈现故事线的第一个具体信号"}
  ]);
  let (line_id,_)=insert_starter_outline(&tx,&project_id,"storyline",&book_id,&line_title,&line_content,json!({"starterPackId":pack_id,"lineBeats":beats}),suffix,&now)?;
  for linked_id in [&phase_id,&chapter_id,&scene_id]{
    let raw:String=tx.query_row("SELECT metadata_json FROM artifacts WHERE id=?1",[linked_id],|row|row.get(0)).map_err(|e|e.to_string())?;
    let mut metadata:Value=serde_json::from_str(&raw).unwrap_or_else(|_|json!({}));
    metadata["storylineIds"]=json!([&line_id]);
    tx.execute("UPDATE artifacts SET metadata_json=?2 WHERE id=?1",params![linked_id,metadata.to_string()]).map_err(|e|e.to_string())?;
  }
  tx.execute("UPDATE projects SET updated_at=?2 WHERE id=?1",params![&project_id,&now]).map_err(|e|e.to_string())?;
  tx.commit().map_err(|e|e.to_string())?;
  record_creation_event(&db,&project_id,"starter_pack_adopted","AI起步示范链",pack.get("summary").and_then(Value::as_str).unwrap_or("已建立一条从全书到开场的示范链"),"outline",&pack_id,"provisional",&json!({"bookId":book_id,"volumeId":volume_id,"phaseId":phase_id,"storylineId":line_id,"chapterId":chapter_id,"sceneId":scene_id}).to_string())?;
  list_artifacts(app,project_id,Some("outline".into()))
}

fn question_text_similar(left:&str,right:&str)->bool{
  let normalize=|value:&str|value.chars().filter(|ch|ch.is_alphanumeric()).collect::<String>();
  let a=normalize(left);let b=normalize(right);if a.chars().count()<5||b.chars().count()<5{return false;}if a.contains(&b)||b.contains(&a){return true;}
  let grams=|value:&str|{let chars=value.chars().collect::<Vec<_>>();chars.windows(2).map(|pair|pair.iter().collect::<String>()).collect::<std::collections::HashSet<_>>()};
  let ga=grams(&a);let gb=grams(&b);let intersection=ga.intersection(&gb).count() as f64;let union=ga.union(&gb).count() as f64;union>0.0&&intersection/union>=0.58
}

fn sync_outline_questions(db:&Connection,session_id:&str,turn:&Value)->Result<(),String>{
  let now=chrono::Utc::now().to_rfc3339();
  let artifact_id:String=db.query_row("SELECT artifact_id FROM outline_sessions WHERE id=?1",[session_id],|row|row.get(0)).map_err(|e|e.to_string())?;
  let mut history_statement=db.prepare("SELECT oq.semantic_key,oq.question,oq.author_answer,oq.ai_understanding FROM outline_questions oq JOIN outline_sessions os ON os.id=oq.session_id WHERE os.artifact_id=?1 AND oq.session_id<>?2 AND oq.status IN ('resolved','deferred','pending_confirmation') ORDER BY oq.updated_at DESC LIMIT 120").map_err(|e|e.to_string())?;
  let historical=history_statement.query_map(params![&artifact_id,session_id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,String>(3)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
  for (index,item) in turn.get("questions").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().take(5).enumerate(){
    let question=item.get("question").and_then(Value::as_str).unwrap_or("").trim();if question.is_empty(){continue;}
    let key=item.get("semanticKey").or_else(||item.get("semantic_key")).and_then(Value::as_str).filter(|value|!value.trim().is_empty()).map(str::to_owned).unwrap_or_else(||format!("round_question_{}",index+1));
    let duplicate:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM outline_questions WHERE session_id=?1 AND semantic_key<>?2 AND (trim(question)=?3 OR trim(original_question)=?3))",params![session_id,&key,question],|r|r.get(0)).map_err(|e|e.to_string())?;
    if duplicate{continue;}
    let existing=db.query_row("SELECT id,status FROM outline_questions WHERE session_id=?1 AND semantic_key=?2",params![session_id,&key],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?))).ok();
    if let Some((id,status))=existing{if matches!(status.as_str(),"resolved"|"deferred"|"pending_confirmation"){continue;}db.execute("UPDATE outline_questions SET question=?3,reason=?4,answer_hint=?5,priority=?6,status='open',updated_at=?7 WHERE id=?1 AND session_id=?2",params![id,session_id,question,item.get("reason").and_then(Value::as_str).unwrap_or(""),item.get("answerHint").or_else(||item.get("answer_hint")).and_then(Value::as_str).unwrap_or("可以直接用自己的话回答"),item.get("priority").and_then(Value::as_str).unwrap_or("medium"),&now]).map_err(|e|e.to_string())?;}else if let Some((_,past_question,past_answer,past_understanding))=historical.iter().find(|row|row.0==key||question_text_similar(&row.1,question)).filter(|row|!row.2.trim().is_empty()){let understanding=if past_understanding.trim().is_empty(){past_answer}else{past_understanding};db.execute("INSERT INTO outline_questions(id,session_id,semantic_key,question,original_question,reason,answer_hint,priority,status,author_answer,ai_understanding,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,'pending_confirmation',?9,?10,?11,?11)",params![Uuid::new_v4().to_string(),session_id,key,format!("这个问题以前回答过：{}",past_question),question,format!("检测到与历史问题相似。过去回答是：{}。请确认继续沿用，或选择需要补充。",past_answer),"沿用旧答案，或选择‘需要补充’后修改",item.get("priority").and_then(Value::as_str).unwrap_or("medium"),past_answer,understanding,&now]).map_err(|e|e.to_string())?;}else{db.execute("INSERT INTO outline_questions(id,session_id,semantic_key,question,original_question,reason,answer_hint,priority,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?4,?5,?6,?7,'open',?8,?8)",params![Uuid::new_v4().to_string(),session_id,key,question,item.get("reason").and_then(Value::as_str).unwrap_or(""),item.get("answerHint").or_else(||item.get("answer_hint")).and_then(Value::as_str).unwrap_or("可以直接用自己的话回答"),item.get("priority").and_then(Value::as_str).unwrap_or("medium"),&now]).map_err(|e|e.to_string())?;}
  }
  Ok(())
}

fn persist_outline_changes(db:&Connection,session_id:&str,turn:&Value,fallback:&str)->Result<(),String>{
  let mut items=turn.get("changes").and_then(Value::as_array).cloned().unwrap_or_default();
  if items.is_empty()&&!fallback.trim().is_empty(){items.push(json!({"title":"作者本轮补充","content":fallback,"changeKind":"add","reason":"模型未返回结构化提取，已完整保留作者原话"}));}
  let now=chrono::Utc::now().to_rfc3339();
  for item in items{let title=item.get("title").and_then(Value::as_str).unwrap_or("").trim();let content=item.get("content").and_then(Value::as_str).unwrap_or("").trim();if title.is_empty()||content.is_empty(){continue;}let specified=item.get("changeId").and_then(Value::as_str).unwrap_or("");let by_id=if specified.is_empty(){None}else{db.query_row("SELECT id FROM outline_changes WHERE id=?1 AND session_id=?2 AND status IN ('pending','deferred')",params![specified,session_id],|r|r.get::<_,String>(0)).ok()};if !specified.is_empty()&&by_id.is_none(){return Err("模型引用的问题不属于当前待处理记录，未新增替代条目".into());}let existing=by_id.or_else(||db.query_row("SELECT id FROM outline_changes WHERE session_id=?1 AND title=?2 AND status IN ('pending','deferred') ORDER BY updated_at DESC LIMIT 1",params![session_id,title],|row|row.get::<_,String>(0)).ok());let id=existing.unwrap_or_else(||Uuid::new_v4().to_string());db.execute("INSERT INTO outline_changes(id,session_id,title,content,change_kind,status,source_text,reason,conflict_text,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,'pending',?6,?7,?8,?9,?9) ON CONFLICT(id) DO UPDATE SET title=excluded.title,content=excluded.content,change_kind=excluded.change_kind,source_text=excluded.source_text,reason=excluded.reason,conflict_text=excluded.conflict_text,updated_at=excluded.updated_at",params![id,session_id,title,content,item.get("changeKind").or_else(||item.get("change_kind")).and_then(Value::as_str).unwrap_or("add"),item.get("sourceText").or_else(||item.get("source_text")).and_then(Value::as_str).unwrap_or(fallback),item.get("reason").and_then(Value::as_str).unwrap_or(""),cowrite::conflicts::clean_conflict(item.get("conflict").or_else(||item.get("conflictText")).and_then(Value::as_str).unwrap_or("")),&now]).map_err(|e|e.to_string())?;}
  Ok(())
}

#[tauri::command]
async fn generate_outline_turn(app:AppHandle,project_id:String,artifact_id:String,answers:Vec<SettingAnswerInput>,content:String)->Result<OutlineSessionData,String>{
  let session=outline_session_data(&app,&project_id,&artifact_id)?;
  if session.status!="active"||session.round_count>=session.round_limit{return Err("本次讨论已进入集中审阅；请先审阅，或开启新的补充讨论".into());}
  if answers.is_empty()&&content.trim().is_empty(){return Err("请至少回答一个问题，或写下你想补充的内容".into());}
  let db=database(&app)?;let now=chrono::Utc::now().to_rfc3339();let mut submitted=Vec::new();
  for answer in &answers{let clean=answer.answer.trim();if clean.is_empty(){continue;}let question=db.query_row("SELECT question FROM outline_questions WHERE id=?1 AND session_id=?2",params![&answer.question_id,&session.session_id],|row|row.get::<_,String>(0)).map_err(|e|e.to_string())?;db.execute("UPDATE outline_questions SET status='pending_confirmation',author_answer=?3,ai_understanding='',updated_at=?4 WHERE id=?1 AND session_id=?2",params![&answer.question_id,&session.session_id,clean,&now]).map_err(|e|e.to_string())?;submitted.push(format!("问题ID={}：{}\n作者回答：{}",answer.question_id,question,clean));}
  if !content.trim().is_empty(){submitted.push(format!("自由补充：{}",content.trim()));}
  let author_message=submitted.join("\n\n");
  db.execute("INSERT INTO outline_messages(id,session_id,role,content,created_at) VALUES(?1,?2,'user',?3,?4)",params![Uuid::new_v4().to_string(),&session.session_id,&author_message,&now]).map_err(|e|e.to_string())?;
  let current_content:String=db.query_row("SELECT content FROM artifacts WHERE id=?1",[&artifact_id],|row|row.get(0)).map_err(|e|e.to_string())?;
  let context_bundle=outline_context_bundle(&app,&db,&project_id,&artifact_id,&session)?;
  let prompt=format!("{}\n\n【本轮作者提交】\n{}",context_bundle,author_message);
  let system=r#"你是中文长篇小说的大纲共创编辑和记录员。你只处理作者当前选中的一个大纲节点，不强迫作者从全书依次细化到分卷、章节或场景。
每轮同时完成：准确理解作者；逐项提取新增、修改、删除、暂缓和冲突；检查人物目标—阻力—选择—代价—变化—下一事件的因果；汇总当前需要作者回答的所有关键问题；生成一份可以继续编辑的完整工作草稿建议。已确认设定是硬约束，尤其不得把主角已确认的价值观、行动原则、核心目标和人物关系改写成相反方向。暂定与未解决内容只能标注为参考。
问题账本中resolved和deferred的问题不得用换词方式重问。历史讨论中已回答的问题也不得重新包装；若新情况确实要求修改旧答案，必须复用历史semanticKey，系统会先让作者确认是沿用还是修改。作者本轮回答过的问题只返回answerConfirmations供作者确认理解。问题必须是普通中文，一看就懂；只问当前层级现在必须知道的内容，不问下一层级或正文才需要的细节。一次最多给5个彼此相关的关键问题。如果当前层已足够，不要制造新问题。
作者说不知道时，把问题缩小到一次选择、一次变化或一个直觉；只有作者要求方案时才给方向。不得把AI推测当作作者决定。
changes每项字段为changeId,title,content,changeKind(add/update/remove/defer),sourceText,reason,conflict。对已有待处理问题的补充必须复用changeId，不因换标题另建一条；无冲突时conflict必须为空字符串，不填写“无”或一般提醒。正在讨论的同一个矛盾只更新原条目，尚未决定的问题放questions，不冒充冲突。draftRevision是基于当前草稿和本轮讨论形成的完整Markdown建议稿；它只是候选，不自动覆盖。readinessScore为0到100，sectionReady表示当前层级是否足以继续写作。只返回JSON：understanding,answerConfirmations,questions,changes,draftRevision,sectionReady,readinessScore,readyReason,conflicts。"#;
  let selected=selected_task_provider(&app,&db,"outline")?;
  let mut turn=if let Some(provider)=selected{let key=credential(&provider.id)?.get_password().map_err(|e|e.to_string())?;let mut value=call_json_helper(&provider,&key,system,&prompt).await?;value["provider"]=json!(provider.label);value["model"]=json!(provider.model);value}else{json!({"understanding":format!("已完整保存本轮大纲想法：{}",author_message),"answerConfirmations":[],"questions":[],"changes":[{"title":"作者本轮补充","content":author_message,"changeKind":"add","sourceText":author_message,"reason":"演示模式先完整保存作者原话","conflict":""}],"draftRevision":if current_content.trim().is_empty(){author_message.clone()}else{format!("{}\n\n## 本轮补充\n\n{}",current_content,author_message)},"sectionReady":false,"readinessScore":25,"readyReason":"配置模型后可进行完整因果检查","conflicts":[],"provider":"演示模式","model":"内置流程"})};
  if turn.get("questions").is_none(){turn["questions"]=json!([]);}if turn.get("changes").is_none(){turn["changes"]=json!([]);}if turn.get("answerConfirmations").is_none(){turn["answerConfirmations"]=json!([]);}
  let confirmations=turn.get("answerConfirmations").and_then(Value::as_array).cloned().unwrap_or_default();
  for answer in &answers{let understanding=confirmations.iter().find(|item|item.get("questionId").or_else(||item.get("question_id")).and_then(Value::as_str)==Some(answer.question_id.as_str())).and_then(|item|item.get("understanding")).and_then(Value::as_str).unwrap_or(answer.answer.trim());db.execute("UPDATE outline_questions SET ai_understanding=?3,updated_at=?4 WHERE id=?1 AND session_id=?2",params![&answer.question_id,&session.session_id,understanding,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;}
  sync_outline_questions(&db,&session.session_id,&turn)?;persist_outline_changes(&db,&session.session_id,&turn,&author_message)?;
  let next_round=session.round_count+1;let hard_limit=next_round>=session.round_limit;turn["roundCount"]=json!(next_round);turn["roundLimit"]=json!(session.round_limit);turn["reviewRequired"]=json!(hard_limit);
  db.execute("INSERT INTO outline_messages(id,session_id,role,content,payload_json,created_at) VALUES(?1,?2,'assistant',?3,?4,?5)",params![Uuid::new_v4().to_string(),&session.session_id,turn.get("understanding").and_then(Value::as_str).unwrap_or(""),turn.to_string(),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
  if hard_limit{db.execute("UPDATE outline_sessions SET status='review',stop_reason='达到8轮讨论上限，请集中审阅当前节点',updated_at=?2 WHERE id=?1",params![&session.session_id,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;}
  outline_session_data(&app,&project_id,&artifact_id)
}

#[tauri::command]
fn update_outline_question_status(app:AppHandle,project_id:String,artifact_id:String,question_id:String,action:String)->Result<OutlineSessionData,String>{let session=outline_session_data(&app,&project_id,&artifact_id)?;let status=match action.as_str(){"confirm"=>"resolved","clarify"|"reopen"=>"open","defer"=>"deferred",_=>return Err("未知的问题操作".into())};let db=database(&app)?;db.execute("UPDATE outline_questions SET status=?3,updated_at=?4 WHERE id=?1 AND session_id=?2",params![question_id,&session.session_id,status,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;outline_session_data(&app,&project_id,&artifact_id)}

#[tauri::command]
async fn rephrase_outline_question(app:AppHandle,project_id:String,artifact_id:String,question_id:String)->Result<OutlineSessionData,String>{let session=outline_session_data(&app,&project_id,&artifact_id)?;let db=database(&app)?;let (question,reason,hint):(String,String,String)=db.query_row("SELECT question,reason,answer_hint FROM outline_questions WHERE id=?1 AND session_id=?2",params![&question_id,&session.session_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).map_err(|e|e.to_string())?;let value=if let Some(provider)=selected_task_provider(&app,&db,"outline")?{let key=credential(&provider.id)?.get_password().map_err(|e|e.to_string())?;call_json_helper(&provider,&key,"把大纲问题改写成普通作者一看就懂的口语。含义不变，不增加问题，不引入新设定。只返回JSON：question,reason,answerHint。",&format!("原问题：{}\n为什么问：{}\n回答提示：{}",question,reason,hint)).await?}else{json!({"question":format!("简单说：{}",question),"reason":reason,"answerHint":hint})};db.execute("UPDATE outline_questions SET question=?3,reason=?4,answer_hint=?5,updated_at=?6 WHERE id=?1 AND session_id=?2",params![question_id,&session.session_id,value.get("question").and_then(Value::as_str).unwrap_or(&question),value.get("reason").and_then(Value::as_str).unwrap_or(&reason),value.get("answerHint").and_then(Value::as_str).unwrap_or(&hint),chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;outline_session_data(&app,&project_id,&artifact_id)}

#[tauri::command]
async fn generate_outline_candidates(app:AppHandle,project_id:String,artifact_id:String,question_id:String,feedback:String)->Result<OutlineSessionData,String>{
  let session=outline_session_data(&app,&project_id,&artifact_id)?;
  if session.status!="active"{return Err("请先返回讨论再生成方向".into());}
  let db=database(&app)?;
  let (question,reason):(String,String)=db.query_row("SELECT question,reason FROM outline_questions WHERE id=?1 AND session_id=?2",params![&question_id,&session.session_id],|row|Ok((row.get(0)?,row.get(1)?))).map_err(|e|e.to_string())?;
  let batch:i64=db.query_row("SELECT COALESCE(MAX(batch_no),0)+1 FROM outline_candidates WHERE question_id=?1",[&question_id],|row|row.get(0)).unwrap_or(1);
  let previous=db.prepare("SELECT title,content,status,feedback FROM outline_candidates WHERE question_id=?1").and_then(|mut statement|statement.query_map([&question_id],|row|Ok(format!("- [{}] {}：{}；作者反馈：{}",row.get::<_,String>(2)?,row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(3)?)))?.collect::<Result<Vec<_>,_>>()).map_err(|e|e.to_string())?.join("\n");
  let context=outline_context_bundle(&app,&db,&project_id,&artifact_id,&session)?;
  let prompt=format!("{}\n\n【当前需要方向的问题】\n{}\n为什么现在问：{}\n\n【作者对上一批的反馈】\n{}\n\n【过去已经生成、采用或否决的方向】\n{}",context,question,reason,if feedback.trim().is_empty(){"暂无"}else{feedback.trim()},if previous.is_empty(){"暂无"}else{&previous});
  let system=r#"你是中文长篇小说的大纲方向设计师。你必须先阅读全部项目上下文，再给2到3个只向外推进一步、彼此实质不同的方向。
【最高优先级】已确认设定是硬约束。不得为了制造戏剧性而反转主角已确认的价值观、正义判断、行动原则、核心目标或已确定关系；不得无依据套用“背叛、黑化、牺牲、复仇、守护”等通用主题。暂定和未解决内容只能作为待确认参考。
每个方向必须能指出它承接的具体设定标题或当前大纲内容；没有明确依据的方向不要生成。必须检查它是否与当前节点、上级大纲、同级节点、相关人物档案和已确认世界规则冲突。若存在不可共存的硬冲突，hardConflict=true；这种方向只用于后端拦截，不得包装成推荐。可解决的软冲突写入conflicts。
响应作者反馈，不重复已否决方向，不替作者作决定。如果上下文不足以产生可靠方向，candidates返回空数组，并在clarification说明还缺哪一项作者信息。
只返回JSON：candidates,clarification。candidates每项必须包含title,content,basis（具体设定标题或大纲依据数组）,impact（对后续的影响和风险）,conflicts（冲突数组）,hardConflict（布尔值）。"#;
  let value=if let Some(provider)=selected_task_provider(&app,&db,"outline")?{let key=credential(&provider.id)?.get_password().map_err(|e|e.to_string())?;call_json_helper(&provider,&key,system,&prompt).await?}else{json!({"candidates":[],"clarification":"当前处于演示模式，无法可靠读取设定后生成方向；请配置模型或直接写下你的直觉。"})};
  db.execute("UPDATE outline_candidates SET status='rejected',feedback=?2 WHERE question_id=?1 AND status='active'",params![&question_id,feedback.trim()]).map_err(|e|e.to_string())?;
  for candidate in value.get("candidates").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().take(3){
    let title=candidate.get("title").and_then(Value::as_str).unwrap_or("方向").trim();
    let content=candidate.get("content").and_then(Value::as_str).unwrap_or("").trim();
    if title.is_empty()||content.is_empty(){continue;}
    let basis=candidate.get("basis").and_then(Value::as_array).map(|items|items.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("、")).unwrap_or_default();
    let conflicts=candidate.get("conflicts").and_then(Value::as_array).map(|items|items.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("；")).unwrap_or_default();
    let hard=candidate.get("hardConflict").or_else(||candidate.get("hard_conflict")).and_then(Value::as_bool).unwrap_or(false);
    let impact=format!("设定依据：{}；影响与风险：{}{}",if basis.is_empty(){"模型未注明具体依据"}else{&basis},candidate.get("impact").and_then(Value::as_str).unwrap_or("未说明"),if conflicts.is_empty(){String::new()}else{format!("；冲突提醒：{}",conflicts)});
    db.execute("INSERT INTO outline_candidates(id,question_id,batch_no,title,content,impact,status,feedback,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,'',?8)",params![Uuid::new_v4().to_string(),&question_id,batch,title,content,impact,if hard{"blocked"}else{"active"},chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
  }
  outline_session_data(&app,&project_id,&artifact_id)
}

#[tauri::command]
fn adopt_outline_candidate(app:AppHandle,project_id:String,artifact_id:String,candidate_id:String,modification:String)->Result<OutlineSessionData,String>{let session=outline_session_data(&app,&project_id,&artifact_id)?;let db=database(&app)?;let (question_id,title,content,impact):(String,String,String,String)=db.query_row("SELECT question_id,title,content,impact FROM outline_candidates WHERE id=?1",[&candidate_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?))).map_err(|e|e.to_string())?;let final_content=if modification.trim().is_empty(){content}else{format!("{}\n作者修改：{}",content,modification.trim())};let now=chrono::Utc::now().to_rfc3339();db.execute("INSERT INTO outline_changes(id,session_id,title,content,change_kind,status,source_text,reason,conflict_text,created_at,updated_at) VALUES(?1,?2,?3,?4,'add','pending','作者选择AI方向',?5,'',?6,?6)",params![Uuid::new_v4().to_string(),&session.session_id,title,&final_content,impact,&now]).map_err(|e|e.to_string())?;db.execute("UPDATE outline_candidates SET status=CASE WHEN id=?2 THEN 'adopted' ELSE 'rejected' END WHERE question_id=?1 AND status='active'",params![&question_id,&candidate_id]).map_err(|e|e.to_string())?;db.execute("UPDATE outline_questions SET status='pending_confirmation',author_answer=?3,ai_understanding=?3,updated_at=?4 WHERE id=?1 AND session_id=?2",params![question_id,&session.session_id,final_content,&now]).map_err(|e|e.to_string())?;outline_session_data(&app,&project_id,&artifact_id)}

#[tauri::command]
fn update_outline_change(app:AppHandle,project_id:String,artifact_id:String,change_id:String,title:String,content:String,status:String)->Result<OutlineSessionData,String>{let session=outline_session_data(&app,&project_id,&artifact_id)?;let target=match status.as_str(){"pending"|"accepted"|"deferred"|"rejected"=>status.as_str(),_=>"pending"};let db=database(&app)?;db.execute("UPDATE outline_changes SET title=?3,content=?4,status=?5,updated_at=?6 WHERE id=?1 AND session_id=?2",params![change_id,&session.session_id,title.trim(),content.trim(),target,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;outline_session_data(&app,&project_id,&artifact_id)}

#[tauri::command]
fn apply_outline_changes(app:AppHandle,project_id:String,artifact_id:String,change_ids:Vec<String>,use_revision:bool)->Result<Artifact,String>{let session=outline_session_data(&app,&project_id,&artifact_id)?;let db=database(&app)?;let (title,current,status,metadata_json):(String,String,String,String)=db.query_row("SELECT title,content,status,metadata_json FROM artifacts WHERE id=?1 AND project_id=?2",params![&artifact_id,&project_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?))).map_err(|e|e.to_string())?;let revision=if use_revision{session.last_turn.as_ref().and_then(|turn|turn.get("draftRevision")).and_then(Value::as_str).unwrap_or("").trim().to_string()}else{String::new()};let selected=session.changes.iter().filter(|change|change_ids.contains(&change.id)&&change.status=="pending").collect::<Vec<_>>();if revision.is_empty()&&selected.is_empty(){return Err("请先选择要采纳的变化".into());}let content=if !revision.is_empty(){revision}else{let additions=selected.iter().map(|change|format!("### {}\n\n{}",change.title,change.content)).collect::<Vec<_>>().join("\n\n");if current.trim().is_empty(){additions}else{format!("{}\n\n## 讨论后采纳\n\n{}",current,additions)}};let now=chrono::Utc::now().to_rfc3339();db.execute("UPDATE artifacts SET content=?2,status=CASE WHEN status='confirmed' THEN 'provisional' ELSE status END,updated_at=?3 WHERE id=?1",params![&artifact_id,&content,&now]).map_err(|e|e.to_string())?;if use_revision{db.execute("UPDATE outline_changes SET status='accepted',updated_at=?2 WHERE session_id=?1 AND status='pending'",params![&session.session_id,&now]).map_err(|e|e.to_string())?;}else{for id in change_ids{db.execute("UPDATE outline_changes SET status='accepted',updated_at=?3 WHERE id=?1 AND session_id=?2",params![id,&session.session_id,&now]).map_err(|e|e.to_string())?;}}record_creation_event(&db,&project_id,"outline_updated",&title,&content.chars().take(500).collect::<String>(),"outline",&artifact_id,"provisional",&metadata_json)?;Ok(Artifact{id:artifact_id,project_id,kind:"outline".into(),title,content,status:if status=="confirmed"{"provisional".into()}else{status},metadata_json,updated_at:now})}

#[tauri::command]
fn save_outline_snapshot(app:AppHandle,project_id:String,artifact_id:String)->Result<OutlineSessionData,String>{let db=database(&app)?;let (title,content):(String,String)=db.query_row("SELECT title,content FROM artifacts WHERE id=?1 AND project_id=?2",params![&artifact_id,&project_id],|row|Ok((row.get(0)?,row.get(1)?))).map_err(|e|e.to_string())?;let now=chrono::Utc::now().to_rfc3339();db.execute("INSERT INTO outline_snapshots(id,artifact_id,title,content,created_at) VALUES(?1,?2,?3,?4,?5)",params![Uuid::new_v4().to_string(),&artifact_id,format!("{} · {}",title,chrono::Local::now().format("%Y-%m-%d %H:%M")),content,&now]).map_err(|e|e.to_string())?;outline_session_data(&app,&project_id,&artifact_id)}

#[tauri::command]
fn finish_outline_session(app:AppHandle,project_id:String,artifact_id:String)->Result<OutlineSessionData,String>{let session=outline_session_data(&app,&project_id,&artifact_id)?;let db=database(&app)?;db.execute("UPDATE outline_sessions SET status='review',stop_reason='作者选择集中审阅当前大纲节点',updated_at=?2 WHERE id=?1",params![&session.session_id,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;outline_session_data(&app,&project_id,&artifact_id)}

#[tauri::command]
fn resume_outline_session(app:AppHandle,project_id:String,artifact_id:String)->Result<OutlineSessionData,String>{let session=outline_session_data(&app,&project_id,&artifact_id)?;let db=database(&app)?;let limit=if session.round_count>=session.round_limit{session.round_limit+3}else{session.round_limit};db.execute("UPDATE outline_sessions SET status='active',round_limit=?2,stop_reason='',updated_at=?3 WHERE id=?1",params![&session.session_id,limit,chrono::Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;outline_session_data(&app,&project_id,&artifact_id)}

#[tauri::command]
fn confirm_outline_session(app:AppHandle,project_id:String,artifact_id:String)->Result<OutlineSessionData,String>{let session=outline_session_data(&app,&project_id,&artifact_id)?;let db=database(&app)?;let unresolved:i64=db.query_row("SELECT COUNT(*) FROM outline_changes WHERE session_id=?1 AND status='pending'",[&session.session_id],|row|row.get(0)).unwrap_or(0);if unresolved>0{return Err("还有未处理的本轮变化；请采纳、暂缓或放弃后再确认".into());}let (title,content,metadata_json):(String,String,String)=db.query_row("SELECT title,content,metadata_json FROM artifacts WHERE id=?1 AND project_id=?2",params![&artifact_id,&project_id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).map_err(|e|e.to_string())?;let now=chrono::Utc::now().to_rfc3339();db.execute("UPDATE artifacts SET status='confirmed',updated_at=?2 WHERE id=?1 AND project_id=?3",params![&artifact_id,&now,&project_id]).map_err(|e|e.to_string())?;db.execute("UPDATE outline_sessions SET status='completed',stop_reason='作者已确认当前大纲节点',updated_at=?2 WHERE id=?1",params![&session.session_id,&now]).map_err(|e|e.to_string())?;record_creation_event(&db,&project_id,"outline_confirmed",&title,&content.chars().take(500).collect::<String>(),"outline",&artifact_id,"confirmed",&metadata_json)?;outline_session_data(&app,&project_id,&artifact_id)}

#[tauri::command]
fn start_outline_supplement(app:AppHandle,project_id:String,artifact_id:String)->Result<OutlineSessionData,String>{let current=outline_session_data(&app,&project_id,&artifact_id)?;if current.status!="completed"{return Ok(current);}let db=database(&app)?;let now=chrono::Utc::now().to_rfc3339();db.execute("INSERT INTO outline_sessions(id,project_id,artifact_id,session_no,status,round_limit,created_at,updated_at) VALUES(?1,?2,?3,?4,'active',8,?5,?5)",params![Uuid::new_v4().to_string(),project_id,artifact_id,current.session_no+1,&now]).map_err(|e|e.to_string())?;outline_session_data(&app,&project_id,&artifact_id)}

fn task_instruction(task: &str) -> &'static str {
  match task {
    "setting" => "你是小说故事设计师。检查类型承诺、世界边界、特殊规则、权力资源和主线因果。区分已确认、暂定、候选和未解决，不擅自替作者确认。输出可直接编辑的中文Markdown。",
    "character" => "你是人物与关系设计师。围绕目标、需要、错误信念、恐惧、底线、秘密、资源、弱点、代价、选择和关系权力变化工作。避免人物标签化。输出中文Markdown。",
    "outline" => "你是长篇结构编辑。只处理作者当前选择的全书、分卷、故事线、章节或场景层级，不越级逼作者提前确定后续细节。每个关键节点连接参与人物各自的目标、阻力、选择、代价、关系变化和下一事件。输出可供作者确认的中文Markdown候选。",
    "continuity" => "你是长篇连续性编辑。只从已经写出的正文提取时间地点、人物状态、知识权限、世界规则、物品、伤势、伏笔和读者认知；列出冲突、严重度、影响和修复候选，不发明未来事件，不擅自修改设定。输出中文Markdown。",
    "drafting" => "你是中文小说场景写作者。承接选定大纲节点、相关人物档案与最近正文，先保证视角、目标、阻力、策略、转折和代价；使用人物化细节、潜台词和留白，避免模板化总结。人物姓名按已确认设定使用，姓名与旧称呼的映射指同一人物；尚未取名只用已有称谓或代词，不自行编名，不从样文借人名。只能把当前有效设定和作者确认稿视为事实；初稿只用于承接，不得反向升级为设定。只输出正文候选。",
    "voice" => "你是作者声音分析师。原始样文只作分析来源，不改写、不覆盖。分开提取值得保留的作者性、可优化表达习惯和必须修正的叙事问题；产生可执行的视角、句法、描写、对话和节奏规则，不用空泛形容词，也不把流水账当成必须模仿的作者性。输出中文Markdown候选。",
    "editing" => "你是小说编辑。诊断与改写必须分开：先按结构、动机因果、场景功能、信息节奏、视角文风、字句顺序出报告；重点检查重复解释、无功能描写、说明书对话、平均句式和模板升华。保留作者性，不故意制造病句。若作者选择L4，只给重构方案，未经确认不得改写正文。输出中文Markdown。",
    _ => "你是中文小说创作导演。保留作者决定权，区分确认、暂定、候选和未解决内容。输出中文Markdown。",
  }
}

async fn call_text_provider(provider: &Provider, api_key: &str, task: &str, input: &str, context: &str) -> Result<String, String> {
  let instruction = task_instruction(task); let prompt = format!("以下是已确认项目上下文：\n{}\n\n本轮作者要求：\n{}", context, input); let client = reqwest::Client::new();
  if provider.protocol == "responses" {
    let response = client.post(format!("{}/responses", provider.base_url.trim_end_matches('/'))).bearer_auth(api_key).json(&json!({"model":provider.model,"instructions":instruction,"input":prompt})).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() { return Err(format!("模型接口返回 {}", response.status())); }
    let data: Value = response.json().await.map_err(|e| e.to_string())?; data.get("output_text").and_then(Value::as_str).map(str::to_owned).ok_or("模型没有返回正文".into())
  } else {
    let response = client.post(format!("{}/chat/completions", provider.base_url.trim_end_matches('/'))).bearer_auth(api_key).json(&json!({"model":provider.model,"messages":[{"role":"system","content":instruction},{"role":"user","content":prompt}]})).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() { return Err(format!("模型接口返回 {}", response.status())); }
    let data: Value = response.json().await.map_err(|e| e.to_string())?; data.pointer("/choices/0/message/content").and_then(Value::as_str).map(str::to_owned).ok_or("模型没有返回正文".into())
  }
}

#[tauri::command]
async fn generate_task(app: AppHandle, project_id: String, task: String, input: String, context: String) -> Result<Value, String> {
  let (routed,rows) = {
    let db = database(&app)?;
    let routed: String = db.query_row("SELECT provider_id FROM task_routes WHERE task=?1", [&task], |row| row.get(0)).unwrap_or_default();
    let rows = {
      let mut statement = db.prepare("SELECT kind,title,content,status FROM artifacts WHERE project_id=?1 AND (status IN ('confirmed','final') OR kind='chapter') ORDER BY updated_at DESC LIMIT 60").map_err(|e|e.to_string())?;
      let collected=statement.query_map([&project_id], |row| Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,row.get::<_,String>(3)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
      collected
    };
    (routed,rows)
  };
  let confirmed = load_studio(app.clone(), project_id.clone())?.memory_items.into_iter().filter(|item| item.status == "confirmed").map(|item| format!("【{}】{}", item.title, item.content)).collect::<Vec<_>>().join("\n");
  let confirmed_artifacts = rows.iter().filter(|(kind,_,_,status)| status=="confirmed"||status=="final"||task=="drafting"&&kind=="chapter").take(40).map(|(kind,title,content,status)|format!("【{}｜{}｜{}】\n{}",kind,title,status,content)).collect::<Vec<_>>().join("\n\n");
  let prose_context=cowrite::context::catalogue(&database(&app)?,&project_id)?.into_iter().filter(|s|s["kind"]=="prose_record").map(|s|format!("{}：{}",s["title"],s["content"])).collect::<Vec<_>>().join("
");
  let mut full_context = format!("本页明确选择的资料：\n{}\n\n当前唯一有效设定：\n{}\n\n已确认创作产物与最近正文版本：\n{}\n\n注意：只有已确认设定和作者确认稿可以当作不可更改事实；初稿与修订稿只能用于承接原文，不得反向升级为正式设定。",context,confirmed,confirmed_artifacts);
  full_context.push_str(&format!("
随采用正文沿用的资料（不覆盖作者正式设定）：
{prose_context}"));
  let providers = list_providers(app.clone())?; let selected = providers.iter().find(|p| (p.id == routed||p.provider_id==routed) && p.configured).cloned().or_else(|| providers.iter().find(|p| p.configured).cloned());
  if let Some(provider) = selected { let key = credential(&provider.id)?.get_password().map_err(|e| e.to_string())?; let text = call_text_provider(&provider, &key, &task, &input, &full_context).await?; Ok(json!({"content":text,"provider":provider.label,"model":provider.model,"demo":false})) }
  else { Ok(json!({"content":format!("## 演示结果\n\n你希望处理的是：{}\n\n当前处于演示模式。配置任一模型 API 后，这里会根据已确认设定生成完整内容，并保持候选与正式设定分离。", input),"provider":"演示模式","model":"内置流程","demo":true})) }
}

#[tauri::command]
fn export_project(app: AppHandle, project_id: String) -> Result<Vec<String>, String> {
  let data = load_studio(app.clone(), project_id.clone())?; let artifacts = list_artifacts(app.clone(), project_id, None)?; let dir = app.path().download_dir().map_err(|e| e.to_string())?; let safe = data.project.title.replace(['/', ':'], "-"); let stamp = chrono::Local::now().format("%Y%m%d-%H%M");
  let mut markdown = format!("# {}\n\n> 导出时间：{}\n\n## 故事种子\n\n{}\n", data.project.title, chrono::Local::now().format("%Y-%m-%d %H:%M"), data.project.initial_idea);
  let order = ["setting","character","outline","continuity","chapter","voice","review"];
  for kind in order { let entries: Vec<&Artifact> = artifacts.iter().filter(|a| a.kind == kind).collect(); if !entries.is_empty() { markdown.push_str(&format!("\n# {}\n", match kind { "setting"=>"故事设定","character"=>"人物关系","outline"=>"结构大纲","continuity"=>"伏笔与时间线","chapter"=>"正文","voice"=>"作者文风","review"=>"编辑审校",_=>kind })); for item in entries { markdown.push_str(&format!("\n## {}\n\n{}\n", item.title, item.content)); } } }
  let unique=Uuid::new_v4().to_string();
  let md_path = dir.join(format!("{}-{}-{}.md", safe, stamp,unique)); editor_safety::write_new(&md_path,markdown.as_bytes())?;
  let html = format!("<html><meta charset=\"utf-8\"><body style=\"font-family:Songti SC,serif;line-height:1.8;white-space:pre-wrap\">{}</body></html>", markdown.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;")); let doc_path = dir.join(format!("{}-{}-{}.doc", safe, stamp,unique)); editor_safety::write_new(&doc_path,html.as_bytes())?;
  Ok(vec![md_path.to_string_lossy().into(), doc_path.to_string_lossy().into()])
}

#[tauri::command]
async fn generate_turn(app: AppHandle, project_id: String, content: String, provider_id: Option<String>) -> Result<Value, String> {
  let studio = load_studio(app.clone(), project_id.clone())?;
  let memory_context = studio.memory_items.iter().take(80).map(|item| format!("- [{}] id={} | {}：{}", item.status, item.id, item.title, item.content)).collect::<Vec<_>>().join("\n");
  let history_context = studio.messages.iter().rev().take(40).collect::<Vec<_>>().into_iter().rev().map(|message| format!("{}：{}", if message.role == "user" { "作者" } else { "创作导演" }, message.content)).collect::<Vec<_>>().join("\n");
  let author_turn = studio.messages.iter().filter(|message| message.role == "user").count() + 1;
  let context = format!("【当前是创作访谈第{}轮】\n\n【故事种子】\n{}\n\n【当前设定账本】\n{}\n\n【最近对话】\n{}", author_turn, studio.project.initial_idea, if memory_context.is_empty() { "暂无" } else { &memory_context }, if history_context.is_empty() { "暂无" } else { &history_context });
  let db = database(&app)?; let now = chrono::Utc::now().to_rfc3339();
  db.execute("INSERT INTO messages(id,project_id,role,content,created_at) VALUES(?1,?2,'user',?3,?4)", params![Uuid::new_v4().to_string(), &project_id, &content, &now]).map_err(|e| e.to_string())?;
  let providers = list_providers(app.clone())?;
  let selected = provider_id.and_then(|id| providers.iter().find(|p| p.id == id && p.configured).cloned()).or_else(|| providers.iter().find(|p| p.configured).cloned());
  let mut turn = if let Some(provider) = selected { let key = credential(&provider.id)?.get_password().map_err(|e| e.to_string())?; let mut result = call_provider(&provider, &key, &content, &context).await?; result["provider"] = json!(provider.label); result["model"] = json!(provider.model); result } else { demo_turn(&content) };
  apply_interview_question_gate(&mut turn);
  if turn.get("candidates").is_none() { turn["candidates"] = json!([]); }
  if turn.get("coverage").is_none() { turn["coverage"] = json!([]); }
  if turn.get("checkpoint").is_none() { turn["checkpoint"] = json!(""); }
  if turn.get("readinessScore").is_none() { turn["readinessScore"] = json!(0); }
  if turn.get("readyToFinish").is_none() { turn["readyToFinish"] = json!(false); }
  if turn.get("topicSaturated").is_none() { turn["topicSaturated"] = json!(false); }
  let mut raw_ops = turn.get("memoryOps").or_else(|| turn.get("memory_ops")).and_then(Value::as_array).cloned().unwrap_or_default();
  if raw_ops.is_empty() {
    raw_ops.push(json!({"title":format!("待整理：{}", content.chars().take(18).collect::<String>()),"content":content,"status":"provisional","category":"story","sourceText":content,"reason":"模型本轮未返回结构化提取，已先完整保存作者原话"}));
  }
  let mut saved_ops = Vec::new();
  for op in raw_ops { if let Some(item) = persist_memory_op(&db, &project_id, &op, &content)? { saved_ops.push(serde_json::to_value(item).map_err(|e| e.to_string())?); } }
  turn["memoryOps"] = json!(saved_ops);
  db.execute("INSERT INTO messages(id,project_id,role,content,payload_json,created_at) VALUES(?1,?2,'assistant',?3,?4,?5)", params![Uuid::new_v4().to_string(), &project_id, turn.get("understanding").and_then(Value::as_str).unwrap_or(""), turn.to_string(), chrono::Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
  db.execute("UPDATE projects SET updated_at=?2 WHERE id=?1", params![&project_id, chrono::Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
  Ok(turn)
}

#[tauri::command]
async fn rebuild_interview_memory(app: AppHandle, project_id: String, provider_id: Option<String>) -> Result<Vec<MemoryItem>, String> {
  let studio = load_studio(app.clone(), project_id.clone())?;
  if studio.messages.is_empty() { return Ok(Vec::new()); }
  let memory_context = studio.memory_items.iter().take(120).map(|item| format!("- [{}] id={} | {}：{}", item.status, item.id, item.title, item.content)).collect::<Vec<_>>().join("\n");
  let history_context = studio.messages.iter().rev().take(200).collect::<Vec<_>>().into_iter().rev().map(|message| format!("{}：{}", if message.role == "user" { "作者" } else { "创作导演" }, message.content)).collect::<Vec<_>>().join("\n");
  let context = format!("【故事种子】\n{}\n\n【当前设定账本】\n{}\n\n【需要恢复的历史访谈】\n{}", studio.project.initial_idea, if memory_context.is_empty() { "暂无" } else { &memory_context }, history_context);
  let providers = list_providers(app.clone())?;
  let selected = provider_id.and_then(|id| providers.iter().find(|p| p.id == id && p.configured).cloned()).or_else(|| providers.iter().find(|p| p.configured).cloned()).ok_or("请先配置一个可用模型，再整理历史访谈")?;
  let key = credential(&selected.id)?.get_password().map_err(|e| e.to_string())?;
  let result = call_provider(&selected, &key, "这是一次历史记忆恢复任务。不要推进剧情，不要提出候选方向；只提取历史对话中作者明确表达、但当前设定账本仍然遗漏的内容。相同信息不要重复，作者后来修改或否决的内容以最新表达为准。", &context).await?;
  let raw_ops = result.get("memoryOps").or_else(|| result.get("memory_ops")).and_then(Value::as_array).cloned().unwrap_or_default();
  let db = database(&app)?; let mut saved = Vec::new();
  for op in raw_ops { if let Some(item) = persist_memory_op(&db, &project_id, &op, "历史访谈恢复")? { saved.push(item); } }
  Ok(saved)
}

#[tauri::command]
fn finish_interview(app: AppHandle, project_id: String) -> Result<Artifact, String> {
  let studio = load_studio(app.clone(), project_id.clone())?;
  let mut markdown = format!("# 创作访谈交接总结\n\n> 项目：{}\n> 生成时间：{}\n\n## 故事种子\n\n{}\n", studio.project.title, chrono::Local::now().format("%Y-%m-%d %H:%M"), studio.project.initial_idea);
  for (status, label) in [("confirmed","已确认"),("provisional","暂定"),("unresolved","尚未确定"),("rejected","已否决"),("deprecated","已废弃")] {
    markdown.push_str(&format!("\n## {}\n\n", label));
    let items = studio.memory_items.iter().filter(|item| item.status == status).collect::<Vec<_>>();
    if items.is_empty() { markdown.push_str("- 暂无\n"); } else { for item in items { markdown.push_str(&format!("- **{}**：{}\n", item.title, item.content)); } }
  }
  markdown.push_str("\n## 后续工作原则\n\n- 只有“已确认”内容直接约束正文。\n- “暂定”内容可以继续推演，但需要作者确认后才能成为硬设定。\n- “尚未确定”内容按对开篇和主线的影响排序处理。\n- 已否决与已废弃方向不得在没有新理由时重新推荐。\n");
  let db = database(&app)?; let now = chrono::Utc::now().to_rfc3339();
  let id = db.query_row("SELECT id FROM artifacts WHERE project_id=?1 AND kind='setting' AND title='创作访谈交接总结' ORDER BY updated_at DESC LIMIT 1", [&project_id], |row| row.get::<_, String>(0)).unwrap_or_else(|_| Uuid::new_v4().to_string());
  db.execute("INSERT INTO artifacts(id,project_id,kind,title,content,status,metadata_json,created_at,updated_at) VALUES(?1,?2,'setting','创作访谈交接总结',?3,'provisional','{\"source\":\"interview\"}',?4,?4) ON CONFLICT(id) DO UPDATE SET content=excluded.content,updated_at=excluded.updated_at", params![&id,&project_id,&markdown,&now]).map_err(|e| e.to_string())?;
  db.execute("UPDATE projects SET stage='core_setting',updated_at=?2 WHERE id=?1", params![&project_id,&now]).map_err(|e| e.to_string())?;
  Ok(Artifact { id, project_id, kind: "setting".into(), title: "创作访谈交接总结".into(), content: markdown, status: "provisional".into(), metadata_json: "{\"source\":\"interview\"}".into(), updated_at: now })
}

#[tauri::command]
fn save_decision(app: AppHandle, project_id: String, title: String, content: String, impact: String, status: String) -> Result<Decision, String> {
  let db = database(&app)?; let decision = Decision { id: Uuid::new_v4().to_string(), title, content, impact, status };
  db.execute("INSERT INTO decisions(id,project_id,title,content,impact,status,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7)", params![&decision.id, &project_id, &decision.title, &decision.content, &decision.impact, &decision.status, chrono::Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
  let op = json!({"itemId":decision.id,"title":decision.title,"content":decision.content,"status":decision.status,"category":"direction","sourceText":"作者点击候选方案","reason":decision.impact});
  persist_memory_op(&db, &project_id, &op, "作者点击候选方案")?;
  Ok(decision)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default().invoke_handler(tauri::generate_handler![
    preparation::confirm_preparation_review,
    preparation::integration::integrate_preparation_outline,
    cowrite::conflicts::load_preparation_conflict, cowrite::conflicts::discuss_preparation_conflict, cowrite::conflicts::apply_preparation_conflict, cowrite::conflicts::group_preparation_conflicts,
    cowrite::recovery::recover_cowrite_response,
    cowrite::prose::load_prose_records,cowrite::prose::set_prose_auto,cowrite::prose::decide_prose_record,cowrite::prose::extraction::extract_prose_records,
    cowrite::summary::load_chapter_summary,cowrite::summary::generate_chapter_summary,cowrite::summary::recover_chapter_summary,
    cowrite::advice::load_writing_advice,cowrite::advice::generate_writing_advice,cowrite::advice::recover_writing_advice,cowrite::advice::discuss_writing_advice,
    cowrite::stage::load_stage_progress,cowrite::stage::load_stage_review,cowrite::stage::mark_stage_volume,cowrite::stage::withdraw_stage_volume,cowrite::stage::defer_stage_review,cowrite::stage::review::generate_stage_review,cowrite::stage::review::recover_stage_review,cowrite::stage::review::save_stage_decision,cowrite::stage::review::discuss_stage_review,
    cowrite::long_memory::preview_cowrite_long_memory,
    cowrite::length::save_cowrite_length,cowrite::length::accept_cowrite_length,cowrite::revision::load_cowrite_rewrite,cowrite::replies::load_cowrite_response,
    cowrite::naming::load_character_naming,cowrite::naming::confirm_character_name,cowrite::naming::suggest_character_names,
    editor_safety::save_editor_draft,
    cowrite::chapters::open_cowrite_chapter,
    cowrite::voice::load_voice_studio, cowrite::voice::save_voice_asset, cowrite::voice::select_voice_rule, cowrite::voice::select_voice_trial, cowrite::voice::use_voice_reference, cowrite::voice::generate_voice,
    cowrite::history::load_cowrite_history, cowrite::history::update_cowrite_note,
    cowrite::versions::adopt_cowrite_version, cowrite::versions::undo_cowrite_adoption,
    cowrite::memory::review_cowrite_memory, cowrite::memory::resolve_cowrite_memory,
    cowrite::memory::preview_cowrite_memory_recovery, cowrite::memory::recover_cowrite_memory,
    cowrite::memory::set_cowrite_memory_alert_hidden,
    cowrite::brainstorm::load_brainstorm, cowrite::brainstorm::load_brainstorm_conversation, cowrite::brainstorm::generate_brainstorm, cowrite::brainstorm::update_brainstorm_card, cowrite::brainstorm::stage_brainstorm_cards,
    cowrite::load_story_catalogue, cowrite::load_cowrite, cowrite::send_cowrite, cowrite::select_cowrite_draft, maintenance::load_maintenance, maintenance::run_creative_review, maintenance::resolve_creative_review, maintenance::save_creative_branch, maintenance::adopt_creative_branch, list_projects, create_project, list_character_profiles, create_character_profile, load_studio, list_providers, save_provider, generate_turn, rebuild_interview_memory, finish_interview, save_decision, update_memory_status, get_guidance_preferences, set_guidance_deferred, load_setting_session, start_setting_supplement, finish_setting_session, resume_setting_session, finalize_setting_session, confirm_setting_drafts, update_setting_draft, resolve_setting_conflict, update_setting_question_status, rephrase_setting_question, guide_setting_question, generate_setting_candidates, adopt_setting_candidate, dismiss_setting_candidates, generate_setting_turn, save_setting_candidate, load_outline_session, generate_outline_starter, generate_story_starter_pack, adopt_story_starter_pack, classify_idea, save_idea_placement, generate_outline_turn, update_outline_question_status, rephrase_outline_question, generate_outline_candidates, adopt_outline_candidate, update_outline_change, apply_outline_changes, save_outline_snapshot, finish_outline_session, resume_outline_session, confirm_outline_session, start_outline_supplement, list_artifacts, list_creation_events, get_writing_progress, save_artifact, list_task_routes, save_task_route, generate_task, export_project]).run(tauri::generate_context!()).expect("error while running novel co-creation studio");
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn preparation_continuity_has_independent_scope_and_shallow_questions(){
    assert_eq!(setting_section_label("continuity").unwrap(),"伏笔与时间线");
    assert_eq!(setting_default_category("continuity"),"continuity");
    assert!(memory_matches_setting("continuity","continuity"));
    assert!(!memory_matches_setting("world","continuity"));
    assert_eq!(initial_setting_questions("continuity").len(),1);
    assert!(preparation_question_stage("continuity","这个伏笔暗示什么？").is_none());
    assert!(preparation_question_stage("continuity","伏笔在第几章回收？").is_some());
    assert!(preparation_question_stage("world","这个伏笔暗示什么？").is_some());
  }

  #[test]
  fn preparation_legacy_continuity_keeps_status_and_project_boundary(){
    let db=Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE artifacts(project_id TEXT,kind TEXT,title TEXT,content TEXT,status TEXT,updated_at TEXT);INSERT INTO artifacts VALUES('p','continuity','旧线索','尚未确定回收','provisional','now'),('p','continuity','已删除','不要带入','trashed','now'),('other','continuity','别的小说','保密','confirmed','now');").unwrap();
    let text=continuity_preparation_context(&db,"p").unwrap();
    assert!(text.contains("旧线索")&&text.contains("provisional"));
    assert!(!text.contains("已删除")&&!text.contains("别的小说"));
    assert_eq!(db.query_row("SELECT count(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),3);
  }

  fn memory_db() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE memory_items(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,category TEXT NOT NULL,title TEXT NOT NULL,content TEXT NOT NULL,status TEXT NOT NULL,source_text TEXT NOT NULL,reason TEXT NOT NULL,created_at TEXT NOT NULL,updated_at TEXT NOT NULL);").unwrap();
    db
  }

  #[test]
  fn free_answer_is_saved_and_can_change_status_without_duplication() {
    let db = memory_db();
    let first = json!({"title":"妹妹的立场","content":"妹妹主动加入敌对阵营","status":"confirmed","category":"character","sourceText":"她是自己加入的"});
    let saved = persist_memory_op(&db, "project-1", &first, "").unwrap().unwrap();
    assert_eq!(saved.status, "confirmed");
    let changed = json!({"itemId":saved.id,"title":"妹妹的立场","content":"妹妹主动加入敌对阵营","status":"rejected","category":"character","sourceText":"这个方向不要了"});
    persist_memory_op(&db, "project-1", &changed, "").unwrap();
    let (count, status): (i64, String) = db.query_row("SELECT COUNT(*),MAX(status) FROM memory_items WHERE project_id='project-1'", [], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
    assert_eq!(count, 1);
    assert_eq!(status, "rejected");
  }

  #[test]
  fn demo_mode_records_free_text_without_forcing_candidates() {
    let turn = demo_turn("三个方向都不要，主角只是想找妹妹");
    assert_eq!(turn["candidates"].as_array().unwrap().len(), 0);
    assert_eq!(turn["memoryOps"].as_array().unwrap().len(), 1);
    assert_eq!(turn["coverage"].as_array().unwrap().len(), 5);
    assert_eq!(turn["topicSaturated"], true);
  }

  #[test]
  fn setting_sessions_have_scoped_limits() {
    assert_eq!(setting_round_limit("premise"), 8);
    assert_eq!(setting_round_limit("world"), 8);
    assert_eq!(setting_round_limit("rules"), 8);
    assert_eq!(setting_round_limit("ending"), 8);
    assert_eq!(setting_round_limit("character_core"), 8);
    assert_eq!(setting_round_limit("relationship"), 8);
  }

  #[test]
  fn character_sections_start_from_one_known_thing_and_keep_categories_separate() {
    assert_eq!(setting_section_label("character_core").unwrap(), "核心人物");
    assert_eq!(setting_default_category("character_core"), "character");
    assert_eq!(setting_default_category("relationship"), "relationship");
    assert!(memory_matches_setting("character_core", "character"));
    assert!(!memory_matches_setting("character_core", "relationship"));
    assert_eq!(initial_setting_questions("character_core").len(), 1);
    assert_eq!(initial_setting_questions("relationship").len(), 1);
    assert!(is_character_section("opposition"));
    assert_eq!(canonical_memory_title("character","核心欲望","主角"),"主角｜核心欲望");
    assert_eq!(canonical_memory_title("character","主角的未污染性","主角"),"主角的未污染性");
    assert_eq!(canonical_memory_title("world","力量来源","主角"),"力量来源");
    assert_eq!(character_profile_id("character_profile__abc"),Some("abc"));
    assert!(is_character_section("character_profile__abc"));
    assert_eq!(setting_default_category("character_profile__abc"),"character");
    assert_eq!(initial_setting_questions("character_profile__abc").len(),1);
    assert_eq!(infer_character_subject("光明之神的骄傲与最终选择",""),"光明之神");
    assert_eq!(infer_character_subject("主角｜核心欲望",""),"主角");
  }

  #[test]
  fn no_idea_guidance_moves_from_abstract_to_concrete() {
    let first=fallback_guided_question("power_holder",1,"谁掌握最重要的权力？");
    let second=fallback_guided_question("power_holder",2,"谁掌握最重要的权力？");
    assert!(first.0.contains("普通人的一天"));
    assert!(second.0.contains("教会"));
    assert_ne!(first.0,second.0);
    let character=fallback_guided_question("character_role",1,"这次想整理哪个人物？");
    assert!(character.0.contains("身份"));
  }

  #[test]
  fn loose_ideas_get_a_revisable_initial_home() {
    assert_eq!(fallback_idea_target("我想到最后主角没有成神"),"ending");
    assert_eq!(fallback_idea_target("开场画面是一座没有钟声的教堂"),"scene");
    assert_eq!(fallback_idea_target("力量序列不能跨途径使用"),"world");
    assert_eq!(fallback_idea_target("反派其实害怕被人遗忘"),"character");
    assert!(valid_idea_target("storyline"));
    assert!(!valid_idea_target("unknown"));
  }

  #[test]
  fn future_chapter_details_are_blocked_during_early_design() {
    assert_eq!(future_question_stage("这个伏笔应该在第几章回收？"),Some("故事骨架或章节大纲阶段"));
    assert_eq!(future_question_stage("这一幕应该说哪句话？"),Some("写到相关场景时"));
    assert_eq!(future_question_stage("主角最想保护谁？"),None);
  }

  #[test]
  fn overloaded_interview_question_preserves_its_subject() {
    let mut turn=json!({"question":"信仰如何采集、储存、消耗？是否能够伪造？枯竭之后又如何影响每一条序列？","questionReason":"需要完整机制","topicSaturated":false});
    apply_interview_question_gate(&mut turn);
    assert_eq!(turn["question"],"信仰如何采集、储存、消耗？是否能够伪造？枯竭之后又如何影响每一条序列？");
    assert!(turn["questionReason"].as_str().unwrap().contains("先回答"));
  }

  #[test]
  fn generic_question_repair_preserves_answers_and_is_idempotent(){
    let db=Connection::open_in_memory().unwrap();
    for table in ["setting_questions","outline_questions"]{
      db.execute_batch(&format!("CREATE TABLE {table}(id TEXT,question TEXT,original_question TEXT,reason TEXT,answer_hint TEXT,status TEXT,author_answer TEXT);")).unwrap();
      for (id,original,status,answer) in [("a","示例主角是哪个种族？","open","空着"),("b","不同种族共用力量体系吗？","resolved","不一样")]{
        db.execute(&format!("INSERT INTO {table} VALUES(?1,?2,?3,'旧原因','旧提示',?4,?5)"),params![id,"先不想完整机制：这件事第一次真正影响到某个人时，最明显的结果是什么？",original,status,answer]).unwrap();
      }
    }
    repair_generic_questions(&db).unwrap();repair_generic_questions(&db).unwrap();
    for table in ["setting_questions","outline_questions"]{
      let result:(String,String,String)=db.query_row(&format!("SELECT question,status,author_answer FROM {table} WHERE id='b'"),[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
      assert_eq!(result,("不同种族共用力量体系吗？".into(),"resolved".into(),"不一样".into()));
      assert_eq!(db.query_row(&format!("SELECT count(DISTINCT question) FROM {table}"),[],|r|r.get::<_,i64>(0)).unwrap(),2);
    }
    assert_ne!(fallback_guided_question("unknown1",1,"他是谁？").0,fallback_guided_question("unknown2",1,"谁控制力量？").0);
  }

  #[test]
  fn setting_question_board_keeps_only_three_active_questions() {
    let db=Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE setting_questions(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,project_id TEXT NOT NULL,section TEXT NOT NULL,semantic_key TEXT NOT NULL,question TEXT NOT NULL,original_question TEXT NOT NULL DEFAULT '',reason TEXT NOT NULL,answer_hint TEXT NOT NULL,priority TEXT NOT NULL,status TEXT NOT NULL,author_answer TEXT NOT NULL DEFAULT '',ai_understanding TEXT NOT NULL DEFAULT '',guidance_level INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,updated_at TEXT NOT NULL); CREATE UNIQUE INDEX setting_question_semantic_idx ON setting_questions(session_id,semantic_key);").unwrap();
    let session=SettingSessionData { prose_records:Vec::new(), session_id:"s1".into(),section:"world".into(),section_label:"世界权力与资源".into(),session_no:1,status:"active".into(),round_count:0,round_limit:8,stop_reason:String::new(),messages:vec![],questions:vec![],draft_items:vec![],memory_items:vec![],last_turn:None };
    let turn=json!({"questions":[{"semanticKey":"q1","question":"谁掌握权力？"},{"semanticKey":"q2","question":"大家争夺什么？"},{"semanticKey":"q3","question":"普通人受到什么影响？"},{"semanticKey":"q4","question":"势力怎样结盟？"},{"semanticKey":"q5","question":"这个伏笔在第几章回收？"}]});
    sync_setting_questions(&db,&session,"p1","world",&turn).unwrap();
    sync_setting_questions(&db,&session,"p1","world",&json!({"questions":[{"semanticKey":"different-key","question":"谁掌握权力？"}]})).unwrap();
    assert_eq!(db.query_row("SELECT count(*) FROM setting_questions WHERE question='谁掌握权力？'",[],|r|r.get::<_,i64>(0)).unwrap(),1);
    let active:i64=db.query_row("SELECT COUNT(*) FROM setting_questions WHERE status='open'",[],|row|row.get(0)).unwrap();
    let later:i64=db.query_row("SELECT COUNT(*) FROM setting_questions WHERE status='later'",[],|row|row.get(0)).unwrap();
    assert_eq!(active,3); assert_eq!(later,2);
  }

  #[test]
  fn setting_extracts_stay_in_draft_and_detect_confirmed_conflicts() {
    let db=Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE memory_items(id TEXT PRIMARY KEY,project_id TEXT NOT NULL,category TEXT NOT NULL,title TEXT NOT NULL,content TEXT NOT NULL,status TEXT NOT NULL,source_text TEXT NOT NULL,reason TEXT NOT NULL,created_at TEXT NOT NULL,updated_at TEXT NOT NULL); CREATE TABLE setting_drafts(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,project_id TEXT NOT NULL,section TEXT NOT NULL,category TEXT NOT NULL,title TEXT NOT NULL,content TEXT NOT NULL,status TEXT NOT NULL,source_text TEXT NOT NULL,reason TEXT NOT NULL,conflict_json TEXT NOT NULL,created_at TEXT NOT NULL,updated_at TEXT NOT NULL);").unwrap();
    db.execute("INSERT INTO memory_items VALUES('old','p1','rules','力量代价','每次使用都会失去记忆','confirmed','','','now','now')",[]).unwrap();
    let session=SettingSessionData { prose_records:Vec::new(), session_id:"s1".into(),section:"rules".into(),section_label:"特殊能力规则".into(),session_no:1,status:"active".into(),round_count:0,round_limit:8,stop_reason:String::new(),messages:vec![],questions:vec![],draft_items:vec![],memory_items:vec![],last_turn:None };
    let op=json!({"title":"力量代价","content":"使用力量没有任何代价","status":"confirmed","category":"rules","sourceText":"没有代价"});
    let draft=persist_setting_draft(&db,&session,"p1","rules",&op,"没有代价").unwrap().unwrap();
    assert_eq!(draft.status,"provisional");
    assert_eq!(draft.conflicts.len(),1);
    let formal: String=db.query_row("SELECT content FROM memory_items WHERE id='old'",[],|row|row.get(0)).unwrap();
    assert_eq!(formal,"每次使用都会失去记忆");
  }

  #[test]
  fn resolved_question_is_not_reopened_by_model_output() {
    let db=Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE setting_questions(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,project_id TEXT NOT NULL,section TEXT NOT NULL,semantic_key TEXT NOT NULL,question TEXT NOT NULL,original_question TEXT NOT NULL DEFAULT '',reason TEXT NOT NULL,answer_hint TEXT NOT NULL,priority TEXT NOT NULL,status TEXT NOT NULL,author_answer TEXT NOT NULL DEFAULT '',ai_understanding TEXT NOT NULL DEFAULT '',guidance_level INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,updated_at TEXT NOT NULL); CREATE UNIQUE INDEX setting_question_semantic_idx ON setting_questions(session_id,semantic_key);").unwrap();
    db.execute("INSERT INTO setting_questions VALUES('q1','s1','p1','premise','core_goal','主角想得到什么？','主角想得到什么？','','','high','resolved','找到妹妹','主角要找到妹妹',0,'now','now')",[]).unwrap();
    let session=SettingSessionData { prose_records:Vec::new(), session_id:"s1".into(),section:"premise".into(),section_label:"一句话故事与类型承诺".into(),session_no:1,status:"active".into(),round_count:2,round_limit:8,stop_reason:String::new(),messages:vec![],questions:vec![],draft_items:vec![],memory_items:vec![],last_turn:None };
    let turn=json!({"questions":[{"semanticKey":"core_goal","question":"主角真正追求的目标是什么？","reason":"重复问题","answerHint":"再说一次","priority":"high"},{"semanticKey":"core_obstacle","question":"谁在阻止主角？","reason":"新增问题","answerHint":"说出对手","priority":"high"}]});
    sync_setting_questions(&db,&session,"p1","premise",&turn).unwrap();
    let (count,status,question):(i64,String,String)=db.query_row("SELECT COUNT(*),MAX(CASE WHEN id='q1' THEN status END),MAX(CASE WHEN id='q1' THEN question END) FROM setting_questions",[],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).unwrap();
    assert_eq!(count,2);
    assert_eq!(status,"resolved");
    assert_eq!(question,"主角想得到什么？");
  }

  #[test]
  fn outline_questions_are_scoped_to_the_selected_node_and_not_duplicated() {
    let db=Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE outline_questions(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,semantic_key TEXT NOT NULL,question TEXT NOT NULL,original_question TEXT NOT NULL DEFAULT '',reason TEXT NOT NULL DEFAULT '',answer_hint TEXT NOT NULL DEFAULT '',priority TEXT NOT NULL DEFAULT 'medium',status TEXT NOT NULL DEFAULT 'open',author_answer TEXT NOT NULL DEFAULT '',ai_understanding TEXT NOT NULL DEFAULT '',guidance_level INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,updated_at TEXT NOT NULL); CREATE UNIQUE INDEX outline_question_semantic_idx ON outline_questions(session_id,semantic_key);").unwrap();
    seed_outline_questions(&db,"book-session","book",false,1).unwrap();
    seed_outline_questions(&db,"book-session","book",false,1).unwrap();
    let count:i64=db.query_row("SELECT COUNT(*) FROM outline_questions WHERE session_id='book-session'",[],|row|row.get(0)).unwrap();
    let first:String=db.query_row("SELECT question FROM outline_questions WHERE session_id='book-session' AND semantic_key='main_drive'",[],|row|row.get(0)).unwrap();
    assert_eq!(count,3);
    assert!(first.contains("主角"));
  }

  #[test]
  fn existing_outline_starts_with_change_instead_of_reasking_the_whole_outline() {
    let db=Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE outline_questions(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,semantic_key TEXT NOT NULL,question TEXT NOT NULL,original_question TEXT NOT NULL DEFAULT '',reason TEXT NOT NULL DEFAULT '',answer_hint TEXT NOT NULL DEFAULT '',priority TEXT NOT NULL DEFAULT 'medium',status TEXT NOT NULL DEFAULT 'open',author_answer TEXT NOT NULL DEFAULT '',ai_understanding TEXT NOT NULL DEFAULT '',guidance_level INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,updated_at TEXT NOT NULL); CREATE UNIQUE INDEX outline_question_semantic_idx ON outline_questions(session_id,semantic_key);").unwrap();
    seed_outline_questions(&db,"existing-session","chapter",true,1).unwrap();
    let keys:Vec<String>=db.prepare("SELECT semantic_key FROM outline_questions WHERE session_id='existing-session'").unwrap().query_map([],|row|row.get(0)).unwrap().collect::<Result<Vec<_>,_>>().unwrap();
    assert_eq!(keys,vec!["current_change".to_string()]);
  }

  #[test]
  fn similar_history_question_reuses_the_old_answer() {
    assert!(question_text_similar("主角在这一阶段最想完成什么？","主角这一阶段最想完成什么"));
    let db=Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE outline_sessions(id TEXT PRIMARY KEY,artifact_id TEXT NOT NULL);CREATE TABLE outline_questions(id TEXT PRIMARY KEY,session_id TEXT NOT NULL,semantic_key TEXT NOT NULL,question TEXT NOT NULL,original_question TEXT NOT NULL DEFAULT '',reason TEXT NOT NULL DEFAULT '',answer_hint TEXT NOT NULL DEFAULT '',priority TEXT NOT NULL DEFAULT 'medium',status TEXT NOT NULL DEFAULT 'open',author_answer TEXT NOT NULL DEFAULT '',ai_understanding TEXT NOT NULL DEFAULT '',guidance_level INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,updated_at TEXT NOT NULL);CREATE UNIQUE INDEX outline_question_semantic_idx ON outline_questions(session_id,semantic_key);").unwrap();
    db.execute("INSERT INTO outline_sessions VALUES('old-session','outline-1'),('new-session','outline-1')",[]).unwrap();
    db.execute("INSERT INTO outline_questions VALUES('old-question','old-session','phase_goal','这个阶段主角最想完成什么？','这个阶段主角最想完成什么？','','','high','resolved','找到污染源','主角需要找到污染源',0,'now','now')",[]).unwrap();
    sync_outline_questions(&db,"new-session",&json!({"questions":[{"semanticKey":"phase_goal","question":"主角在这个阶段的目标是什么？","priority":"high"}]})).unwrap();
    let (status,answer):(String,String)=db.query_row("SELECT status,author_answer FROM outline_questions WHERE session_id='new-session'",[],|row|Ok((row.get(0)?,row.get(1)?))).unwrap();
    assert_eq!(status,"pending_confirmation");assert_eq!(answer,"找到污染源");
  }
}
