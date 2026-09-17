use super::*;
use super::super::voice;

fn made_trial(db:&mut Connection)->Value{
 let a=asset("voice","rules","短句，动作先于解释。");save(db,"p",&a).unwrap();
 let r=voice::Request{rule_id:a.operation_id,..request("trial")};run_row(db,&r);let c=prepare(db,"p",&r).unwrap();
 finish(db,"p",&r,&c,&json!({}),json!({"prose":"他站在门口，没开灯。"})).unwrap()
}
#[test]fn accept_trial_uses_tested_snapshot_not_edited_or_selected_rule(){
 let mut db=db();let trial=made_trial(&mut db);let rules=trial_rule(&trial).unwrap();
 db.execute("UPDATE artifacts SET content='后来改成华丽长句' WHERE id=?1",[rules["id"].as_str().unwrap()]).unwrap();
 let other=asset("voice","rules","另一份规则");save(&mut db,"p",&other).unwrap();let r=rev(&db);select(&mut db,"p",&other.operation_id,"",r).unwrap();
 let count:i64=db.query_row("SELECT count(*) FROM artifacts",[],|r|r.get(0)).unwrap();
 let r=rev(&db);select_trial(&mut db,"p",trial["id"].as_str().unwrap(),"",r,&rules).unwrap();
 let used=writing_context(&db,"p","future").unwrap();assert_eq!(used["rule"]["content"],"短句，动作先于解释。");assert_eq!(used["rule"]["trialId"],trial["id"]);assert!(used["rule"]["metadata"].is_null());
 assert_eq!(db.query_row("SELECT count(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),count);assert!(chapters::list(&db,"p").unwrap().is_empty());
 assert_eq!(read(&db,"p",trial["id"].as_str().unwrap()).unwrap(),trial);
}
#[test]fn trial_selection_is_chapter_scoped_and_preserves_book_default(){
 let mut db=db();let trial=made_trial(&mut db);let rules=trial_rule(&trial).unwrap();
 let book=asset("voice","rules","全书旧文风");save(&mut db,"p",&book).unwrap();let r=rev(&db);select(&mut db,"p",&book.operation_id,"",r).unwrap();
 db.execute("INSERT INTO cowrite_chapters VALUES('c1','p',1,'','','now')",[]).unwrap();
 let r=rev(&db);select_trial(&mut db,"p",trial["id"].as_str().unwrap(),"c1",r,&rules).unwrap();
 assert_eq!(writing_context(&db,"p","c1").unwrap()["rule"]["content"],"短句，动作先于解释。");
 assert_eq!(writing_context(&db,"p","c2").unwrap()["rule"]["content"],"全书旧文风");
 let r=rev(&db);select(&mut db,"p","","c1",r).unwrap();assert_eq!(writing_context(&db,"p","c1").unwrap()["rule"]["content"],"全书旧文风");
}
#[test]fn trial_selection_rejects_foreign_changed_or_stale_confirmation(){
 let mut db=db();let trial=made_trial(&mut db);let rules=trial_rule(&trial).unwrap();let id=trial["id"].as_str().unwrap();let r=rev(&db);
 assert!(select_trial(&mut db,"p",id,"foreign-chapter",r,&rules).is_err());assert!(select_trial(&mut db,"other",id,"",0,&rules).is_err());
 let mut wrong=rules.clone();wrong["content"]=json!("不是试写时的规则");assert!(select_trial(&mut db,"p",id,"",r,&wrong).is_err());
 assert!(select_trial(&mut db,"p",id,"",r+1,&rules).is_err());assert!(writing_context(&db,"p","").unwrap()["rule"].is_null());
}
#[test]fn incomplete_legacy_trial_is_not_silently_mapped_to_a_new_rule(){
 let mut db=db();let trial=made_trial(&mut db);let id=trial["id"].as_str().unwrap();let rules=trial_rule(&trial).unwrap();
 db.execute("UPDATE artifacts SET metadata_json='{}' WHERE id=?1",[id]).unwrap();let r=rev(&db);
 assert!(select_trial(&mut db,"p",id,"",r,&rules).unwrap_err().contains("缺少完整"));assert!(writing_context(&db,"p","").unwrap()["rule"].is_null());
}

#[test]fn blank_preferences_allow_sample_analysis_with_verified_examples(){
 let mut db=db();let a=asset("voice_sample","own","他收起伞，没说话。雨停了。");save(&mut db,"p",&a).unwrap();
 let r=voice::Request{sample_ids:vec![a.operation_id.clone()],..request("analysis")};
 let ctx=prepare(&db,"p",&r).unwrap();assert_eq!(ctx["preferences"],"");
 run_row(&db,&r);
 let out=json!({"title":"初步观察","keep":["用动作表现情绪"],"improve":[],"avoid":[],"rules":"用动作留出情绪空间。","examples":[{"sampleId":a.operation_id,"quote":"他收起伞，没说话。","explanation":"没有直接说他在生气，而是让动作和沉默留给读者判断。"}]});
 let saved=finish(&mut db,"p",&r,&ctx,&json!({}),out).unwrap();
 assert_eq!(saved["metadata"]["analysis"]["examples"][0]["sampleTitle"],"测试材料");
 assert_eq!(saved["metadata"]["analysis"]["examples"][0]["quote"],"他收起伞，没说话。");
 let version=rev(&db);select(&mut db,"p",saved["id"].as_str().unwrap(),"",version).unwrap();
 assert!(!writing_context(&db,"p","").unwrap().to_string().contains("收起伞"));
}

#[test]fn fabricated_and_unselected_quotes_are_not_presented_as_evidence(){
 let ctx=json!({"samples":[{"id":"selected","title":"当时样文","content":"真实的原句。"}]});
 let analysis=analysis_evidence(&json!({"rules":"规则","examples":[
  {"sampleId":"selected","quote":"编出来的句子","explanation":"错误引用"},
  {"sampleId":"other","quote":"真实的原句。","explanation":"未选样文"},
  {"sampleId":"selected","quote":"真实的原句。","explanation":"简洁直白","sampleTitle":"伪造标题"}
 ]}),&ctx);
 assert_eq!(analysis["examples"].as_array().unwrap().len(),1);
 assert_eq!(analysis["examples"][0]["sampleTitle"],"当时样文");
 assert!(analysis["evidenceNote"].as_str().unwrap().contains("已隐藏"));
}

#[test]fn no_sample_and_legacy_analysis_never_fake_original_examples(){
 let no_sample=analysis_evidence(&json!({"rules":"直白","examples":[{"sampleId":"missing","quote":"不存在的原文","explanation":"不能展示"}]}),&json!({"samples":[]}));
 assert_eq!(no_sample["examples"],json!([]));assert!(no_sample["evidenceNote"].as_str().unwrap().contains("没有样文"));
 let legacy=analysis_evidence(&json!({"keep":["短句"],"improve":[],"avoid":[],"rules":"短句"}),&json!({"samples":[{"id":"s","content":"样文"}]}));
 assert_eq!(legacy["examples"],json!([]));assert!(legacy["evidenceNote"].as_str().unwrap().contains("未返回"));
}

#[test]fn preferences_without_samples_still_produce_a_candidate(){
 let db=db();let r=voice::Request{preferences:"直接一点，别太啰嗦".into(),..request("analysis")};
 assert!(prepare(&db,"p",&r).unwrap()["samples"].as_array().unwrap().is_empty());
 assert!(prepare(&db,"p",&request("analysis")).is_err());
}

#[test]fn only_research_can_be_enabled_and_keeps_a_nonrecursive_snapshot(){let mut db=db();let own=asset("voice_sample","own","私有样文");save(&mut db,"p",&own).unwrap();assert!(set_reference(&mut db,"p",&own.operation_id,true).is_err());let research=asset("reference","research","可参考的资料");save(&mut db,"p",&research).unwrap();set_reference(&mut db,"p",&research.operation_id,true).unwrap();let c=writing_context(&db,"p","").unwrap();assert_eq!(c["references"][0]["content"],"可参考的资料");assert!(c["references"][0]["metadata"].is_null());db.execute("UPDATE artifacts SET content='变更后资料' WHERE id=?1",[&research.operation_id]).unwrap();assert_eq!(writing_context(&db,"p","").unwrap()["references"][0]["content"],"可参考的资料");set_reference(&mut db,"p",&research.operation_id,false).unwrap();assert_eq!(writing_context(&db,"p","").unwrap()["references"],json!([]));assert_eq!(read(&db,"p",&research.operation_id).unwrap()["content"],"变更后资料");}

fn db()->Connection{super::super::tests::test_db()}
fn asset(kind:&str,purpose:&str,text:&str)->voice::Asset{voice::Asset{operation_id:Uuid::new_v4().to_string(),kind:kind.into(),title:"测试材料".into(),content:text.into(),purpose:purpose.into(),parent_id:String::new()}}
fn request(kind:&str)->voice::Request{voice::Request{request_id:Uuid::new_v4().to_string(),kind:kind.into(),sample_ids:vec![],preferences:String::new(),rule_id:String::new(),scenario:"雨夜回家".into(),feedback:String::new(),previous_trial_id:String::new(),provider_id:"fixture".into()}}
fn rev(db:&Connection)->i64{db.query_row("SELECT revision FROM cowrite_state WHERE project_id='p'",[],|r|r.get(0)).unwrap()}
fn run_row(db:&Connection,r:&voice::Request){db.execute("INSERT INTO cowrite_voice_runs(id,project_id,kind,args_json,snapshot_json,status,created_at,updated_at) VALUES(?1,'p',?2,?3,'{}','running','now','now')",params![r.request_id,r.kind,json!(r).to_string()]).unwrap();}

#[test]fn importing_is_idempotent_and_never_selects_or_confirms(){let mut db=db();let a=asset("voice_sample","own","旧作中的张三走进星城。");let first=save(&mut db,"p",&a).unwrap();assert_eq!(save(&mut db,"p",&a).unwrap(),first);assert_eq!(db.query_row("SELECT COUNT(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),1);assert!(writing_context(&db,"p","").unwrap()["rule"].is_null());assert!(memory::formal(&db,"p").unwrap().is_empty());let wrong=voice::Asset{content:"新文字".into(),..a};assert!(save(&mut db,"p",&wrong).is_err());}

#[test]fn selected_snapshot_survives_new_candidates_and_external_edits(){let mut db=db();let a=asset("voice","rules","短句与留白");save(&mut db,"p",&a).unwrap();let r=rev(&db);select(&mut db,"p",&a.operation_id,"",r).unwrap();for _ in 0..9{save(&mut db,"p",&asset("voice","rules","华丽候选")).unwrap();}db.execute("UPDATE artifacts SET content='旧页改过的内容' WHERE id=?1",[&a.operation_id]).unwrap();let c=writing_context(&db,"p","future").unwrap();assert_eq!(c["rule"]["content"],"短句与留白");assert!(c["rule"]["metadata"].is_null());let r=rev(&db);select(&mut db,"p","","",r).unwrap();assert!(writing_context(&db,"p","").unwrap()["rule"].is_null());assert_eq!(db.query_row("SELECT COUNT(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),10);}

#[test]fn chapter_exception_is_local_and_can_restore_default(){let mut db=db();let a=asset("voice","rules","书文风");let b=asset("voice","rules","本章文风");save(&mut db,"p",&a).unwrap();save(&mut db,"p",&b).unwrap();db.execute("INSERT INTO cowrite_chapters VALUES('c1','p',1,'','','now')",[]).unwrap();let r=rev(&db);select(&mut db,"p",&a.operation_id,"",r).unwrap();let r=rev(&db);select(&mut db,"p",&b.operation_id,"c1",r).unwrap();assert_eq!(writing_context(&db,"p","c1").unwrap()["rule"]["content"],"本章文风");assert_eq!(writing_context(&db,"p","c2").unwrap()["rule"]["content"],"书文风");let r=rev(&db);assert!(select(&mut db,"p",&b.operation_id,"foreign",r).is_err());let r=rev(&db);select(&mut db,"p","","c1",r).unwrap();assert_eq!(writing_context(&db,"p","c1").unwrap()["rule"]["content"],"书文风");}

#[test]fn analysis_only_reads_chosen_samples_and_rejects_other_projects(){let mut db=db();let a=asset("voice_sample","own","选中样文");save(&mut db,"p",&a).unwrap();save(&mut db,"p",&asset("voice_sample","own","未选中的秘密")).unwrap();let r=voice::Request{sample_ids:vec![a.operation_id],..request("analysis")};let c=prepare(&db,"p",&r).unwrap();assert!(c.to_string().contains("选中样文"));assert!(!c.to_string().contains("未选中的秘密"));assert!(prepare(&db,"other-project",&r).is_err());}

#[test]fn trial_and_writing_do_not_receive_raw_samples_or_analysis_metadata(){let mut db=db();let a=asset("voice","rules","只用动作表现犹豫");save(&mut db,"p",&a).unwrap();db.execute("UPDATE artifacts SET metadata_json=?2 WHERE id=?1",params![a.operation_id,json!({"analysis":{"keep":["样文角色张三"]},"requestSnapshot":{"samples":[{"content":"绝密原始样文"}]}}).to_string()]).unwrap();let r=voice::Request{rule_id:a.operation_id.clone(),..request("trial")};let trial=prepare(&db,"p",&r).unwrap();assert!(!trial.to_string().contains("张三"));assert!(!trial.to_string().contains("绝密"));let rev=rev(&db);select(&mut db,"p",&a.operation_id,"",rev).unwrap();let c=writing_context(&db,"p","").unwrap();assert!(!c.to_string().contains("绝密"));assert_eq!(writing_sources(&c)[0]["kind"],"active_voice");}

#[test]fn successful_analysis_is_a_candidate_and_finish_is_idempotent(){let mut db=db();let a=asset("voice_sample","own","原始文字不变");save(&mut db,"p",&a).unwrap();let r=voice::Request{sample_ids:vec![a.operation_id.clone()],..request("analysis")};run_row(&db,&r);let c=prepare(&db,"p",&r).unwrap();let result=json!({"title":"克制","keep":["直白"],"improve":["信息分配"],"avoid":["流水账"],"rules":"用人物动作带出情绪。"});let first=finish(&mut db,"p",&r,&c,&json!({"label":"模拟","model":"fixture"}),result.clone()).unwrap();assert_eq!(first["status"],"candidate");assert_eq!(finish(&mut db,"p",&r,&c,&json!({}),result).unwrap()["id"],first["id"]);assert_eq!(read(&db,"p",&a.operation_id).unwrap()["content"],"原始文字不变");assert!(writing_context(&db,"p","").unwrap()["rule"].is_null());}

#[test]fn malformed_analysis_never_changes_rules_or_original(){let mut db=db();ensure_state(&db,"p").unwrap();let r=request("analysis");run_row(&db,&r);assert!(finish(&mut db,"p",&r,&json!({}),&json!({}),json!({"rules":"不错","keep":"错误格式"})).is_err());assert_eq!(db.query_row("SELECT COUNT(*) FROM artifacts",[],|r|r.get::<_,i64>(0)).unwrap(),0);}

#[test]fn trial_is_not_a_chapter_and_feedback_has_no_recursive_snapshot(){let mut db=db();let a=asset("voice","rules","直白自然");save(&mut db,"p",&a).unwrap();let r=voice::Request{rule_id:a.operation_id,..request("trial")};run_row(&db,&r);let c=prepare(&db,"p",&r).unwrap();let trial=finish(&mut db,"p",&r,&c,&json!({}),json!({"prose":"门里的人不说话。他摸了摸口袋，钥匙还在。"})).unwrap();assert_eq!(trial["kind"],"voice_trial");assert!(chapters::list(&db,"p").unwrap().is_empty());let feedback=voice::Request{kind:"analysis".into(),previous_trial_id:trial["id"].as_str().unwrap().into(),feedback:"再少解释一点".into(),..r};let ctx=prepare(&db,"p",&feedback).unwrap();assert!(ctx["previousTrial"]["metadata"].is_null());assert_eq!(ctx["feedback"],"再少解释一点");}

#[test]fn old_unselected_voice_and_samples_are_not_sent_as_global_rules(){let all=vec![json!({"id":"old","kind":"voice","status":"confirmed","content":"未选的文风"}),json!({"id":"raw","kind":"voice_sample","status":"source","content":"样文角色故事"}),json!({"id":"rule","kind":"memory","status":"confirmed","content":"真正的设定"})];let selected=context::select(&all,"");assert_eq!(selected.len(),1);assert_eq!(selected[0]["id"],"rule");assert!(!context::formal_basis(&all).to_string().contains("未选的文风"));}

#[test]fn long_materials_are_rejected_without_silent_truncation(){let mut db=db();let a=asset("voice_sample","own",&"文".repeat(90000));save(&mut db,"p",&a).unwrap();let r=voice::Request{sample_ids:vec![a.operation_id],..request("analysis")};assert!(prepare(&db,"p",&r).unwrap_err().contains("8万"));}
