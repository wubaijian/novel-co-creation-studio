
fn clauses(input:&str)->impl Iterator<Item=&str>{input.split(['，','。','！','？','；',',',';','\n']).map(str::trim).filter(|s|!s.is_empty())}
fn negative(s:&str)->bool{let s=s.trim_start_matches("请").trim_start_matches("这次").trim_start_matches("我");["不想","不需要","不要","不用","别","禁止","暂不","先不"].iter().any(|p|s.starts_with(p))}
fn question(s:&str)->bool{["是什么意思","什么意思","怎么使用","怎么用","有什么区别","为什么","在讲什么","想讲什么","在写什么","想写什么","只解释","解释一下","说明一下"].iter().any(|p|s.contains(p))}
fn writing(s:&str)->bool{!negative(s)&&!question(s)&&["写一段","写一版","写一章","试写","直接写","续写","接着写","往下写","帮我写","生成正文","重写这稿","重写本章","全文重写","整章重写","整稿重写","再试一版","再来一版"].iter().any(|p|s.contains(p))}
fn planning(s:&str)->bool{
 if negative(s){return false;}
 // Explicit requests to see an idea first are discussion, even on a blank
 // chapter. Do not classify a prose topic or a negated plan request as one.
 let requests=["先想想怎么写","先帮我想想怎么写","先帮我想一版","先想个方案","先给个方案","先给我一个方案","先给一版方案","先看看方案","先看方案","先给方向","先帮我构思","先讨论怎么写"];
 ["","请","你","请你","我想","我想让你","我想请你","麻烦你","能不能","你能不能","帮我"].iter().any(|prefix|{
  let Some(rest)=s.strip_prefix(prefix) else{return false;};
  ["","这章","这一章","本章","这次"].iter().any(|topic|rest.trim().strip_prefix(topic).is_some_and(|r|requests.iter().any(|p|r.trim().starts_with(p))))
 })
}
pub fn explicit(input:&str)->&'static str{
 let pieces:Vec<_>=clauses(input).collect();
 // A styling limit (e.g. 不要写得太华丽) is not a prohibition on writing.
 let stop=pieces.iter().any(|s|["不要写","不用写","先别写","不写了"].iter().any(|p|s.ends_with(p))||["不写正文","不要写正文","先别写正文","先别改正文","不要修改正文","不要改正文","暂时不写","暂不写","先不写"].iter().any(|p|s.contains(p)));
 let discuss=pieces.iter().any(|s|planning(s)||(!negative(s)&&["先聊","只聊","只讨论","先讨论","只解释","只分析","只评价"].iter().any(|p|s.contains(p))));
 if stop||discuss{return "talk";}
 if pieces.iter().any(|s|writing(s)){return "write";}
 if pieces.iter().any(|s|question(s)){return "talk";}
 "auto"
}
pub fn whole_requested(input:&str)->bool{clauses(input).any(|s|!negative(s)&&!question(s)&&(["再来一版","再试一版","全文重写","全部重写","整章重写","重写这稿","重写本章","重写这一章"].iter().any(|p|s.contains(p))||(s.contains("整稿")&&["重写","改写","再写","修改","润色"].iter().any(|p|s.contains(p)))))}
pub fn edit_requested(input:&str)->bool{clauses(input).any(|s|!negative(s)&&!question(s)&&["修改","改成","改为","改一下","改一改","改掉","改好","润色","删掉","删除","替换","缩短","补充","精简","调整","只改","改最后","改第一","改前","改后"].iter().any(|p|s.contains(p)))}

#[cfg(test)]mod tests{use super::*;use crate::cowrite::editing;
 #[test]fn questions_are_not_write_permission(){for s in ["整稿重写是什么意思？","只解释一下这章在讲什么","这章想讲什么内容，我不知道，字数也不达标"]{assert!(!whole_requested(s));assert!(!edit_requested(s));assert_ne!(explicit(s),"write");assert_eq!(editing::scope(s,"原稿",None).unwrap()["mode"],"talk");}}
 #[test]fn negative_discussion_and_style_constraints(){assert_eq!(explicit("我不想先讨论，直接写一版"),"write");assert_eq!(explicit("不要写得太华丽，直接写一版"),"write");assert_eq!(explicit("请先别改正文，只解释一下"),"talk");assert_eq!(explicit("先讨论，不要直接写正文"),"talk");assert!(whole_requested("请整稿重写"));assert!(!whole_requested("不要整稿重写，只改最后一句"));assert!(edit_requested("只改最后一句"));}
}
