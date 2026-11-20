// Même logique de branchement que `vk_onboarding::Questionnaire::next_after` (testée des deux côtés).
import type { Answer, Question } from "../../ipc/api";

function applies(q: Question, a: Record<string, Answer>): boolean {
  if (!q.only_if) return true;
  const [qid, opt] = q.only_if.split("=").map((s) => s.trim());
  const v = a[qid];
  return Array.isArray(v) && v.includes(opt);
}

export function nextQuestion(qs: Question[], current: string | null, a: Record<string, Answer>): Question | null {
  let start = 0;
  if (current) {
    const q = qs.find((x) => x.id === current);
    if (!q) return null;
    const ans = a[current];
    if (Array.isArray(ans)) {
      const target = ans.map((o) => q.next[o]).find(Boolean);
      if (target) return qs.find((x) => x.id === target) ?? null;
    }
    start = qs.indexOf(q) + 1;
  }
  return qs.slice(start).find((q) => applies(q, a)) ?? null;
}
