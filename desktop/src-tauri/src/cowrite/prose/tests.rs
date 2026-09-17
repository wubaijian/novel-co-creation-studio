use super::*;
fn db()->Connection{
 let db=super::super::tests::test_db();super::super::workflow_tests::add_source_tables(&db);
 db.execute_batch("DROP TABLE character_profiles;CREATE TABLE character_profiles(id TEXT PRIMARY KEY,project_id TEXT,name TEXT,role TEXT,status TEXT,created_at TEXT,updated_at TEXT,UNIQUE(project_id,name));INSERT INTO character_profiles VALUES('hero','p','林舟','protagonist','active','now','now');INSERT INTO character_names VALUES('hero','p','主角','林舟','confirmed','now');").unwrap();ensure_state(&db,"p").unwrap();db
}
fn draft(db:&Connection,id:&str,body:&str){db.execute("INSERT INTO artifacts VALUES(?1,'p','chapter','测试章',?2,'draft','{}','now','now')",params![id,body]).unwrap();versions::ensure_version(db,"p",id).unwrap();}
fn fact(name:&str,field:&str,value:&str,quote:&str)->Value{json!({"kind":"character","name":name,"field":field,"value":value,"quote":quote,"certainty":"explicit","targetId":"","change":"supplement","conflicts":[],"concern":""})}
fn store(db:&mut Connection,a:&str,items:Vec<Value>)->String{
 let id=Uuid::new_v4().to_string();let (_,text,_)=versions::read_draft(db,"p",a).unwrap();let basis=formal(db,"p").unwrap();
 let checked=extraction::validate(json!({"complete":true,"facts":items}),&text,&serde_json::from_str(&basis).unwrap(),&identities(db,"p").unwrap()).unwrap();
 db.execute("INSERT INTO prose_runs(id,project_id,artifact_id,snapshot,basis,status,created_at) VALUES(?1,'p',?2,?3,?4,'running','now')",params![id,a,text,basis]).unwrap();
 extraction::finish(db,"p",&id,checked).unwrap();id
}
fn rev(db:&Connection)->i64{db.query_row("SELECT revision FROM cowrite_state WHERE project_id='p'",[],|r|r.get(0)).unwrap()}
fn adopt(db:&mut Connection,a:&str){let r=rev(db);versions::adopt(db,"p",a,r).unwrap();}
fn decision(db:&Connection,a:&str,id:&str,choice:&str)->Decision{let p=preview(db,"p",a).unwrap();let f=p["facts"].as_array().unwrap().iter().find(|f|f["id"]==id).unwrap();Decision{fact_id:id.into(),decision:choice.into(),value:f["value"].as_str().unwrap().into(),target_id:f["targetId"].as_str().unwrap().into(),expected_basis:p["basis"].as_str().unwrap().into(),expected_content:p["content"].as_str().unwrap().into()}}
#[test]fn candidate_is_not_formal_and_adoption_populates_one_profile(){
 let mut db=db();draft(&db,"a","艾拉修女推开教堂的门。艾拉戴着蓝色围巾。");
 store(&mut db,"a",vec![fact("艾拉","身份","艾拉是修女。","艾拉修女推开教堂的门。"),fact("艾拉","衣着","艾拉戴蓝色围巾。","艾拉戴着蓝色围巾。")]);
 assert_eq!(records(&db,"p").unwrap()[0]["status"],"candidate");assert!(source_rows(&db,"p").unwrap().is_empty());assert_eq!(identities(&db,"p").unwrap().len(),1);
 let original=memory::formal(&db,"p").unwrap();adopt(&mut db,"a");assert_eq!(memory::formal(&db,"p").unwrap(),original);
 assert_eq!(db.query_row("SELECT count(*) FROM character_profiles WHERE name='艾拉'",[],|r|r.get::<_,i64>(0)).unwrap(),1);
 let sources=context::catalogue(&db,"p").unwrap();let derived:Vec<_>=sources.iter().filter(|s|s["kind"]=="prose_record").collect();assert_eq!(derived.len(),1);assert_eq!(derived[0]["authority"],"prose_record");assert!(derived[0]["content"].as_str().unwrap().contains("围巾"));
 adopt(&mut db,"a");assert_eq!(db.query_row("SELECT count(*) FROM character_profiles WHERE name='艾拉'",[],|r|r.get::<_,i64>(0)).unwrap(),1);
}
#[test]fn aliases_merge_only_if_established_ambiguous_alias_waits(){
 let mut db=db();draft(&db,"a","主角林舟手握铜灯。林舟先生穿着旧衣。");
 store(&mut db,"a",vec![fact("主角","物品","主角手握铜灯。","主角林舟手握铜灯。"),fact("林舟先生","衣着","林舟先生穿旧衣。","林舟先生穿着旧衣。")]);adopt(&mut db,"a");
 let records=records(&db,"p").unwrap();assert_eq!(records[0]["targetId"],"hero");assert_eq!(records[1]["status"],"pending");assert_eq!(identities(&db,"p").unwrap().len(),1);
 let mut d=decision(&db,"a",records[1]["id"].as_str().unwrap(),"confirmed");d.target_id="hero".into();decide(&mut db,"p","a",d).unwrap();
 assert_eq!(source_rows(&db,"p").unwrap().len(),1);assert_eq!(identities(&db,"p").unwrap().len(),1);
}
#[test]fn conflicts_uncertainty_and_invented_quotes_do_not_silently_enter(){
 let mut db=db();draft(&db,"a","林舟害怕黑夜。林舟说他是城主。艾拉修女推开教堂的门。");
 let basis:Value=serde_json::from_str(&formal(&db,"p").unwrap()).unwrap();let key=basis[0]["sourceKey"].clone();
 let mut c=fact("林舟","胆量","林舟怕黑。","林舟害怕黑夜。");c["change"]=json!("conflict");c["conflicts"]=json!([{"sourceKey":key,"quote":"林舟不怕黑。"}]);
 let mut rumour=fact("林舟","身份","林舟是城主。","林舟说他是城主。");rumour["certainty"]=json!("uncertain");
 let good=fact("艾拉","身份","艾拉是修女。","艾拉修女推开教堂的门。");let invented=fact("林舟","能力","林舟会飞。","林舟飞了起来。");
 store(&mut db,"a",vec![c,rumour,good,invented]);adopt(&mut db,"a");let rows=records(&db,"p").unwrap();assert_eq!(rows.len(),3);assert_eq!(rows[0]["status"],"pending");assert_eq!(rows[1]["status"],"pending");assert_eq!(rows[2]["status"],"recorded");assert_eq!(source_rows(&db,"p").unwrap().len(),1);assert_eq!(memory::formal(&db,"p").unwrap()[0]["content"],"林舟不怕黑。");
}
#[test]fn version_switch_and_undo_change_sources_without_deleting_reviews(){
 let mut db=db();draft(&db,"a","林舟手握铜灯。");draft(&db,"b","林舟推开木门。");
 db.execute("UPDATE cowrite_versions SET root_id='a',parent_id='a',ordinal=2 WHERE artifact_id='b'",[]).unwrap();
 let run=store(&mut db,"a",vec![fact("林舟","物品","林舟手握铜灯。","林舟手握铜灯。")]);
 let d=decision(&db,"a",&format!("{run}:0"),"confirmed");decide(&mut db,"p","a",d).unwrap();adopt(&mut db,"a");assert_eq!(source_rows(&db,"p").unwrap().len(),1);
 adopt(&mut db,"b");assert!(source_rows(&db,"p").unwrap().is_empty());assert_eq!(records(&db,"p").unwrap()[0]["decision"],"confirmed");
 let r=rev(&db);versions::undo(&mut db,"p","b",r).unwrap();assert_eq!(source_rows(&db,"p").unwrap().len(),1);
 db.execute("UPDATE artifacts SET content='林舟没有铜灯。' WHERE id='a'",[]).unwrap();assert!(source_rows(&db,"p").unwrap().is_empty());assert_eq!(records(&db,"p").unwrap()[0]["status"],"outdated");
}
#[test]fn new_canon_invalidates_old_automatic_observations(){
 let mut db=db();draft(&db,"a","林舟手握铜灯。");store(&mut db,"a",vec![fact("林舟","物品","林舟手握铜灯。","林舟手握铜灯。")]);adopt(&mut db,"a");
 db.execute("UPDATE memory_items SET content='林舟没有铜灯。' WHERE id='m'",[]).unwrap();
 assert!(!context::catalogue(&db,"p").unwrap().iter().any(|s|s["kind"]=="prose_record"));assert_eq!(preview(&db,"p","a").unwrap()["facts"][0]["status"],"pending");
}
#[test]fn stale_and_foreign_decisions_do_not_write(){
 let mut db=db();draft(&db,"a","林舟手握铜灯。");draft(&db,"b","别的正文。");let run=store(&mut db,"a",vec![fact("林舟","物品","林舟手握铜灯。","林舟手握铜灯。")]);let id=format!("{run}:0");
 let mut d=decision(&db,"a",&id,"confirmed");d.expected_content="旧文".into();assert!(decide(&mut db,"p","a",d).is_err());
 let d=decision(&db,"a",&id,"confirmed");assert!(decide(&mut db,"q","a",d).is_err());let d=decision(&db,"a",&id,"confirmed");assert!(decide(&mut db,"p","b",d).is_err());
 let mut d=decision(&db,"a",&id,"confirmed");d.target_id="foreign".into();assert!(decide(&mut db,"p","a",d).is_err());assert_eq!(db.query_row("SELECT count(*) FROM prose_decisions",[],|r|r.get::<_,i64>(0)).unwrap(),0);
}
#[test]fn reextract_is_not_duplicate_and_preserves_exact_ignored_decision(){
 let mut db=db();draft(&db,"a","林舟手握铜灯。");let f=fact("林舟","物品","林舟手握铜灯。","林舟手握铜灯。");let run=store(&mut db,"a",vec![f.clone(),f.clone()]);let d=decision(&db,"a",&format!("{run}:0"),"ignored");decide(&mut db,"p","a",d).unwrap();store(&mut db,"a",vec![f]);adopt(&mut db,"a");assert!(source_rows(&db,"p").unwrap().is_empty());assert_eq!(records(&db,"p").unwrap()[0]["status"],"ignored");
}
#[test]fn late_extraction_does_not_index_changed_prose(){
 let mut db=db();draft(&db,"a","林舟手握铜灯。");adopt(&mut db,"a");let basis=formal(&db,"p").unwrap();
 db.execute("INSERT INTO prose_runs(id,project_id,artifact_id,snapshot,basis,status,created_at) VALUES('late','p','a','林舟手握铜灯。',?1,'running','now')",[&basis]).unwrap();
 db.execute("UPDATE artifacts SET content='林舟推开木门。' WHERE id='a'",[]).unwrap();let checked=extraction::validate(json!({"complete":true,"facts":[fact("林舟","物品","林舟手握铜灯。","林舟手握铜灯。")]}),"林舟手握铜灯。",&serde_json::from_str(&basis).unwrap(),&identities(&db,"p").unwrap()).unwrap();extraction::finish(&mut db,"p","late",checked).unwrap();assert!(source_rows(&db,"p").unwrap().is_empty());assert_eq!(records(&db,"p").unwrap()[0]["status"],"outdated");
}
#[test]fn extraction_is_default_off_and_preview_is_read_only(){
 let mut db=db();draft(&db,"a","林舟手握铜灯。");let _=store(&mut db,"a",vec![]);let before=db.total_changes();let p=preview(&db,"p","a").unwrap();assert_eq!(p["enabled"],false);assert_eq!(db.total_changes(),before);assert_eq!(versions::read_draft(&db,"p","a").unwrap().1,"林舟手握铜灯。");
}
#[test]fn differing_same_field_across_adopted_chapters_waits_for_review(){
 let mut db=db();draft(&db,"a","林舟手握铜灯。");draft(&db,"b","林舟手握木杖。");
 store(&mut db,"a",vec![fact("林舟","物品","林舟手握铜灯。","林舟手握铜灯。")]);adopt(&mut db,"a");
 store(&mut db,"b",vec![fact("林舟","物品","林舟手握木杖。","林舟手握木杖。")]);adopt(&mut db,"b");
 assert_eq!(records(&db,"p").unwrap()[0]["status"],"pending");assert!(source_rows(&db,"p").unwrap()[0]["content"].as_str().unwrap().contains("铜灯"));
}
#[test]fn current_candidate_context_does_not_mix_other_versions(){
 let mut db=db();draft(&db,"a","林舟手握铜灯。");draft(&db,"b","林舟手握木杖。");
 store(&mut db,"a",vec![fact("林舟","物品","林舟手握铜灯。","林舟手握铜灯。")]);store(&mut db,"b",vec![fact("林舟","物品","林舟手握木杖。","林舟手握木杖。")]);
 assert_eq!(current_candidates(&db,"p","a").unwrap().as_array().unwrap().len(),1);assert_eq!(current_candidates(&db,"p","a").unwrap()[0]["value"],"林舟手握铜灯。");assert!(current_candidates(&db,"p","").unwrap().as_array().unwrap().is_empty());
}
#[test]fn items_places_and_groups_do_not_create_character_profiles(){
 let mut db=db();draft(&db,"a","铜灯放在白塔里。守灯会的人守着白塔。");let mut item=fact("铜灯","位置","铜灯在白塔里。","铜灯放在白塔里。");item["kind"]=json!("item");let mut place=fact("白塔","名称","此地名为白塔。","铜灯放在白塔里。");place["kind"]=json!("place");let mut org=fact("守灯会","行动","守灯会的人守着白塔。","守灯会的人守着白塔。");org["kind"]=json!("organization");
 store(&mut db,"a",vec![item.clone(),place,org]);adopt(&mut db,"a");assert_eq!(source_rows(&db,"p").unwrap().len(),3);assert_eq!(db.query_row("SELECT count(*) FROM character_profiles",[],|r|r.get::<_,i64>(0)).unwrap(),1);
 store(&mut db,"a",vec![item]);assert_eq!(source_rows(&db,"p").unwrap().len(),1);assert_eq!(db.query_row("SELECT count(*) FROM prose_entities WHERE kind='item'",[],|r|r.get::<_,i64>(0)).unwrap(),1);
}
#[test]fn author_correction_survives_reextract_of_same_fact(){
 let mut db=db();draft(&db,"a","林舟手握铜灯。");let f=fact("林舟","物品","林舟手握铜灯。","林舟手握铜灯。");let run=store(&mut db,"a",vec![f.clone()]);let mut d=decision(&db,"a",&format!("{run}:0"),"confirmed");d.value="林舟此时拿着铜灯，但不是他的所有物。".into();decide(&mut db,"p","a",d).unwrap();store(&mut db,"a",vec![f]);adopt(&mut db,"a");assert!(source_rows(&db,"p").unwrap()[0]["content"].as_str().unwrap().contains("不是他的所有物"));
}
