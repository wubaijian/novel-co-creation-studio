export default function RewriteOutcome({check}:{check?:{kind:string;beforeExcerpt?:string;afterExcerpt?:string;scopeNote?:string}}){
 if(!check?.beforeExcerpt&&!check?.afterExcerpt)return null;
 return <details className="rewrite-actual-diff"><summary>实际文字差异（不是模型自述）</summary><p>{check.scopeNote||'以下是差异节选，不代表所有意见都已落实。'}</p><h4>原稿</h4><pre>{check.beforeExcerpt||'（此处新增）'}</pre><h4>收到的新稿</h4><pre>{check.afterExcerpt||'（此处删除）'}</pre></details>;
}
