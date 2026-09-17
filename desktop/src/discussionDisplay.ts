// Presentation only. Stored messages, review payloads and model context remain verbatim.
const questionHeader = /^[\t ]*问题ID[\t ]*=[\t ]*[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}[\t ]*[:：][\t ]*/gim;

export function discussionDisplay(text: string): string {
  return text.replace(questionHeader, '问题：');
}

function excerpt(text: string, limit: number): string {
  const chars = Array.from(text.replace(/\s+/g, ' ').trim());
  return chars.length > limit ? chars.slice(0, limit).join('') + '…' : chars.join('');
}

export function discussionRecap(text: string): string {
  const clean = discussionDisplay(text);
  // Extract the author's answers, not question labels/IDs or invented literary decisions.
  if (clean !== text) {
    const answers = [...clean.matchAll(/(?:^|\n)[\t ]*(?:作者回答|自由补充)[:：][\t ]*([\s\S]*?)(?=\n[\t ]*(?:问题：|自由补充[:：])|$)/g)]
      .map(match => match[1].trim()).filter(Boolean);
    if (answers.length) {
      const limit = answers.length === 1 ? 180 : answers.length === 2 ? 100 : 68;
      const brief = answers.slice(0, 3).map(answer => excerpt(answer, limit)).join(' / ');
      return `你的回答摘记：${brief}${answers.length > 3 ? `（另有 ${answers.length - 3} 段回答，可在下方查看）` : ''}`;
    }
  }
  return excerpt(clean.replace(/^自由补充[:：][\t ]*/, ''), 200);
}
