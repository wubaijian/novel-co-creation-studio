export type ReviewItem = {id:string;title:string;content:string;sourceText:string;reason:string;updatedAt:string;conflict:string;changeKind?:string};
export type ReviewEdit = {id:string;title:string;content:string;decision:'confirm'|'later'|'reject';expectedUpdatedAt:string};
export function integrationStamp(baseArtifact:unknown,sessionId:string,lastMessageId:string,entries:ReviewEdit[]):string {
  return JSON.stringify({baseArtifact,sessionId,lastMessageId,entries});
}
export function pendingSettingItems<T extends {status:string;title:string;content:string}>(drafts:T[],formal:{title:string;content:string}[]):T[] {
  return drafts.filter(d=>!['confirmed','rejected','deprecated','grouped'].includes(d.status)&&!formal.some(m=>m.title===d.title&&m.content===d.content));
}
export function preparationReviewHeading(pending:number,confirmed:boolean):string {
  return pending?'本次整理 · 待你确认':confirmed?'本次内容已确认':'本次整理 · 暂无待确认内容';
}
export function reviewEdit(item:ReviewItem):ReviewEdit {
  return {id:item.id,title:item.title,content:item.content,decision:item.conflict||item.changeKind==='defer'?'later':'confirm',expectedUpdatedAt:item.updatedAt};
}
export function proposalPreview(base:string,items:ReviewItem[],edits:Record<string,ReviewEdit>):string {
  // Never append a removal/update as if it were an addition. Those require a full reviewed revision.
  const added=items.filter(i=>edits[i.id]?.decision==='confirm'&&i.changeKind==='add').map(i=>`### ${edits[i.id].title}\n\n${edits[i.id].content}`);
  return [base.trim(),...added].filter(Boolean).join('\n\n');
}
export function provenance(source:string):string {
  if(/AI|候选|方案|推演|模型/.test(source))return 'AI 建议或经你选择的方案';
  return source.trim()?'依据你的表达整理（请核对原话）':'来源未标明，请核对';
}
export function shortText(text:string,max=150):string {return text.length>max?text.slice(0,max)+'…':text;}
