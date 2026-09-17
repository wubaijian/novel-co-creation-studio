use super::*;

fn fixture(count:usize)->(Connection,Value){
    let db=super::super::tests::test_db();
    super::super::workflow_tests::add_source_tables(&db);
    ensure_state(&db,"p").unwrap();
    for n in 1..=count+1 {
        let c=format!("c{n}");let a=format!("a{n}");
        db.execute("INSERT INTO cowrite_chapters VALUES(?1,'p',?2,'章',?3,'now')",params![c,n,a]).unwrap();
        if n<=count {
            let content=format!("林舟拿到铜灯。{}铜灯仍在林舟手里。", "他穿过街巷，沿着河道慢慢往前走。".repeat(400));
            db.execute("INSERT INTO artifacts VALUES(?1,'p','chapter','章',?2,'draft','{}','now','now')",params![a,content]).unwrap();
            db.execute("INSERT INTO cowrite_chapter_drafts VALUES(?1,?2)",params![a,c]).unwrap();
            db.execute("INSERT INTO cowrite_chapter_usage VALUES(?1,?2)",params![c,a]).unwrap();
        }
    }
    db.execute("INSERT INTO cowrite_chapter_focus VALUES('p',?1)",[format!("c{}",count+1)]).unwrap();
    let chapter=chapters::context(&db,"p").unwrap();(db,chapter)
}

fn store(db:&Connection,chapter:&Value,index:usize,project:&str)->String {
    let c=&chapter["precedingChapters"][index];let id=Uuid::new_v4().to_string();
    let result=json!({"schemaVersion":2,"overview":"林舟带着铜灯继续前进。","events":[{"text":"林舟拿到铜灯。","quote":"林舟拿到铜灯。"}],"goal":{"text":"沿河向前。","quote":"沿着河道慢慢往前走。"},"change":{"text":"仍携带铜灯。","quote":"铜灯仍在林舟手里。"},"mysteries":[],"alignment":[{"text":"旧跑偏判断，绝不能发送"}]});
    db.execute("INSERT INTO cowrite_chapter_summaries(id,project_id,artifact_id,content_snapshot,basis_json,status,result_json,created_at,updated_at) VALUES(?1,?2,?3,?4,'[]','completed',?5,'now','now')",params![id,project,c["artifactId"].as_str().unwrap(),c["content"].as_str().unwrap(),result.to_string()]).unwrap();id
}

#[test]fn old_chapters_compress_recent_two_remain_exact_and_no_writes(){
    let(db,chapter)=fixture(8);for i in 0..8{store(&db,&chapter,i,"p");}
    let changes=db.total_changes();let(packed,report)=pack(&db,"p",&chapter,"铜灯").unwrap();
    assert_eq!(changes,db.total_changes());
    for i in 0..6 {assert!(packed["precedingChapters"][i]["content"].is_null());assert_eq!(report["chapters"][i]["mode"],"summary");}
    for i in 6..8 {assert_eq!(packed["precedingChapters"][i]["content"],chapter["precedingChapters"][i]["content"]);}
    assert!(report["sentCharacters"].as_u64().unwrap()<report["originalCharacters"].as_u64().unwrap()/2);
    assert!(!packed.to_string().contains("旧跑偏判断，绝不能发送"));
}

#[test]fn absent_stale_or_wrong_version_summary_falls_back_to_full_text(){
    let(db,chapter)=fixture(5);let id=store(&db,&chapter,0,"p");let second=store(&db,&chapter,1,"p");
    db.execute("UPDATE cowrite_chapter_summaries SET content_snapshot='旧稿' WHERE id=?1",[id]).unwrap();
    db.execute("UPDATE cowrite_chapter_summaries SET artifact_id='other-version' WHERE id=?1",[second]).unwrap();
    let(packed,report)=pack(&db,"p",&chapter,"").unwrap();
    for i in 0..5{assert_eq!(packed["precedingChapters"][i]["content"],chapter["precedingChapters"][i]["content"]);assert_eq!(report["chapters"][i]["mode"],"full");}
    assert_eq!(report["chapters"][0]["canPrepareSummary"],true);
}

#[test]fn failed_malformed_legacy_and_unverifiable_summaries_never_replace_prose(){
    for (field,value) in [("status","failed"),("result_json","not json"),("result_json","{\"schemaVersion\":1}"),("result_json","{\"schemaVersion\":2,\"overview\":\"误读\",\"events\":[{\"text\":\"胡写\",\"quote\":\"原文没有\"}]}")] {
        let(db,chapter)=fixture(3);let id=store(&db,&chapter,0,"p");db.execute(&format!("UPDATE cowrite_chapter_summaries SET {field}=?2 WHERE id=?1"),params![id,value]).unwrap();
        assert_eq!(pack(&db,"p",&chapter,"").unwrap().1["chapters"][0]["mode"],"full");
    }
}

#[test]fn summary_from_other_project_not_selected(){
    let(db,chapter)=fixture(3);db.execute("INSERT INTO projects VALUES('q','now')",[]).unwrap();store(&db,&chapter,0,"q");
    assert_eq!(pack(&db,"p",&chapter,"").unwrap().1["chapters"][0]["mode"],"full");
}

#[test]fn excerpts_are_exact_unicode_slices_and_include_chapter_end(){
    let content=format!("{}铜灯仍在这里。{}最后一行。","过路人。".repeat(300),"河水缓缓流动。".repeat(300));
    let pieces=excerpts(&content,"铜灯");assert!(pieces.len()<=3);
    for piece in &pieces {let a=piece["startCharacter"].as_u64().unwrap() as usize;let b=piece["endCharacter"].as_u64().unwrap() as usize;assert_eq!(content.chars().skip(a).take(b-a).collect::<String>(),piece["content"].as_str().unwrap());}
    assert!(pieces.iter().any(|p|p["content"].as_str().unwrap().contains("最后一行。")));
    assert!(pieces.iter().any(|p|p["content"].as_str().unwrap().contains("铜灯")));
}

#[test]fn duplicate_local_guards_are_not_sent_but_legacy_payload_is_unchanged(){
    let old=json!({"formalBasis":["正式规则"],"voiceBasis":{"sample":"元数据"},"currentDraft":{"content":"原文"},"sources":[{"content":"正式规则"}],"editScope":{"revisionConfirmation":{"baseContent":"原文","goal":"rewrite"}}});
    assert_eq!(model_payload(&old),old);let mut new=old.clone();new["memorySchemaVersion"]=json!(1);let payload=model_payload(&new);
    assert!(payload["formalBasis"].is_null());assert!(payload["voiceBasis"].is_null());assert_eq!(new["formalBasis"],old["formalBasis"]);
    assert_eq!(payload["sources"],old["sources"]);assert_eq!(payload["currentDraft"],old["currentDraft"]);assert_eq!(payload["editScope"]["revisionConfirmation"]["goal"],"rewrite");
}

#[test]fn optional_material_is_bounded_but_formal_settings_are_never_cut(){
    let mut all=vec![json!({"id":"formal","kind":"memory","status":"confirmed","content":"约束".repeat(20000)}),json!({"id":"relevant","kind":"author_note","status":"author_statement","content":"铜灯仍在主角手中"})];
    for i in 0..100{all.push(json!({"id":i.to_string(),"kind":"outline","status":"provisional","content":"无关候选".repeat(500)}));}
    let selected=context::select(&all,"铜灯");assert!(selected.contains(&all[0]));assert!(selected.contains(&all[1]));
    let size:usize=selected.iter().filter(|s|context::authority(s)!="confirmed").map(|s|s.to_string().chars().count()).sum();assert!(size<=OPTIONAL_BUDGET);assert!(selected.len()<all.len());
}

#[test]fn oversized_necessary_context_stops_with_actionable_message(){
    let big=json!({"sources":[{"content":"正".repeat(REQUEST_LIMIT+1)}],"longMemory":{"chapters":[{"number":1,"canPrepareSummary":true}]}});
    assert!(check_size(&big).unwrap_err().contains("前文记忆"));
    assert!(check_size(&json!({"currentDraft":{"content":"小稿"}})).is_ok());
}

#[test]fn changed_adoption_even_with_same_old_text_is_detected(){
    let(db,chapter)=fixture(3);assert!(chapters::unchanged(&db,"p",&chapter).unwrap());
    db.execute("INSERT INTO artifacts SELECT 'replacement',project_id,kind,title,content,status,metadata_json,created_at,updated_at FROM artifacts WHERE id='a1'",[]).unwrap();
    db.execute("INSERT INTO cowrite_chapter_drafts VALUES('replacement','c1')",[]).unwrap();
    db.execute("UPDATE cowrite_chapter_usage SET artifact_id='replacement' WHERE chapter_id='c1'",[]).unwrap();
    assert!(!chapters::unchanged(&db,"p",&chapter).unwrap());
}

#[test]fn late_reply_based_on_old_adoption_is_saved_only_as_alternate(){
    let(mut db,chapter)=fixture(3);let scope=json!({"mode":"new","chapter":chapter});begin_turn(&mut db,"p","late","写下一章",0,"","",&scope).unwrap();
    db.execute("UPDATE cowrite_chapter_usage SET artifact_id='' WHERE chapter_id='c1'",[]).unwrap();
    let reply=complete_turn(&mut db,"p","late",0,"",json!({"action":"write","title":"新章","draft":"依据旧前文写的候选","reply":"试写"})).unwrap();
    assert_eq!(reply["savedAsAlternate"],true);assert_eq!(reply["sourceSnapshotStale"],true);
}

#[test]fn first_chapter_and_fragment_have_no_invented_previous_chapters(){
    let(db,chapter)=fixture(0);assert_eq!(pack(&db,"p",&chapter,"").unwrap().1["chapters"],json!([]));assert!(pack(&db,"p",&Value::Null,"").unwrap().0.is_null());
}

#[test]fn frozen_summary_payload_is_reused_even_if_summary_is_regenerated(){
    let(db,chapter)=fixture(3);let id=store(&db,&chapter,0,"p");let mut context=json!({"editScope":{"chapter":chapter},"currentDraft":{"content":""},"latestAuthorRequest":"铜灯"});
    prepare(&db,"p",&mut context).unwrap();let sent=model_payload(&context);
    db.execute("UPDATE cowrite_chapter_summaries SET result_json='{}' WHERE id=?1",[id]).unwrap();
    assert_eq!(model_payload(&context),sent);assert!(chapters::unchanged(&db,"p",&chapter).unwrap());
}

#[test]fn future_and_unadopted_facts_cannot_leak_into_earlier_chapter(){
    let fact=|id:&str,text:&str|json!({"artifactId":id,"field":"物品","value":text,"sourceTitle":"章","decision":"confirmed"});
    let mut rows=vec![json!({"kind":"prose_record","content":"全部混合内容","facts":[fact("old","过去的铜灯"),fact("current","眼前的背包"),fact("future","后文才得到的神剑"),fact("candidate","未采用的魔戒")]}),json!({"kind":"memory","content":"正式规则"})];
    narrow_prose_sources(&mut rows,&json!({"id":"here","precedingChapters":[{"artifactId":"old"}]}),"current");
    assert_eq!(rows[0]["facts"].as_array().unwrap().len(),2);assert!(!json!(rows).to_string().contains("神剑"));assert!(!json!(rows).to_string().contains("魔戒"));assert_eq!(rows[1]["content"],"正式规则");
}

#[test]fn selected_feedback_and_manuscript_tail_help_retrieval_without_new_permission(){
    let scope=json!({"mode":"whole","revisionFeedback":[{"input":"铜灯不能丢"}],"revisionConfirmation":{"goal":"rewrite"}});
    let query=retrieval_query("请按意见重写",&scope,"林舟来到河边。");assert!(query.contains("铜灯不能丢"));assert!(query.contains("林舟来到河边。"));assert_eq!(scope["mode"],"whole");
}

#[test]fn fifty_chapter_fixture_fits_after_compression_without_cutting_recent_text(){
    let(db,chapter)=fixture(50);for i in 0..50{store(&db,&chapter,i,"p");}
    let mut context=json!({"latestAuthorRequest":"承接铜灯继续写","currentDraft":{"content":""},"editScope":{"chapter":chapter},"sources":[{"kind":"memory","content":"正式设定"}]});
    let original=context.to_string().chars().count();assert!(original>REQUEST_LIMIT);
    prepare(&db,"p",&mut context).unwrap();check_size(&context).unwrap();
    let compact=model_payload(&context).to_string().chars().count();
    println!("50章虚构数据：{original} -> {compact} 字符");
    assert_eq!(context["editScope"]["chapter"]["precedingChapters"][49]["content"],chapter["precedingChapters"][49]["content"]);
}

#[test]fn prose_bookkeeping_does_not_duplicate_rules_or_revive_uncorrected_values(){
    let f=json!({"value":"作者修正值","extractedValue":"旧误读","basis":"重复的整份设定","quote":"原文","artifactId":"a"});
    let snapshot=json!({"memorySchemaVersion":1,"sources":[{"facts":[f]}],"currentProseRecords":[f],"sourceReadBasis":["本地保护"]});
    let sent=model_payload(&snapshot);assert!(!sent.to_string().contains("旧误读"));assert!(!sent.to_string().contains("重复的整份设定"));assert_eq!(sent["sources"][0]["facts"][0]["value"],"作者修正值");assert_eq!(snapshot["sources"][0]["facts"][0]["extractedValue"],"旧误读");
}
