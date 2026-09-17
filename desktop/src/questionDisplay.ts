type Question={id:string;question:string;status:string;authorAnswer:string;aiUnderstanding:string;candidates?:unknown[]};
// Only collapse idle, unanswered, candidate-free copies. Never hide editable or answered rows.
export function distinctDeferredQuestions<T extends Question>(items:T[]):T[]{
 const seen=new Set<string>();return items.filter(q=>{
  if(!['deferred','later'].includes(q.status)||q.authorAnswer.trim()||q.aiUnderstanding.trim()||q.candidates?.length)return true;
  const key=JSON.stringify([q.question.trim(),q.status]);if(seen.has(key))return false;seen.add(key);return true;
 });
}
