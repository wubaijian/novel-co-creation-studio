use super::*;

#[derive(Clone, Serialize, Deserialize, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Selection { pub start: usize, pub end: usize, pub text: String }

// Browser selections use UTF-16 offsets; SQLite/Rust strings use UTF-8.
fn byte_offset(text: &str, offset: usize) -> Result<usize, String> {
    let mut units = 0;
    for (byte, ch) in text.char_indices() {
        if units == offset { return Ok(byte); }
        units += ch.len_utf16();
        if units > offset { return Err("选区边界不完整，请重新选择文字".into()); }
    }
    if units == offset { Ok(text.len()) } else { Err("选区已失效，请重新选择文字".into()) }
}

pub fn selection_range(text: &str, selection: &Selection) -> Result<(usize,usize),String> {
    let start=byte_offset(text,selection.start)?;let end=byte_offset(text,selection.end)?;
    if start>=end || text.get(start..end)!=Some(selection.text.as_str()) {return Err("选中的文字与当前稿子不同，请重新选择".into());}
    Ok((start,end))
}

fn paragraphs(text:&str)->Vec<(usize,usize)> {
    let mut spans=Vec::new();let mut start=0;
    for line in text.split_inclusive('\n') {let end=start+line.trim_end_matches(['\n','\r']).len();if !text[start..end].trim().is_empty(){spans.push((start,end));}start+=line.len();}
    spans
}

pub fn scope(input:&str,base:&str,selection:Option<&Selection>)->Result<Value,String>{
    if explicit_intent(input)=="talk" {return Ok(json!({"mode":"talk"}));}
    if let Some(s)=selection {let(start,end)=selection_range(base,s)?;return Ok(json!({"mode":"range","start":start,"end":end,"text":s.text,"label":"选中的文字"}));}
    if base.is_empty(){return Ok(json!({"mode":"new"}));}
    let clauses:Vec<_>=input.split(['，','。','；',',',';','\n']).map(str::trim).filter(|s|!s.is_empty()).collect();
    let protected=|s:&&str| {let s=s.trim_start_matches("请").trim_start_matches("这次").trim_start_matches("先");["不要","不用","不改","不动","别","禁止","保留","保持"].iter().any(|p|s.starts_with(p))};
    let protect_front=clauses.iter().any(|s|protected(s)&&s.contains("前半"));
    let protect_back=clauses.iter().any(|s|protected(s)&&s.contains("后半"));
    let active=clauses.iter().filter(|s|!protected(s)).copied().collect::<Vec<_>>().join("，");
    let input=active.as_str();
    if input.is_empty(){return Ok(json!({"mode":"clarify","question":"已看到你不想改动的部分。请再说要改哪里，或选中文字后告诉我怎么改。"}));}
    let append=["继续写","接着写","往下写","续写"].iter().any(|s|input.contains(s));
    let modify=["改","润色","删"].iter().any(|s|input.contains(s));
    if append&&modify{return Ok(json!({"mode":"clarify","question":"你同时提到了修改和续写。请先选中文字完成修改，再续写；这样能保留其余原文。"}));}
    if input.contains("下一章") {return Ok(json!({"mode":"clarify","question":"要另起下一章，请打开顶部“章节目录”，再点“开始下一章”。它会保留这一章，读取前文后另起正文；“继续写本章”只续写眼前这章。"}));}
    if append {return Ok(json!({"mode":"append","label":"只在末尾续写"}));}
    if (protect_front&&input.contains("前半"))||(protect_back&&input.contains("后半"))||((protect_front||protect_back)&&["整稿","全文","全部"].iter().any(|s|input.contains(s))){return Ok(json!({"mode":"clarify","question":"要保留的部分与修改范围有重叠。请选中允许修改的文字，我会保留其他内容。"}));}
    let parts=paragraphs(base);
    if input.contains("后半")&&!protect_back&&["重写","改","润色"].iter().any(|s|input.contains(s)){
        if parts.len()<2{return Ok(json!({"mode":"clarify","question":"这稿目前只有一段。请在左边选中要修改的文字，我会保留其他部分。"}));}
        let start=parts[parts.len().div_ceil(2)].0;return Ok(json!({"mode":"range","start":start,"end":base.len(),"text":&base[start..],"label":"后半部分（按自然段划分）"}));
    }
    if input.contains("前半")&&!protect_front&&["重写","改","润色"].iter().any(|s|input.contains(s)){
        if parts.len()<2{return Ok(json!({"mode":"clarify","question":"请先在左边选中你说的前半部分，以免改错范围。"}));}
        let end=parts[parts.len().div_ceil(2)].0;return Ok(json!({"mode":"range","start":0,"end":end,"text":&base[..end],"label":"前半部分（按自然段划分）"}));
    }
    if protect_front||protect_back{return Ok(json!({"mode":"clarify","question":"为了保留你指定的部分，请选中允许修改的文字，再告诉我怎么改。"}));}
    if intent::whole_requested(input){return Ok(json!({"mode":"whole","label":"整稿新版本"}));}
    if ["这段","这一段","选中"].iter().any(|s|input.contains(s))&&["改","重写","润色","删"].iter().any(|s|input.contains(s)) {
        return Ok(json!({"mode":"clarify","question":"你想改哪一段？在左边选中文字后直接告诉我怎么改，其他文字会保持原样。"}));
    }
    if intent::edit_requested(input){Ok(json!({"mode":"auto","label":"按反馈定位原文"}))}else{Ok(json!({"mode":"talk","label":"先理解作者的意见"}))}
}

pub fn assemble(base:&str,scope:&Value,reply:&mut Value)->Result<(),String>{
    let mode=scope["mode"].as_str().unwrap_or("auto");
    let action=reply["action"].as_str().unwrap_or("");
    if !matches!(action,"write"|"edit"|"append"){return Ok(());}
    if mode=="talk" {return Err("你要求先讨论，本次改稿未保存".into());}
    let mut changes=Vec::new();
    let draft=if mode=="range" {
        if action!="edit"{return Err("模型没有按选定范围修改，请重试；原稿未动".into());}
        let start=scope["start"].as_u64().ok_or("修改范围无效")? as usize;
        let end=scope["end"].as_u64().ok_or("修改范围无效")? as usize;
        let before=base.get(start..end).ok_or("修改范围已变化")?;
        let after=reply["replacement"].as_str().ok_or("模型未返回选区替换内容")?;
        changes.push(json!({"before":before,"after":after,"label":scope["label"]}));
        format!("{}{}{}",&base[..start],after,&base[end..])
    }else if mode=="append" {
        if action!="append"{return Err("模型没有按续写方式返回内容，原稿未动".into());}
        let extra=reply["addition"].as_str().filter(|s|!s.trim().is_empty()).ok_or("模型未返回续写内容")?;
        changes.push(json!({"before":"","after":extra,"label":"末尾续写"}));
        format!("{base}\n\n{extra}")
    }else if action=="append" {return Err("本次没有授权末尾续写，模型返回的续写未保存；原稿保持不变".into());
    }else if action=="edit" {
        let edits=reply["edits"].as_array().filter(|e|!e.is_empty()&&e.len()<=20).ok_or("没有可验证的修改位置；请选中文字后重试")?;
        let mut ranges=Vec::new();
        for edit in edits {
            let before=edit["before"].as_str().filter(|s|!s.is_empty()).ok_or("修改缺少原文定位")?;
            let after=edit["after"].as_str().ok_or("修改缺少替换内容")?;
            let matches:Vec<_>=base.match_indices(before).collect();
            if matches.len()!=1{return Err("模型给出的原文位置不唯一或不匹配；请选中要改的文字后重试，原稿已保留".into());}
            ranges.push((matches[0].0,matches[0].0+before.len(),after));
            changes.push(json!({"before":before,"after":after,"label":"局部修改"}));
        }
        ranges.sort_by_key(|e|e.0);
        if ranges.windows(2).any(|w|w[0].1>w[1].0){return Err("模型的修改范围重叠，原稿已保留，请重试".into());}
        let mut result=base.to_string();for (start,end,after) in ranges.into_iter().rev(){result.replace_range(start..end,after);}result
    }else{
        if mode!="new"&&mode!="whole"{return Err("模型尝试整稿替换；为保护未要求修改的内容，请明确说“整稿再试一版”，或选中文字局部修改".into());}
        let text=reply["draft"].as_str().filter(|s|!s.trim().is_empty()).ok_or("模型没有返回稿子")?;
        changes.push(json!({"before":base,"after":text,"label":"整稿新版本"}));text.to_string()
    };
    if draft==base{return Err("模型没有实际修改文字，原稿已保留".into());}
    if draft.trim().is_empty(){return Err("这次修改会清空整份稿子，未保存；请缩小修改范围".into());}
    reply["draft"]=json!(draft);reply["changes"]=json!(changes);reply["action"]=json!("write");Ok(())
}

#[cfg(test)] mod tests {
 use super::*;
 #[test] fn negations_and_protected_halves_are_respected(){
   let base="一。\n二。\n三。\n四。";
   for input in ["不要续写，只改最后一句","请不要续写，只改最后一句"]{assert_eq!(scope(input,base,None).unwrap()["mode"],"auto");}
   let mut wrong=json!({"action":"append","addition":"错误续写"});assert!(assemble(base,&scope("不要续写，只改最后一句",base,None).unwrap(),&mut wrong).is_err());
   let s=scope("不改后半段，只改前半段",base,None).unwrap();assert_eq!(s["label"],"前半部分（按自然段划分）");
   let mut reply=json!({"action":"edit","replacement":"新前半。\n"});assemble(base,&s,&mut reply).unwrap();assert!(reply["draft"].as_str().unwrap().ends_with("三。\n四。"));
   assert_eq!(scope("保留前半段，全文重写",base,None).unwrap()["mode"],"clarify");
   assert_eq!(scope("改最后一句，然后继续写",base,None).unwrap()["mode"],"clarify");
 }
 #[test] fn unicode_selection_preserves_everything_else(){let base="开头🙂中间\n结尾";let s=Selection{start:2,end:6,text:"🙂中间".into()};let scope=scope("修改",base,Some(&s)).unwrap();let mut r=json!({"action":"edit","replacement":"新内容"});assemble(base,&scope,&mut r).unwrap();assert_eq!(r["draft"],"开头新内容\n结尾");assert!(selection_range(base,&Selection{start:3,end:6,text:"中间".into()}).is_err());}
 #[test] fn second_half_keeps_prefix_exact(){let base="第一段。\n\n第二段。\n\n第三段。\n\n第四段。";let s=scope("保留前半段，后半段重写",base,None).unwrap();let mut r=json!({"action":"edit","replacement":"新的后半段。"});assemble(base,&s,&mut r).unwrap();assert_eq!(r["draft"],"第一段。\n\n第二段。\n\n新的后半段。");}
 #[test] fn duplicate_or_overlapping_anchors_rejected(){let mut r=json!({"action":"edit","edits":[{"before":"相同","after":"不同"}]});assert!(assemble("相同相同",&json!({"mode":"auto"}),&mut r).is_err());let mut r=json!({"action":"edit","edits":[{"before":"abc","after":"x"},{"before":"bcd","after":"y"}]});assert!(assemble("abcd",&json!({"mode":"auto"}),&mut r).is_err());}
 #[test] fn continuation_never_rewrites_prefix(){let mut r=json!({"action":"append","addition":"尾巴"});assemble("原稿🙂",&json!({"mode":"append"}),&mut r).unwrap();assert_eq!(r["draft"],"原稿🙂\n\n尾巴");}
 #[test] fn ambiguous_this_paragraph_clarifies(){assert_eq!(scope("把这段改好","正文",None).unwrap()["mode"],"clarify");}
 #[test] fn full_rewrite_cannot_bypass_local_scope(){let mut r=json!({"action":"write","draft":"全部不同"});assert!(assemble("原文",&json!({"mode":"auto"}),&mut r).is_err());}
}
