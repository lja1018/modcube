import type { Group, Part } from './backend.ts';

const plain = (text: string) => text.replace(/ÿc./gu, '').toLowerCase();

/** 종류 이름이 맞으면 그 종류를 모두, 아니면 이름이나 문구가 맞는 것만 남긴다 */
export function findParts(groups: Group[], query: string): Group[] {
  const q = query.trim().toLowerCase();
  if (!q) return groups;
  const hit = (p: Part) => [p.name, p.word?.text, p.word?.original].some((t) => t && plain(t).includes(q));
  return groups.map((g) => (g.name.toLowerCase().includes(q) ? g : { ...g, parts: g.parts.filter(hit) })).filter((g) => g.parts.length > 0);
}

export function withOut(groups: Group[], ids: ReadonlySet<string>, out: boolean): Group[] {
  return groups.map((g) => (g.parts.some((p) => ids.has(p.id)) ? { ...g, parts: g.parts.map((p) => (ids.has(p.id) ? { ...p, out } : p)) } : g));
}
