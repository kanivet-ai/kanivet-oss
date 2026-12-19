import {core,openSpaces,resourceDraft} from '../spaces/bridge';
import {LayersIcon} from '@radix-ui/react-icons';
import { useInvestigations, caseKey } from '../health/investigation';
import { useIssues } from '../health/healthStore';
import { issueInvestigateSeed } from './aiContext';
import React from 'react';
import AIButton from './AIButton';
import { askAI, resourceAskSeed, type AIRef } from './aiContext';
import { SparkleIcon } from './AIIcons';

const WORKLOADS = new Set(['Deployment', 'StatefulSet', 'DaemonSet', 'ReplicaSet', 'Job', 'CronJob', 'Pod', 'Rollout']);

function refOf(resource: any): AIRef | null {
  const name = resource?.metadata?.name;
  if (!name || !resource?.kind) return null;
  return { kind: resource.kind, apiVersion: resource.apiVersion, namespace: resource.metadata?.namespace, name };
}

/** Inspector header: "Ask AI about this" (opens the chat with the resource
 * and its redacted YAML attached; the user types the question). */
export const InspectorAskAI: React.FC<{ resource: any; cluster: string }> = ({ resource, cluster }) => {
  const r = refOf(resource);
  if (!r) return null;
  return <ScopedAsk cluster={cluster} r={r} uid={resource.metadata.uid} />;
};

const ScopedAsk = ({ cluster, r, uid }: { cluster: string; r: AIRef; uid?: string }) => {
  const item = useInvestigations((s) =>
    s.inspection?.cluster === cluster ? s.inspection : s.cases.find((c) => caseKey(c) === s.active[cluster]),
  );
  const matches =
    item &&
    (!item.member?.uid || item.member.uid === uid) &&
    item.target.kind === r.kind &&
    item.target.name === r.name &&
    item.target.namespace === r.namespace;
  const { report, error } = useIssues(matches ? cluster : null);
  const issue =
    matches &&
    !error &&
    report?.issues.find(
      (i) => i.id === item.id && (!item.member?.uid || i.members?.some((m) => m.uid === item.member?.uid)),
    );
  return (
    <>
      {core && (
        <button className="quick-action-btn" title="Review a resource reference before pasting it into a Herdr session"
          onClick={() => openSpaces(resourceDraft(cluster, r))}>
          <span className="ap-action-icon"><LayersIcon /></span>
          <span className="ap-action-label">Ask in Spaces</span>
        </button>
      )}
      {issue && (
        <AIButton
          variant="action"
          label="Review issue"
          seed={() =>
            issueInvestigateSeed(cluster, {
              ...issue,
              resource: r,
              hostOwner: issue.resource,
              selectedContainer: item?.container,
            })
          }
        />
      )}
      <AIButton
        variant="action"
        label={issue ? 'Ask about resource only' : 'Ask AI'}
        title="Ask AI about this resource (⌘J)"
        seed={() => resourceAskSeed(cluster, r, 'ask')}
      />
    </>
  );
};

/** Items for the inspector's "More" menu. */
export const InspectorAIMenuItems: React.FC<{ resource: any; cluster: string }> = ({ resource, cluster }) => {
  const r = refOf(resource);
  if (!r) return null;
  const item = (label: string, what: 'explain-yaml' | 'optimize' | 'fix') => (
    <button
      type="button"
      className="quick-action-btn tab-content-action-btn ai-menu-item"
      role="menuitem"
      onClick={() => askAI({ ...resourceAskSeed(cluster, r, what), autoSend: false })}
    >
      <span className="ap-action-icon ai-btn-icon">
        <SparkleIcon size={13} />
      </span>
      <span className="ap-action-label">{label}</span>
    </button>
  );
  return (
    <>
      {item('Explain this YAML', 'explain-yaml')}
      {WORKLOADS.has(r.kind) && item('Optimize resources', 'optimize')}
      {item('Fix with AI', 'fix')}
    </>
  );
};
