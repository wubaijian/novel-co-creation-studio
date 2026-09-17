use super::*;

// One catalogue for the UI and request builder. Status never follows recency.
pub(crate) fn catalogue(db:&Connection,project:&str)->Result<Vec<Value>,String>{
 let mut stmt=db.prepare("SELECT id,kind,title,content,status,section,updated_at,evidence FROM (
 SELECT id,'memory' AS kind,title,content,status,category AS section,updated_at,source_text AS evidence FROM memory_items WHERE project_id=?1
 UNION ALL SELECT id,'decision',title,content,status,'',created_at,'' FROM decisions WHERE project_id=?1
 UNION ALL SELECT d.id,'setting_draft',d.title,d.content,CASE WHEN s.status='completed' AND d.status='confirmed' AND NOT EXISTS(SELECT 1 FROM memory_items m WHERE m.project_id=?1 AND m.status='confirmed' AND m.content=d.content) THEN 'archived' ELSE d.status END,d.section,d.updated_at,d.source_text FROM setting_drafts d JOIN setting_sessions s ON s.id=d.session_id AND s.project_id=d.project_id WHERE d.project_id=?1
 UNION ALL SELECT m.id,'author_note',CASE WHEN s.section LIKE 'character_profile__%' THEN COALESCE((SELECT name FROM character_profiles WHERE id=substr(s.section,20) AND project_id=?1),'人物') || '讨论' ELSE '设定讨论' END,m.content,'author_statement',s.section,m.created_at,'' FROM setting_messages m JOIN setting_sessions s ON s.id=m.session_id WHERE s.project_id=?1 AND m.role='user'
 UNION ALL SELECT m.id,'author_note','大纲讨论',m.content,'author_statement',s.artifact_id,m.created_at,'' FROM outline_messages m JOIN outline_sessions s ON s.id=m.session_id WHERE s.project_id=?1 AND m.role='user'
 UNION ALL SELECT id,'author_note','创作访谈',content,'author_statement','',created_at,'' FROM messages WHERE project_id=?1 AND role='user'
 UNION ALL SELECT t.id,'author_note',CASE WHEN json_extract(r.scope_json,'$.discussionArea')='book' THEN '本书讨论' ELSE '共创讨论 · ' || COALESCE((SELECT '第' || number || '章' FROM cowrite_chapters WHERE id=json_extract(r.scope_json,'$.chapter.id') AND project_id=?1),'未归章') END,t.input,'author_statement',json_object('requirementScope',COALESCE(json_extract(r.scope_json,'$.requirementScope'),'turn'),'chapterId',COALESCE(json_extract(r.scope_json,'$.chapter.id'),'')),t.created_at,'' FROM cowrite_turns t LEFT JOIN cowrite_requests r ON r.id=t.id WHERE t.project_id=?1 AND t.status='completed'
 UNION ALL SELECT id,kind,title,content,status,metadata_json,updated_at,'' FROM artifacts WHERE project_id=?1 AND kind IN ('setting','character','outline','continuity','voice','voice_sample','reference')
 UNION ALL SELECT id,'character_profile',name,'人物身份：' || name || '；角色：' || role,status,id,updated_at,'' FROM character_profiles WHERE project_id=?1
 UNION ALL SELECT c.id,'proposal',c.title,c.content || '；作者反馈：' || c.feedback,c.status,q.section,c.created_at,c.feedback FROM setting_candidates c JOIN setting_questions q ON q.id=c.question_id WHERE q.project_id=?1
 UNION ALL SELECT c.id,'proposal',c.title,c.content || '；作者反馈：' || c.feedback,c.status,s.artifact_id,c.created_at,c.feedback FROM outline_candidates c JOIN outline_questions q ON q.id=c.question_id JOIN outline_sessions s ON s.id=q.session_id WHERE s.project_id=?1
 ) ORDER BY updated_at DESC,id DESC").map_err(|e|e.to_string())?;
 let mut rows=stmt.query_map([project],|r|Ok(json!({"id":r.get::<_,String>(0)?,"kind":r.get::<_,String>(1)?,"title":r.get::<_,String>(2)?,"content":r.get::<_,String>(3)?,"status":r.get::<_,String>(4)?,"section":r.get::<_,String>(5)?,"updatedAt":r.get::<_,String>(6)?,"evidence":r.get::<_,String>(7)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
 for m in memory::list(db,project)?{rows.push(json!({"id":m["id"],"kind":"pending_memory","title":m["title"],"content":m["content"],"status":m["status"],"section":"","evidence":m["evidence"],"turnId":m["turnId"],"targetId":m["targetId"]}));}
 for row in &mut rows {row["authority"]=json!(authority(row));row["sourceKey"]=json!(format!("{}:{}",row["kind"].as_str().unwrap_or(""),row["id"].as_str().unwrap_or("")));if row["kind"]=="author_note"{if let Ok(meta)=serde_json::from_str::<Value>(row["section"].as_str().unwrap_or("")){row["requirementScope"]=meta["requirementScope"].clone();row["chapterId"]=meta["chapterId"].clone();}}}
 let basis=formal_basis(&rows).to_string();
 rows.extend(prose::source_rows(db,project)?);prose::filter_basis(&mut rows,&basis);
 for row in &mut rows {if row["kind"]=="prose_record"{row["authority"]=json!("prose_record");row["sourceKey"]=json!(format!("prose:{}",row["id"].as_str().unwrap_or("")));}}
 Ok(rows)
}

pub(super) fn authority(s:&Value)->&'static str{
 let status=s["status"].as_str().unwrap_or("");let kind=s["kind"].as_str().unwrap_or("");
 if matches!(status,"trashed"|"deprecated"|"rejected"|"dismissed"|"archived"|"grouped"){return "history";}
 if kind=="prose_record"{return "prose_record";}
 if kind=="voice_sample"||kind=="reference"{return "reference";}
 if kind=="author_note"{return "author_statement";}
 if kind=="decision"{return "decision_record";}
 if kind=="character_profile"{return "identity";}
 if kind=="pending_memory"{return if status=="confirmed"{"processed"}else{"pending"};}
 if matches!(status,"confirmed"|"final"){return "confirmed";}
 "candidate"
}

pub(super) fn select(all:&[Value],input:&str)->Vec<Value>{
 let chars:Vec<_>=input.chars().filter(|c|!c.is_whitespace()).collect();
 let terms:Vec<String>=chars.windows(2).map(|w|w.iter().collect()).collect();
 let mut notes:Vec<_>=all.iter().filter(|s|s["kind"]=="author_note").collect();
 // Recent notes plus lexical retrieval; every original remains searchable in the catalogue.
 let mut ranked=notes.clone();ranked.sort_by_key(|s|std::cmp::Reverse(terms.iter().filter(|t|s["content"].as_str().unwrap_or("").contains(t.as_str())).count()));
 notes.truncate(24);
 for row in ranked.into_iter().take(16){if terms.iter().any(|t|row["content"].as_str().unwrap_or("").contains(t.as_str()))&&!notes.iter().any(|s|s["id"]==row["id"]){notes.push(row);}}
 let mut result=Vec::new();
 for s in all {
  let a=authority(s);
  if matches!(s["kind"].as_str(),Some("voice"|"voice_sample"|"reference")){continue;}
  if a=="processed"{continue;}
  // Rejections are contextual records, not permanent prohibitions or positive rules.
  if a=="history" {if s["kind"]=="pending_memory"||s["kind"]=="proposal"||s["kind"]=="decision"{result.push(s.clone());}continue;}
  if s["kind"]=="author_note"&&!notes.iter().any(|n|n["id"]==s["id"]){continue;}
  // Exact duplicates of confirmed setting drafts retain their source links, not a second rule.
  if s["kind"]=="setting_draft"&&a=="confirmed"&&all.iter().any(|m|m["kind"]=="memory"&&authority(m)=="confirmed"&&m["content"]==s["content"]){continue;}
  result.push(s.clone());
 }
 // Only optional context is bounded. Never shorten formal rules or split an
 // optional record into a fragment that could reverse its meaning.
 let mut optional:Vec<_>=result.iter().filter(|s|!matches!(authority(s),"confirmed"|"identity"|"prose_record")).cloned().collect();
 optional.sort_by_key(|s|std::cmp::Reverse(long_memory::relevance(input,&format!("{} {}",s["title"].as_str().unwrap_or(""),s["content"].as_str().unwrap_or("")))));
 let mut budget=long_memory::OPTIONAL_BUDGET;let mut kept=Vec::new();
 for row in optional {let size=row.to_string().chars().count();if size<=budget{budget-=size;kept.push(row);}}
 result.retain(|s|matches!(authority(s),"confirmed"|"identity"|"prose_record")||kept.contains(s));
 // No count limit on confirmed setting/character records. Voice is appended explicitly. Conflicting candidates stay labelled.
 result.sort_by_key(|s|match authority(s){"confirmed"=>0,"identity"=>1,"candidate"|"pending"=>2,"author_statement"=>3,"reference"=>4,_=>5});
 result
}

pub(super) fn manifest(sources:&[Value])->Value{json!(sources.iter().map(|s|json!({"id":s["id"],"sourceKey":s["sourceKey"],"kind":s["kind"],"title":s["title"],"status":s["status"],"authority":s["authority"],"updatedAt":s["updatedAt"],"content":s["content"],"evidence":s["evidence"]})).collect::<Vec<_>>())}

pub(super) fn formal_basis(all:&[Value])->Value{let mut rows:Vec<_>=all.iter().filter(|s|authority(s)=="confirmed"&&s["kind"]!="voice").cloned().collect();rows.sort_by_key(|s|s["sourceKey"].as_str().unwrap_or("").to_string());manifest(&rows)}

pub(super) fn still_current(db:&Connection,project:&str,snapshot:&Value)->Result<bool,String>{
 if !snapshot.is_object(){return Ok(true);}
 if snapshot["editScope"]["lengthTarget"].is_object()&&snapshot["editScope"]["lengthTarget"]!=length::target(db,project,snapshot["editScope"]["chapter"]["id"].as_str().unwrap_or(""))?{return Ok(false);}
 if snapshot["characterNames"].is_array()&&snapshot["characterNames"]!=json!(naming::list(db,project)?){return Ok(false);}
 let all=catalogue(db,project)?;
 if snapshot["voiceBasis"].is_object(){let config=voice::writing_context(db,project,snapshot["voiceBasis"]["chapterId"].as_str().unwrap_or(""))?;if config!=snapshot["voiceBasis"]{return Ok(false);}}
 if snapshot["formalBasis"].is_array()&&snapshot["formalBasis"]!=formal_basis(&all){return Ok(false);}
 let read_basis=if snapshot["sourceReadBasis"].is_array(){&snapshot["sourceReadBasis"]}else{&snapshot["sources"]};
 for sent in read_basis.as_array().into_iter().flatten(){if matches!(sent["kind"].as_str(),Some("active_voice"|"selected_reference")){continue;}if !all.iter().any(|s|s["sourceKey"]==sent["sourceKey"]&&s["content"]==sent["content"]&&s["status"]==sent["status"]&&s["updatedAt"]==sent["updatedAt"]){return Ok(false);}}
 let notes=history::notes(db,project)?;for n in snapshot["discussionNotes"].as_array().into_iter().flatten(){if !notes.iter().any(|s|s["id"]==n["id"]&&s["revision"]==n["revision"]&&s["status"]=="active"){return Ok(false);}}
 Ok(true)
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn unselected_voice_is_excluded_and_other_characters_remain(){
  let mut all=vec![json!({"id":"formal","kind":"voice","status":"confirmed","content":"短句留白"}),json!({"id":"father","kind":"character","status":"confirmed","content":"父亲是医生"})];
  for i in 0..40{all.insert(0,json!({"id":i.to_string(),"kind":"voice","status":"provisional","content":"华丽候选"}));}
  let selected=select(&all,"他父亲出场");assert!(!selected.iter().any(|s|s["id"]=="formal"));assert!(selected.iter().any(|s|s["id"]=="father"));assert_eq!(authority(&all[0]),"candidate");
 }
 #[test]fn completed_setting_sessions_and_independent_artifacts_are_read(){
  let db=tests_db();db.execute_batch("INSERT INTO setting_sessions VALUES('s','p','world','completed');INSERT INTO setting_drafts VALUES('d','p','s','规则','教堂不能杀人','confirmed','world','now','作者原话');INSERT INTO artifacts VALUES('a','p','character','父亲','他怕火','confirmed','{}','now','now');INSERT INTO artifacts VALUES('x','q','setting','另一本','不能混入','confirmed','{}','now','now');").unwrap();
  let all=catalogue(&db,"p").unwrap();assert!(all.iter().any(|s|s["id"]=="d"));assert!(all.iter().any(|s|s["id"]=="a"));assert!(!all.iter().any(|s|s["id"]=="x"));
 }
 pub(super)fn tests_db()->Connection{let db=super::super::tests::test_db();super::super::workflow_tests::add_source_tables(&db);db}
 #[test]fn old_relevant_notes_are_retrieved_without_promoting_ai_or_rejections(){
  let mut all=vec![json!({"id":"old","kind":"author_note","content":"父亲害怕火","status":"author_statement"})];for i in 0..70{all.insert(0,json!({"id":i.to_string(),"kind":"author_note","content":"别的事","status":"author_statement"}));}
  all.push(json!({"id":"no","kind":"pending_memory","status":"dismissed","content":"不采用的选择"}));let selected=select(&all,"父亲");assert!(selected.iter().any(|s|s["id"]=="old"));assert_eq!(authority(selected.iter().find(|s|s["id"]=="no").unwrap()),"history");
 }
 #[test]fn late_reply_is_alternate_when_source_changes_without_chapter_revision(){
  let mut db=tests_db();ensure_state(&db,"p").unwrap();let all=catalogue(&db,"p").unwrap();let snapshot=json!({"sources":select(&all,""),"formalBasis":formal_basis(&all)});let scope=json!({"mode":"new","contextSnapshot":snapshot});begin_turn(&mut db,"p","t","写一稿",0,"","",&scope).unwrap();
  db.execute("UPDATE memory_items SET content='人物已改变' WHERE id='m'",[]).unwrap();let reply=complete_turn(&mut db,"p","t",0,"",json!({"action":"write","title":"候选","draft":"按照旧规则写出的稿子","reply":"试写"})).unwrap();assert_eq!(reply["savedAsAlternate"],true);assert_eq!(reply["sourceSnapshotStale"],true);
 }
 #[test]fn old_completed_turns_can_be_retrieved_with_local_scope_preserved(){
  let mut db=tests_db();ensure_state(&db,"p").unwrap();begin_turn(&mut db,"p","old","父亲这一段不要用比喻",0,"","",&json!({"mode":"talk","chapter":{"id":"c"},"requirementScope":"turn"})).unwrap();complete_turn(&mut db,"p","old",0,"",json!({"action":"talk","reply":"这次调整"})).unwrap();let all=catalogue(&db,"p").unwrap();let n=all.iter().find(|s|s["id"]=="old").unwrap();assert_eq!(n["requirementScope"],"turn");assert_eq!(n["chapterId"],"c");assert_eq!(n["authority"],"author_statement");
 }
 #[test]fn source_manifest_is_a_snapshot_not_a_live_title_lookup(){let mut all=vec![json!({"id":"a","kind":"setting","sourceKey":"setting:a","title":"旧标题","content":"旧内容","status":"confirmed","updatedAt":"v1"})];let saved=manifest(&all);all[0]["title"]=json!("新标题");all[0]["content"]=json!("新内容");assert_eq!(saved[0]["title"],"旧标题");assert_eq!(saved[0]["content"],"旧内容");}
 #[test]fn rejected_legacy_options_keep_the_authors_reason(){let db=tests_db();db.execute_batch("INSERT INTO setting_questions VALUES('q','p','character');INSERT INTO setting_candidates VALUES('no','q','守护与背叛','不合适的方向','rejected','主角不是被动守护','now');").unwrap();let all=catalogue(&db,"p").unwrap();let sent=select(&all,"方向");let s=sent.iter().find(|s|s["id"]=="no").unwrap();assert_eq!(s["authority"],"history");assert!(s["content"].as_str().unwrap().contains("主角不是被动守护"));}
}
