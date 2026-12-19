import type { ChatMode, ContextChip } from '../../services/api/aiChat';
import { parseClusterName } from '../../utils/clusterUtils';

/** A resource reference as the feature pages have it. */
export interface AIRef {
  kind: string;
  apiVersion?: string;
  namespace?: string;
  name: string;
}

/**
 * What an AI entry point hands to the chat: the message to pre-seed, the
 * context chips Kanivet gathered, and whether this is a fix (the user then
 * picks "in code" or "in cluster").
 */
export interface AskSeed {
  text: string;
  source: string;
  cluster?: string;
  title?: string;
  chips?: ContextChip[];
  /** 'fix' shows the remediation chooser first; otherwise a plain chat. */
  intent?: 'ask' | 'fix';
  mode?: ChatMode;
  /** The resource a fix targets (code-location suggestions use it). */
  resource?: AIRef & { cluster?: string };
  /** Only an explicit immediate action may send without opening the draft. */
  autoSend?: boolean;
  /** Open in the palette's diagnosis sheet instead of the side panel. */
  surface?: 'panel' | 'sheet';
}

/** The window event any page can dispatch to open the chat. */
export const ASK_AI_EVENT = 'kanivet:ask-ai';

/** Opens the AI chat from anywhere without importing the store. */
export function askAI(seed: AskSeed) {
  window.dispatchEvent(new CustomEvent<AskSeed>(ASK_AI_EVENT, { detail: seed }));
}

export function refLabel(r: AIRef): string {
  return r.namespace ? `${r.kind} ${r.namespace}/${r.name}` : `${r.kind} ${r.name}`;
}

/** The cluster chip, labelled with the same display name the cluster tab shows. */
export const clusterChip = (cluster: string, alias?: string): ContextChip => ({ type: 'cluster', label: parseClusterName(cluster, alias).displayName || cluster, cluster });
export const namespaceChip = (cluster: string, namespace: string): ContextChip => ({ type: 'namespace', label: `ns ${namespace}`, cluster, namespace });

export function resourceChip(cluster: string, r: AIRef, includeYaml = true): ContextChip {
  return { type: 'resource', label: refLabel(r), cluster, kind: r.kind, apiVersion: r.apiVersion, namespace: r.namespace, name: r.name, includeYaml };
}

export function textChip(label: string, text: string, type: ContextChip['type'] = 'finding'): ContextChip {
  return { type, label, text };
}

/** Removes chips that duplicate another (same type and target). */
export function dedupeChips(chips: ContextChip[]): ContextChip[] {
  const seen = new Set<string>();
  return chips.filter((c) => {
    const k = [c.type, c.cluster, c.kind, c.namespace, c.name, c.label].join('|');
    if (seen.has(k)) return false;
    seen.add(k);
    return true;
  });
}

// ---- seeds for each entry point -------------------------------------------

interface AuditFindingLike { checkId: string; message: string; container?: string; severity: string; resource: AIRef }
interface AuditCheckLike { id?: string; title: string; explanation: string; fix: string; fixPath?: string }

function checkText(check: AuditCheckLike | undefined, f?: AuditFindingLike): string {
  const lines: string[] = [];
  if (check) lines.push(`Check: ${check.title}`, `Why it matters: ${check.explanation}`);
  if (f) lines.push(`Finding: ${f.container ? f.container + ': ' : ''}${f.message} (severity ${f.severity})`);
  if (check?.fix) lines.push(`Suggested fix snippet${check.fixPath ? ` (at ${check.fixPath})` : ''}:\n${check.fix}`);
  return lines.join('\n');
}

export function auditFixSeed(cluster: string, f: AuditFindingLike, check?: AuditCheckLike): AskSeed {
  return {
    source: 'audit', intent: 'fix', cluster, resource: { ...f.resource, cluster },
    title: `Fix: ${check?.title || f.checkId} on ${f.resource.name}`,
    text: `Fix the audit finding "${check?.title || f.checkId}" on ${refLabel(f.resource)}. Apply the suggested fix adapted to this resource, keeping everything else unchanged.`,
    chips: [clusterChip(cluster), resourceChip(cluster, f.resource), textChip(`Audit: ${check?.title || f.checkId}`, checkText(check, f))],
  };
}

export function auditExplainSeed(cluster: string, f: AuditFindingLike, check?: AuditCheckLike): AskSeed {
  return {
    source: 'audit', intent: 'ask', cluster,
    title: `Explain: ${check?.title || f.checkId}`,
    text: `Explain this audit finding on ${refLabel(f.resource)}: what the risk is in this specific case, whether it is worth fixing, and how.`,
    chips: [clusterChip(cluster), resourceChip(cluster, f.resource), textChip(`Audit: ${check?.title || f.checkId}`, checkText(check, f))],
  };
}

export function auditBulkFixSeed(cluster: string, check: AuditCheckLike, findings: AuditFindingLike[]): AskSeed {
  const list = findings.slice(0, 40).map((f) => `- ${refLabel(f.resource)}${f.container ? ` (container ${f.container})` : ''}: ${f.message}`).join('\n');
  const more = findings.length > 40 ? `\n…and ${findings.length - 40} more` : '';
  return {
    source: 'audit', intent: 'fix', cluster, resource: findings[0] ? { ...findings[0].resource, cluster } : undefined,
    title: `Fix all failing: ${check.title}`,
    text: `Fix every resource failing the audit check "${check.title}" (${findings.length}). Prefer one consistent change (e.g. a shared Helm value or Kustomize patch) over many one-off edits.`,
    chips: [clusterChip(cluster), textChip(`Audit: ${check.title}`, checkText(check)), textChip(`Failing resources (${findings.length})`, list + more, 'text')],
  };
}

interface IssueLike { evaluatedAt?:string; hostOwner?:AIRef; selectedContainer?:string; virtualOwner?: string; members?: {name:string;uid:string;restarts:number;containers?:string[]}[]; id?: string; affected?: AIRef[]; title: string; message: string; reason?: string; hint?: string; severity: string; resource: AIRef; count?: number; since?: string }

function issueText(i: IssueLike) {
  function prioritized<T extends {name:string}>(values:T[]=[]){
    const selected=values.find(v=>v.name===i.resource.name);
    return selected?[selected,...values.filter(v=>v!==selected)]:values;
  }
  return [`${i.title} (${i.severity})`, (i.affected?.length ? "Group example, possibly another member: " : "") + i.message, i.reason ? `Reason: ${i.reason}` : '', i.hint ? `Hint: ${i.hint}` : '', i.count ? `Affected objects: ${i.count}. Earliest observation: ${i.since || 'unknown'}` : '',
    'Report evaluated: ' + (i.evaluatedAt || 'unknown'),
    i.selectedContainer && 'Selected container: ' + i.selectedContainer,
    i.hostOwner && 'Host grouping: ' + refLabel(i.hostOwner),
    i.id && 'Issue ' + i.id,
    i.virtualOwner && 'Virtual owner (read-only evidence): ' + i.virtualOwner,
    ...prioritized(i.members).slice(0,20).map(m => `Pod ${m.name} UID ${m.uid}, all containers combined ${m.restarts} cumulative restarts, unready containers ${m.containers?.join(', ') || 'unknown'}`),
    ...(prioritized(i.affected).slice(0, 20).map(r => 'Affected: ' + refLabel(r))),
    (i.affected?.length || 0) > 20 && `Omitted ${i.affected!.length - 20} more objects`]
    .filter(Boolean).join('\n');
}

export function issueInvestigateSeed(cluster: string, i: IssueLike): AskSeed {
  return {
    source: 'issues', intent: 'ask', autoSend: false, cluster, title: `Investigate: ${i.title}`,
    text: `Investigate this issue on ${refLabel(i.resource)}: separate observations from hypotheses, cite timestamped evidence and identify missing checks. Shared ownership alone does not establish a common cause. Do not make changes.`,
    chips: [clusterChip(cluster), resourceChip(cluster, i.resource), textChip(`Issue: ${i.title}`, issueText(i))],
  };
}

export function issueFixSeed(cluster: string, i: IssueLike): AskSeed {
  if ((i.count || 0) > 1 || i.affected?.length) return issueInvestigateSeed(cluster, i);
  return {
    ...issueInvestigateSeed(cluster, i), intent: 'fix', resource: { ...i.resource, cluster }, title: `Fix: ${i.title}`,
    text: `Find the root cause of this issue on ${refLabel(i.resource)} and fix it.`,
  };
}

export function resourceAskSeed(cluster: string, r: AIRef, what: 'ask' | 'explain-yaml' | 'optimize' | 'fix' = 'ask'): AskSeed {
  const text = {
    ask: `Tell me about ${refLabel(r)}: is it healthy, and is anything worth my attention?`,
    'explain-yaml': `Explain the YAML of ${refLabel(r)} section by section, in plain language, and point out anything unusual or risky.`,
    optimize: `Review the CPU and memory requests/limits of ${refLabel(r)} against its actual usage and recommend better values.`,
    fix: `Fix what is wrong with ${refLabel(r)}.`,
  }[what];
  return {
    source: 'inspector', intent: what === 'fix' || what === 'optimize' ? (what === 'fix' ? 'fix' : 'ask') : 'ask', cluster,
    resource: { ...r, cluster }, autoSend: false,
    title: `${{ ask: 'Ask', 'explain-yaml': 'Explain YAML', optimize: 'Optimize', fix: 'Fix' }[what]}: ${r.name}`,
    text, chips: [clusterChip(cluster), resourceChip(cluster, r)],
  };
}

export function deprecatedApiSeed(cluster: string, r: AIRef, info: { deprecatedApi: string; replacement?: string; removedIn?: string; notes?: string }): AskSeed {
  return {
    source: 'upgrade', intent: 'fix', cluster, resource: { ...r, cluster }, title: `Migrate ${r.kind} ${r.name}`,
    text: `Migrate ${refLabel(r)} off the deprecated API ${info.deprecatedApi}${info.replacement ? ` to ${info.replacement}` : ''}. Update the manifest (or chart/Kustomize source) and any field changes the new version needs.`,
    chips: [clusterChip(cluster), resourceChip(cluster, r), textChip('Deprecated API', [`API: ${info.deprecatedApi}`, info.replacement ? `Replacement: ${info.replacement}` : '', info.removedIn ? `Removed in Kubernetes ${info.removedIn}` : '', info.notes || ''].filter(Boolean).join('\n'))],
  };
}

export function certFixSeed(cluster: string, r: AIRef, problem: string, detail: string): AskSeed {
  return {
    source: 'certs', intent: 'fix', cluster, resource: { ...r, cluster }, title: `Fix certificate: ${r.name}`,
    text: `Fix this TLS certificate problem on ${refLabel(r)}: ${problem}. Work out whether the Ingress/Gateway hosts, the cert-manager Certificate or the issuer needs changing.`,
    chips: [clusterChip(cluster), resourceChip(cluster, r, r.kind !== 'Secret'), textChip('Certificate', detail)],
  };
}

export function networkSeed(cluster: string, from: string, to: string, verdict: string, detail: string, kind: 'explain' | 'policy'): AskSeed {
  return {
    source: 'network', intent: kind === 'policy' ? 'fix' : 'ask', cluster,
    title: kind === 'policy' ? `NetworkPolicy: ${from} → ${to}` : `Why ${verdict}: ${from} → ${to}`,
    text: kind === 'policy'
      ? `Write the least-privilege NetworkPolicy that allows ${from} to reach ${to} (and nothing more), consistent with the policies already in the namespace.`
      : `Explain why traffic from ${from} to ${to} is ${verdict}: which policies decide it and what would change it.`,
    chips: [clusterChip(cluster), textChip(`Path check: ${from} → ${to}`, detail)],
  };
}

export function accessSeed(cluster: string, subject: string, detail: string, kind: 'explain' | 'tighten', role?: AIRef): AskSeed {
  return {
    source: 'access', intent: kind === 'tighten' ? 'fix' : 'ask', cluster, resource: role ? { ...role, cluster } : undefined,
    title: kind === 'tighten' ? `Tighten: ${role?.name || subject}` : `Explain permissions: ${subject}`,
    text: kind === 'tighten'
      ? `Tighten ${role ? refLabel(role) : `the roles bound to ${subject}`} to least privilege: remove wildcard and unused verbs/resources, keep what workloads actually need.`
      : `Explain what ${subject} can do in this cluster, in plain language, and flag anything risky.`,
    chips: [clusterChip(cluster), ...(role ? [resourceChip(cluster, role)] : []), textChip(`Access: ${subject}`, detail)],
  };
}

export function rightsizingSeed(cluster: string, r: AIRef, detail: string, source = 'rightsizing'): AskSeed {
  return {
    source, intent: 'fix', cluster, resource: { ...r, cluster }, title: `Apply recommendation: ${r.name}`,
    text: `Apply this resource recommendation to ${refLabel(r)}: set the requests/limits to the recommended values where they are defined.`,
    chips: [clusterChip(cluster), resourceChip(cluster, r), textChip('Recommendation', detail)],
  };
}

export function compareSeed(cluster: string, left: string, right: string, diffSummary: string, kind: 'explain' | 'reconcile'): AskSeed {
  return {
    source: 'compare', intent: kind === 'reconcile' ? 'fix' : 'ask', cluster,
    title: kind === 'reconcile' ? `Reconcile drift: ${left} ↔ ${right}` : `Explain differences: ${left} ↔ ${right}`,
    text: kind === 'reconcile'
      ? `Reconcile the drift between ${left} and ${right}: decide which side is intended and make the other match.`
      : `Explain the meaningful differences between ${left} and ${right} and which of them matter.`,
    chips: [clusterChip(cluster), textChip(`Diff ${left} ↔ ${right}`, diffSummary, 'yaml')],
  };
}

export function changeSeed(cluster: string, r: AIRef, summary: string, detail: string): AskSeed {
  return {
    source: 'changes', intent: 'ask', cluster, title: `Change: ${r.name}`,
    text: `What did this change to ${refLabel(r)} (${summary}) actually change, and could it have caused any current incident or errors?`,
    chips: [clusterChip(cluster), resourceChip(cluster, r, false), textChip(`Change: ${summary}`, detail, 'yaml')],
  };
}

// ---- command palette: does the input read like a question? -----------------

const QUESTION_STARTS = [
  'why', 'what', "what's", 'whats', 'how', 'is', 'are', 'can', 'could', 'does', 'do', 'did', 'which', 'where', 'when', 'who',
  'should', 'explain', 'show me', 'find', 'tell me', 'help', 'diagnose', 'investigate', 'summarize', 'summarise', 'compare',
];

/** Kind names and short names that make a word read as a resource search. */
const KIND_WORDS = new Set([
  'pod', 'pods', 'po', 'deploy', 'deploys', 'deployment', 'deployments', 'svc', 'service', 'services', 'node', 'nodes', 'no',
  'ns', 'namespace', 'namespaces', 'rs', 'replicaset', 'replicasets', 'sts', 'statefulset', 'statefulsets', 'ds', 'daemonset',
  'daemonsets', 'job', 'jobs', 'cronjob', 'cronjobs', 'cj', 'ing', 'ingress', 'ingresses', 'cm', 'configmap', 'configmaps',
  'secret', 'secrets', 'pvc', 'pvcs', 'pv', 'pvs', 'sa', 'hpa', 'hpas', 'event', 'events', 'ev', 'crd', 'crds', 'role', 'roles',
]);

function isCommandOrStructured(lower: string): boolean {
  if (lower.startsWith('>') || lower.startsWith('/') || lower.startsWith(':')) return true;
  if (/^[\w.-]+:\S/.test(lower) && !lower.includes(' ')) return true; // kind:pod, ns:prod
  if (/^[\w.-]+=[\w.-]+$/.test(lower)) return true; // app=web
  if (/^[\w.-]+\/[\w.-]+$/.test(lower)) return true; // ns/name
  return false;
}

function words(lower: string): string[] {
  return lower.replace(/\?/g, ' ').split(/\s+/).filter(Boolean);
}

/** Words left after a leading interrogative phrase, or -1 when there is none. */
function afterInterrogative(ws: string[]): number {
  const joined = ws.join(' ');
  for (const q of QUESTION_STARTS) {
    if (joined === q || joined.startsWith(q + ' ')) return ws.length - q.split(' ').length;
  }
  return -1;
}

/**
 * Cheap local heuristic: true when palette input is a real question for the
 * AI (interrogative plus enough content, or a sentence that is not a resource
 * search). Short kind/name lookups like "pod ?" or "nginx?" are searches.
 */
export function looksLikeQuestion(raw: string): boolean {
  const s = raw.trim();
  if (s.length < 3) return false;
  const lower = s.toLowerCase();
  if (isCommandOrStructured(lower)) return false;
  const ws = words(lower);
  if (ws.length === 0) return false;
  if (afterInterrogative(ws) >= 2) return true;
  // A short "kind name" or "name?" lookup stays a search.
  if (ws.length <= 2) return false;
  if (s.includes('?')) return true;
  // More than three plain words that are not just kinds and identifiers.
  const plain = ws.filter((w) => /^[a-z']+$/.test(w) && !KIND_WORDS.has(w)).length;
  return ws.length >= 4 && plain >= 3;
}

/** Input that might be a question but reads as a search first ("pod ?", "redis down?"). */
export function maybeQuestion(raw: string): boolean {
  const s = raw.trim();
  if (s.length < 2) return false;
  const lower = s.toLowerCase();
  if (isCommandOrStructured(lower)) return false;
  return s.includes('?') || afterInterrogative(words(lower)) >= 1;
}

/**
 * Where the palette's "Ask AI" row goes: 'first' for real questions, 'after'
 * the first result group (compact) for search-like input that might still be
 * a question, 'last' after the network "can X reach Y" result, and nowhere
 * for ">" commands, cluster switching or plain resource searches.
 */
export function paletteAskPosition(query: string, results: { resource?: { id?: string } }[], clusterMode: boolean): 'first' | 'after' | 'last' | null {
  const q = query.trim();
  if (clusterMode || q.startsWith('>')) return null;
  if (looksLikeQuestion(q)) {
    if (results.some((r) => r.resource?.id === 'cmd:can-reach-run')) return 'last';
    return 'first';
  }
  if (maybeQuestion(q)) return 'after';
  return null;
}

/**
 * Whether the question refers to a resource: it names it, or says "this
 * pod" / "this deployment" / "it" about the one open in the inspector.
 */
export function questionRefersTo(query: string, r: { kind: string; name: string }): boolean {
  const lower = query.toLowerCase();
  const name = r.name.toLowerCase();
  if (name && lower.includes(name)) return true;
  // A typed prefix of the name that is clearly an identifier (e.g. "reconciliation-worker").
  const ws = words(lower);
  if (ws.some((w) => w.length >= 6 && /[-.\d]/.test(w) && name.startsWith(w))) return true;
  const kind = r.kind.toLowerCase();
  const nouns = ['resource', 'one', 'workload', kind, kind + 's'];
  const short = Object.entries({ deployment: 'deploy', service: 'svc', statefulset: 'sts', daemonset: 'ds', configmap: 'cm' }).find(([k]) => k === kind);
  if (short) nouns.push(short[1]);
  const re = new RegExp(`\\b(this|that|the selected|the open)\\s+(${nouns.map((n) => n.replace(/[^a-z0-9]/g, '')).join('|')})\\b`);
  if (re.test(lower)) return true;
  return /\b(it|its|it's)\b/.test(lower);
}

/** Text form of a rightsizing workload report for the prompt. */
export function rightsizingDetail(w: any): string {
  const fmt = (r: any) => (r ? [`request ${r.request ?? '-'}`, r.limit != null ? `limit ${r.limit}` : '', `recommended ${r.recommended ?? '-'}`, r.recommendedLimit != null ? `recommended limit ${r.recommendedLimit}` : '', r.p95 != null ? `p95 ${r.p95}` : '', r.max != null ? `max ${r.max}` : ''].filter(Boolean).join(', ') : '-');
  return [
    `Verdict: ${w.verdict}${w.confidence ? ` (confidence ${w.confidence})` : ''}${w.monthlySavings ? `, monthly savings ${w.monthlySavings}` : ''}`,
    ...(w.containers || []).map((c: any) => `- container ${c.container}: CPU ${fmt(c.cpu)} (millicores); memory ${fmt(c.memory)} (bytes)`),
    w.change?.summary ? `Last change: ${w.change.summary}` : '',
  ].filter(Boolean).join('\n');
}
