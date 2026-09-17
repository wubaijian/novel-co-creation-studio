//! End-to-end storage/HTTP contract checks. Only the model endpoint is a local
//! fixture; no installed app database, configured model, or credential is read.
use super::*;
use std::io::{Read, Write};

fn model_fixture(protocol: &str, status: u16, response: Value, context: &Value) -> Result<Value, String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(std::time::Instant::now() < deadline, "fixture received no request");
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(e) => panic!("{e}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        let mut bytes = Vec::new();
        let (header, body) = loop {
            let mut buf = [0; 4096];
            let n = stream.read(&mut buf).unwrap();
            assert_ne!(n, 0);
            bytes.extend_from_slice(&buf[..n]);
            if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                let header = String::from_utf8(bytes[..end].to_vec()).unwrap();
                let length: usize = header.lines().find_map(|l| {
                    let (name, value) = l.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse().unwrap())
                }).unwrap();
                if bytes.len() >= end + 4 + length {
                    break (header, serde_json::from_slice::<Value>(&bytes[end + 4..end + 4 + length]).unwrap());
                }
            }
        };
        let text = response.to_string();
        write!(stream, "HTTP/1.1 {status} Fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).unwrap();
        (header, body)
    });
    let provider = Provider {id:"fixture".into(), provider_id:"fixture".into(),name:"测试".into(),label:"测试".into(),protocol:protocol.into(),base_url:format!("http://{address}/v1"),model:"fixture-model".into(),configured:true};
    let result = tauri::async_runtime::block_on(async {
        let data=cowrite_response(&provider,"fictional-test-key",context).await?;
        replies::parse(&response_text(&data)?)
    });
    let (header, body) = server.join().unwrap();
    assert_eq!(body["model"], "fixture-model");
    if protocol == "responses" {
        assert!(header.starts_with("POST /v1/responses "));
        assert_eq!(body["store"], false);
        assert_eq!(body["instructions"], writing::system(context).unwrap());
        assert_eq!(serde_json::from_str::<Value>(body["input"].as_str().unwrap()).unwrap(), long_memory::model_payload(context));
    } else {
        assert!(header.starts_with("POST /v1/chat/completions "));
        assert_eq!(body["response_format"]["type"], "json_object");
        assert_eq!(body["messages"][0]["content"], writing::system(context).unwrap());
        assert_eq!(serde_json::from_str::<Value>(body["messages"][1]["content"].as_str().unwrap()).unwrap(), long_memory::model_payload(context));
    }
    result
}

struct TempDatabase(std::path::PathBuf);

#[test]
fn writing_methods_reach_both_protocols_in_one_request_with_original_context() {
    for protocol in ["responses","chat-completions"] {
        for mode in ["new","talk","range","append"] {
            let mut context=json!({"memorySchemaVersion":1,"editScope":{"mode":mode},"latestAuthorRequest":"测试方向","sources":[{"kind":"active_voice","content":"温暖克制"}],"currentDraft":{"content":"原稿"}});
            writing::prepare(&mut context).unwrap();
            let reply=json!({"action":"talk","reply":"模拟回复"});
            let response=if protocol=="responses"{json!({"output_text":reply.to_string()})}else{json!({"choices":[{"message":{"content":reply.to_string()}}]})};
            assert_eq!(model_fixture(protocol,200,response,&context).unwrap(),reply);
            assert_eq!(context["sources"][0]["content"],"温暖克制");
        }
    }
}
impl TempDatabase {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("novel-workflow-{}.sqlite3", Uuid::new_v4()));
        tests::test_db().execute("VACUUM INTO ?1", [path.to_str().unwrap()]).unwrap();
        Self(path)
    }
    fn open(&self) -> Connection { Connection::open(&self.0).unwrap() }
}
impl Drop for TempDatabase {
    fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); }
}

pub(super) fn add_source_tables(db: &Connection) {
    db.execute_batch("CREATE TABLE setting_sessions(id TEXT,project_id TEXT,section TEXT,status TEXT);
        CREATE TABLE setting_drafts(id TEXT,project_id TEXT,session_id TEXT,title TEXT,content TEXT,status TEXT,section TEXT,updated_at TEXT,source_text TEXT);
        CREATE TABLE setting_messages(id TEXT,session_id TEXT,role TEXT,content TEXT,created_at TEXT);
        CREATE TABLE character_profiles(id TEXT,name TEXT,project_id TEXT,role TEXT,status TEXT,updated_at TEXT);
        CREATE TABLE outline_sessions(id TEXT,project_id TEXT,artifact_id TEXT);
        CREATE TABLE outline_messages(id TEXT,session_id TEXT,role TEXT,content TEXT,created_at TEXT);
        CREATE TABLE messages(id TEXT,project_id TEXT,role TEXT,content TEXT,created_at TEXT);
        CREATE TABLE decisions(id TEXT,project_id TEXT,title TEXT,content TEXT,status TEXT,created_at TEXT);
        CREATE TABLE setting_candidates(id TEXT,question_id TEXT,title TEXT,content TEXT,status TEXT,feedback TEXT,created_at TEXT);
        CREATE TABLE setting_questions(id TEXT,project_id TEXT,section TEXT);
        CREATE TABLE outline_candidates(id TEXT,question_id TEXT,title TEXT,content TEXT,status TEXT,feedback TEXT,created_at TEXT);
        CREATE TABLE outline_questions(id TEXT,session_id TEXT);
        INSERT INTO memory_items VALUES('m','p','character','林舟的胆量','林舟不怕黑。','confirmed','测试原话','','now','now');
        INSERT INTO messages VALUES('author','p','user','林舟负责修灯。','now');
        INSERT INTO messages VALUES('guess','p','assistant','林舟其实是城主。','now');
        INSERT INTO messages VALUES('other','q','user','另一本书的秘密。','now');").unwrap();
}

fn round(db: &mut Connection, id: &str, input: &str, model_reply: Value) -> Value {
    let (base_id, revision): (String, i64) = db.query_row("SELECT current_id,revision FROM cowrite_state WHERE project_id='p'", [], |r| Ok((r.get(0)?,r.get(1)?))).unwrap();
    let base = if base_id.is_empty() { String::new() } else { versions::read_draft(db,"p",&base_id).unwrap().1 };
    let mut scope = editing::scope(input,&base,None).unwrap();
    scope["chapter"]=chapters::context(db,"p").unwrap();
    begin_turn(db,"p",id,input,revision,&base_id,&base,&scope).unwrap();
    let selected = selected_sources(&sources(db,"p").unwrap(), "");
    assert!(selected.iter().any(|s| s["id"] == "m"));
    assert!(selected.iter().any(|s| s["id"] == "author"));
    assert!(!selected.iter().any(|s| s["id"] == "guess" || s["id"] == "other"));
    let context = json!({"latestAuthorRequest":input,"intent":explicit_intent(input),"currentDraft":{"id":base_id,"content":base},"editScope":scope,"sources":selected});
    let raw = model_fixture("chat-completions",200,json!({"choices":[{"finish_reason":"stop","message":{"content":model_reply.to_string()}}]}),&context).unwrap();
    let mut reply = validate_reply(raw,explicit_intent(input)).unwrap();
    editing::assemble(&base,&scope,&mut reply).unwrap();
    let saved = complete_turn(db,"p",id,revision,"",reply.clone()).unwrap();
    assert_eq!(complete_turn(db,"p",id,revision,"",reply).unwrap(),saved);
    saved
}

#[test]
fn idea_revision_adoption_memory_and_reopen_use_real_storage_and_http() {
    let file = TempDatabase::new();
    let mut db = file.open();
    add_source_tables(&db);
    ensure_state(&db,"p").unwrap();
    let v1 = round(&mut db,"first","不要写得太华丽，帮我写一段林舟修灯。",json!({"action":"write","title":"修灯","draft":"林舟推开门。\n\n他放下工具。\n\n灯忽然亮了。\n\n他转身走了。","reply":"试写已完成","nextStep":"说说哪里想改"}));
    let first = v1["artifactId"].as_str().unwrap();
    versions::adopt(&mut db,"p",first,1).unwrap();
    let v2 = round(&mut db,"edit","保留前半段，后半段重写。",json!({"action":"edit","title":"修灯","replacement":"灯仍旧不亮。\n\n林舟摸黑蹲了下来。","reply":"保留前半段，改了后半段","nextStep":"可以继续写"}));
    let second = v2["artifactId"].as_str().unwrap();
    assert!(v2["draft"].as_str().unwrap().starts_with("林舟推开门。\n\n他放下工具。\n\n"));
    versions::adopt(&mut db,"p",second,3).unwrap();
    versions::undo(&mut db,"p",second,4).unwrap();
    let v3 = round(&mut db,"append","接着往下写。",json!({"action":"append","title":"修灯","addition":"门外有人在等他。","reply":"沿着选定的第一版续写","nextStep":"看看这次发展"}));
    assert!(v3["draft"].as_str().unwrap().starts_with(v1["draft"].as_str().unwrap()));
    let note = round(&mut db,"talk","先聊聊，林舟其实怕黑。",json!({"action":"talk","reply":"记下了这个变化，等你核对","nextStep":"可以稍后确认","memoryChanges":[{"category":"character","title":"林舟怕黑","content":"林舟其实怕黑。","evidence":"林舟其实怕黑","targetId":"m","impact":"可能影响修灯时的心理描写"}]}));
    assert_eq!(memory::formal(&db,"p").unwrap()[0]["content"],"林舟不怕黑。");
    let change_id = note["memoryChangeIds"][0].as_str().unwrap();
    let review = memory::review(&db,"p",change_id).unwrap();
    memory::resolve(&mut db,"p",memory::Decision {change_id:change_id.into(),accept:true,basis:review["basis"].as_str().unwrap().into(),title:"林舟怕黑".into(),content:"林舟其实怕黑。".into(),category:"character".into(),target_id:"m".into(),checked:true}).unwrap();
    drop(db);
    let db = file.open();
    init(&db).unwrap();
    assert_eq!(turns(&db,"p").unwrap().len(),4);
    assert_eq!(versions::list(&db,"p").unwrap().len(),3);
    assert_eq!(db.query_row("SELECT COUNT(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),3);
    assert_eq!(db.query_row("SELECT adopted_id FROM cowrite_heads",[],|r|r.get::<_,String>(0)).unwrap(),first);
    assert_eq!(db.query_row("SELECT current_id FROM cowrite_state",[],|r|r.get::<_,String>(0)).unwrap(),v3["artifactId"].as_str().unwrap());
    assert_eq!(versions::read_draft(&db,"p",first).unwrap().1,v1["draft"].as_str().unwrap());
    assert_eq!(memory::formal(&db,"p").unwrap()[0]["content"],"林舟其实怕黑。");
    assert_eq!(db.query_row("SELECT content FROM memory_items WHERE id='m'",[],|r|r.get::<_,String>(0)).unwrap(),"林舟不怕黑。");
    assert_eq!(db.query_row("PRAGMA integrity_check",[],|r|r.get::<_,String>(0)).unwrap(),"ok");
}

#[test]
fn http_errors_and_incomplete_replies_are_not_accepted_as_prose() {
    let context = json!({"fixture":true});
    assert!(model_fixture("chat-completions",429,json!({"error":"fixture limit"}),&context).unwrap_err().contains("429"));
    assert!(model_fixture("chat-completions",200,json!({"choices":[{"finish_reason":"length","message":{"content":"partial"}}]}),&context).is_err());
    assert!(model_fixture("chat-completions",200,json!({"choices":[{"message":{"content":"not-json"}}]}),&context).is_err());
    let reply = json!({"action":"talk","reply":"继续讨论","nextStep":"说说想法"});
    assert_eq!(model_fixture("responses",200,json!({"status":"completed","output":[{"type":"reasoning","summary":[]},{"type":"message","content":[{"type":"output_text","text":reply.to_string()}]}]}),&context).unwrap(),reply);
}

#[test]
fn request_preparation_is_atomic_and_cannot_restart_completed_turns() {
    let mut db=tests::test_db();ensure_state(&db,"p").unwrap();
    assert!(begin_turn(&mut db,"p","bad","改稿",0,"missing","正文",&json!({"mode":"auto"})).is_err());
    assert_eq!(db.query_row("SELECT COUNT(*) FROM cowrite_turns",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    assert_eq!(db.query_row("SELECT COUNT(*) FROM cowrite_requests",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    begin_turn(&mut db,"p","done","先聊聊",0,"","",&json!({"mode":"talk"})).unwrap();
    complete_turn(&mut db,"p","done",0,"",json!({"action":"talk","reply":"聊聊","nextStep":"继续"})).unwrap();
    assert!(begin_turn(&mut db,"p","done","先聊聊",1,"","",&json!({"mode":"talk"})).is_err());
    assert_eq!(turns(&db,"p").unwrap()[0]["status"],"completed");
}

#[test]
fn style_constraints_do_not_block_writing_but_explicit_discussion_does() {
    for input in ["不要写得太华丽，直接写一段。","不要写成流水账，帮我写一版。"] {assert_eq!(explicit_intent(input),"write");}
    for input in ["先聊聊，不写正文。","这次不要写，讨论方向。","先别写。","请不要写正文。"] {assert_eq!(explicit_intent(input),"talk");}
}

fn current_revision(db:&Connection)->i64{db.query_row("SELECT revision FROM cowrite_state WHERE project_id='p'",[],|r|r.get(0)).unwrap()}

#[test]
fn browsing_candidate_never_changes_used_preceding_prose(){
 let mut db=tests::test_db();add_source_tables(&db);ensure_state(&db,"p").unwrap();
 let c=chapters::open(&mut db,"p","first","",0).unwrap();
 let a=round(&mut db,"a","帮我写第一章",json!({"action":"write","title":"A","draft":"使用稿A","reply":"完成","nextStep":"继续"}));
 let rev=current_revision(&db);versions::adopt(&mut db,"p",a["artifactId"].as_str().unwrap(),rev).unwrap();
 let b=round(&mut db,"b","整稿再试一版",json!({"action":"write","title":"B","draft":"候选稿B","reply":"完成","nextStep":"继续"}));
 chapters::select_version(&db,"p",b["artifactId"].as_str().unwrap()).unwrap();
 let list=chapters::list(&db,"p").unwrap();assert_eq!(list[0]["usedId"],a["artifactId"]);assert_eq!(list[0]["currentId"],b["artifactId"]);
 let rev=current_revision(&db);chapters::open(&mut db,"p","next",c["id"].as_str().unwrap(),rev).unwrap();
 assert_eq!(chapters::context(&db,"p").unwrap()["precedingChapters"][0]["content"],"使用稿A");
}

#[test]
fn first_second_chapter_versions_context_and_restart_stay_separate(){
    let file=TempDatabase::new();let mut db=file.open();add_source_tables(&db);ensure_state(&db,"p").unwrap();
    let first=chapters::open(&mut db,"p","first","",0).unwrap();let c1=first["id"].as_str().unwrap();
    assert!(chapters::open(&mut db,"p","next",c1,1).is_err());
    let v1=round(&mut db,"c1-v1","帮我写第一章",json!({"action":"write","title":"旧灯","draft":"林舟推门走进修灯铺。\n\n他把工具放在桌上。","reply":"第一章初稿","nextStep":"可以修改或开始下一章"}));
    let v2=round(&mut db,"c1-v2","整稿再试一版",json!({"action":"write","title":"旧灯","draft":"林舟推门走进修灯铺。\n\n他终于修亮了旧灯，带着灯走向码头。","reply":"改了第一章","nextStep":"可以开始下一章"}));
    assert_eq!(chapters::list(&db,"p").unwrap().len(),1);
    assert_eq!(chapters::list(&db,"p").unwrap()[0]["draftIds"].as_array().unwrap().len(),2);
    let rev=current_revision(&db);versions::adopt(&mut db,"p",v2["artifactId"].as_str().unwrap(),rev).unwrap();
    let rev=current_revision(&db);let second=chapters::open(&mut db,"p","next",c1,rev).unwrap();let c2=second["id"].as_str().unwrap();
    let context=chapters::context(&db,"p").unwrap();
    assert_eq!(context["number"],2);assert_eq!(context["precedingChapters"].as_array().unwrap().len(),1);
    assert_eq!(context["precedingChapters"][0]["artifactId"],v2["artifactId"]);
    assert_eq!(context["precedingChapters"][0]["content"],v2["draft"]);
    assert_eq!(context["precedingChapters"][0]["status"],"draft");
    let second_draft=round(&mut db,"c2-v1","帮我写第二章",json!({"action":"write","title":"码头","draft":"码头有人拦住林舟，盯住了他手里的旧灯。","reply":"第二章初稿","nextStep":"说说哪里想改"}));
    assert_eq!(second_draft["draft"],"码头有人拦住林舟，盯住了他手里的旧灯。");
    let versions=versions::list(&db,"p").unwrap();let v=versions.iter().find(|v|v["id"]==second_draft["artifactId"]).unwrap();
    assert_eq!(v["ordinal"],1);assert_eq!(v["parentId"],"");assert_ne!(v["rootId"],v1["artifactId"]);
    let rev=current_revision(&db);chapters::open(&mut db,"p","next",c1,rev).unwrap();assert_eq!(chapters::list(&db,"p").unwrap().len(),2);
    let rev=current_revision(&db);chapters::open(&mut db,"p","select",c1,rev).unwrap();
    assert_eq!(chapters::active(&db,"p").unwrap().unwrap()["currentId"],v2["artifactId"]);
    let rev=current_revision(&db);versions::adopt(&mut db,"p",v1["artifactId"].as_str().unwrap(),rev).unwrap();
    let rev=current_revision(&db);versions::adopt(&mut db,"p",v2["artifactId"].as_str().unwrap(),rev).unwrap();
    let rev=current_revision(&db);versions::undo(&mut db,"p",v2["artifactId"].as_str().unwrap(),rev).unwrap();
    let rev=current_revision(&db);chapters::open(&mut db,"p","select",c2,rev).unwrap();
    assert_eq!(chapters::context(&db,"p").unwrap()["precedingChapters"][0]["artifactId"],v1["artifactId"]);
    assert!(chapters::open(&mut db,"q","select",c1,0).is_err());
    drop(db);let db=file.open();init(&db).unwrap();
    assert_eq!(chapters::active(&db,"p").unwrap().unwrap()["id"],c2);
    let history=turns(&db,"p").unwrap();assert_eq!(history.iter().filter(|t|t["chapterId"]==c1).count(),2);assert_eq!(history.iter().filter(|t|t["chapterId"]==c2).count(),1);
    assert_eq!(chapters::list(&db,"p").unwrap().len(),2);
    assert_eq!(versions::read_draft(&db,"p",v1["artifactId"].as_str().unwrap()).unwrap().1,v1["draft"].as_str().unwrap());
    assert_eq!(memory::formal(&db,"p").unwrap()[0]["content"],"林舟不怕黑。");
}

#[test]
fn a_late_reply_keeps_its_original_chapter_and_never_selects_it(){
    let mut db=tests::test_db();add_source_tables(&db);ensure_state(&db,"p").unwrap();
    let c1=chapters::open(&mut db,"p","first","",0).unwrap();
    let first=round(&mut db,"base","帮我写第一章",json!({"action":"write","title":"第一稿","draft":"原来的第一章。","reply":"完成","nextStep":"继续"}));
    let rev=current_revision(&db);versions::adopt(&mut db,"p",first["artifactId"].as_str().unwrap(),rev).unwrap();
    let scope=json!({"mode":"whole","chapter":chapters::context(&db,"p").unwrap()});let rev=current_revision(&db);
    begin_turn(&mut db,"p","late","重写整稿",rev,first["artifactId"].as_str().unwrap(),"原来的第一章。",&scope).unwrap();
    let c2=chapters::open(&mut db,"p","next",c1["id"].as_str().unwrap(),rev).unwrap();
    let late=complete_turn(&mut db,"p","late",rev,"",json!({"action":"write","title":"重写","draft":"迟到的第一章新稿。","reply":"已修改","nextStep":"看看"})).unwrap();
    assert_eq!(late["savedAsAlternate"],true);
    assert_eq!(chapters::active(&db,"p").unwrap().unwrap()["id"],c2["id"]);
    let list=chapters::list(&db,"p").unwrap();assert_eq!(list[0]["draftIds"].as_array().unwrap().len(),2);assert_eq!(list[1]["draftIds"].as_array().unwrap().len(),0);
    assert_eq!(db.query_row("SELECT current_id FROM cowrite_state WHERE project_id='p'",[],|r|r.get::<_,String>(0)).unwrap(),"");
}

#[test]
fn asking_for_next_chapter_never_appends_it_to_current_prose(){
    assert_eq!(editing::scope("接着写下一章","第一章正文",None).unwrap()["mode"],"clarify");
    assert_eq!(editing::scope("继续写本章","第一章正文",None).unwrap()["mode"],"append");
}

#[test]
fn changed_preceding_prose_saves_next_chapter_only_as_alternate(){
    let mut db=tests::test_db();add_source_tables(&db);ensure_state(&db,"p").unwrap();
    let c1=chapters::open(&mut db,"p","first","",0).unwrap();
    let first=round(&mut db,"first-body","帮我写第一章",json!({"action":"write","title":"灯","draft":"林舟拿起旧灯。","reply":"已写","nextStep":"继续"}));
    let rev=current_revision(&db);versions::adopt(&mut db,"p",first["artifactId"].as_str().unwrap(),rev).unwrap();
    let rev=current_revision(&db);let c2=chapters::open(&mut db,"p","next",c1["id"].as_str().unwrap(),rev).unwrap();
    let scope=json!({"mode":"new","chapter":chapters::context(&db,"p").unwrap()});let rev=current_revision(&db);
    begin_turn(&mut db,"p","second-body","帮我写第二章",rev,"","",&scope).unwrap();
    db.execute("UPDATE artifacts SET content='林舟没有拿走旧灯。' WHERE id=?1",[first["artifactId"].as_str().unwrap()]).unwrap();
    let reply=complete_turn(&mut db,"p","second-body",rev,"",json!({"action":"write","title":"码头","draft":"林舟提灯到了码头。","reply":"已写","nextStep":"继续"})).unwrap();
    assert_eq!(reply["savedAsAlternate"],true);
    let active=chapters::active(&db,"p").unwrap().unwrap();assert_eq!(active["id"],c2["id"]);assert_eq!(active["currentId"],"");assert_eq!(active["draftIds"].as_array().unwrap().len(),1);
    assert!(chapters::open(&mut db,"p","next",c2["id"].as_str().unwrap(),rev).is_err());
}
