import React, { useState } from 'react';
import { CheckIcon, ClipboardCopyIcon, FileTextIcon, ReaderIcon, EnterIcon } from '@radix-ui/react-icons';
import ResourceLink from '../ResourceLink';
import type { HealthIssue, HealthRef, HealthSeverity } from '../../types/health';
import { ageLabel, SEVERITY_DOT, SEVERITY_LABEL, scoreTone } from './healthView';
import { canOpenLogs, openInspector, openLogs, openYamlEditor } from './healthActions';
import { remember, useInvestigations } from './investigation';
import { openHealthPage } from './healthActions';
import AIButton from '../ai/AIButton';
import { issueFixSeed, issueInvestigateSeed } from '../ai/aiContext';
import './Health.css';

export const ScoreRing: React.FC<{ score: number; size?: number; label?: string }> = ({ score, size = 64, label }) => {
  const stroke = Math.max(4, Math.round(size / 11));
  const r = (size - stroke) / 2;
  const c = 2 * Math.PI * r;
  const tone = scoreTone(score);
  return (
    <div
      className={`health-ring health-ring--${tone}`}
      style={{ width: size, height: size }}
      role="img"
      aria-label={`${label || 'Score'} ${score} of 100`}
    >
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
        <circle className="health-ring-track" cx={size / 2} cy={size / 2} r={r} strokeWidth={stroke} fill="none" />
        <circle
          className="health-ring-value"
          cx={size / 2}
          cy={size / 2}
          r={r}
          strokeWidth={stroke}
          fill="none"
          strokeLinecap="round"
          strokeDasharray={`${(c * Math.max(0, Math.min(100, score))) / 100} ${c}`}
          transform={`rotate(-90 ${size / 2} ${size / 2})`}
        />
      </svg>
      <span className="health-ring-label ap-tnum" style={{ fontSize: Math.round(size / 3.4) }}>
        {score}
      </span>
    </div>
  );
};

export const SeverityDot: React.FC<{ severity: HealthSeverity }> = ({ severity }) => (
  <span className={`ap-dot ${SEVERITY_DOT[severity]}`} title={SEVERITY_LABEL[severity]} />
);

export const RefLink: React.FC<{ cluster: string; r: HealthRef; showKind?: boolean }> = ({
  cluster,
  r,
  showKind = true,
}) => (
  <ResourceLink cluster={cluster} apiVersion={r.apiVersion || 'v1'} kind={r.kind} name={r.name} namespace={r.namespace}>
    {showKind ? <span className="health-ref-kind">{r.kind}</span> : null}
    <span className="health-ref-name">{r.name}</span>
  </ResourceLink>
);

/** A YAML fix with copy and, when the object can be edited, open in the YAML editor. */
export const FixSnippet: React.FC<{ cluster: string; fix: string; path?: string; target?: HealthRef }> = ({
  cluster,
  fix,
  path,
  target,
}) => {
  const [copied, setCopied] = useState(false);
  const copy = () => {
    navigator.clipboard
      ?.writeText(fix)
      .then(() => {
        setCopied(true);
        setTimeout(() => setCopied(false), 1500);
      })
      .catch(() => {});
  };
  const editable = target && path !== 'new object';
  return (
    <div className="health-fix">
      <div className="health-fix-bar">
        <span className="health-fix-path">{path ? `Under ${path}` : 'Fix'}</span>
        <button
          type="button"
          className="ap-icon-btn ap-icon-btn--sm"
          onClick={copy}
          title="Copy snippet"
          aria-label="Copy snippet"
        >
          {copied ? <CheckIcon /> : <ClipboardCopyIcon />}
        </button>
        {editable && (
          <button
            type="button"
            className="ap-icon-btn ap-icon-btn--sm"
            title="Open in YAML editor"
            aria-label="Open in YAML editor"
            onClick={() => {
              void openYamlEditor(cluster, target!);
            }}
          >
            <FileTextIcon />
          </button>
        )}
      </div>
      <pre className="health-fix-code">{fix}</pre>
    </div>
  );
};

function IssueActions({ cluster, issue, target }: { cluster: string; issue: HealthIssue; target: HealthRef }) {
  const member = issue.members?.find((m) => m.name === target.name);
  const [picked, setPicked] = useState('');
  const container = member?.containers?.includes(picked) ? picked : member?.containers?.[0];
  const subject = { ...issue, resource: target, selectedContainer: container, hostOwner: issue.resource };

  return (
    <div className="health-evidence-actions">
      {member && (
        <details style={{ flexBasis: '100%' }}>
          <summary>Compare restarts · {member.restarts} across all containers</summary>
          {member.readyPeer ? (
            <p>
              Same controller UID · <RefLink cluster={cluster} r={{ ...target, name: member.readyPeer.name }} /> was
              Ready with {member.readyPeer.restarts} cumulative restarts. Pod ages may differ.
            </p>
          ) : (
            <p>No unambiguous Ready sibling in this snapshot.</p>
          )}
        </details>
      )}
      {container && (
        <select
          className="ap-select"
          aria-label="Unready container"
          value={container}
          onChange={(e) => setPicked(e.target.value)}
        >
          {member?.containers?.map((name) => (
            <option key={name}>{name}</option>
          ))}
        </select>
      )}
      {canOpenLogs(target) && (
        <button
          className="ap-btn ap-btn--sm"
          title={target.name}
          onClick={() => void openLogs(cluster, target, container)}
        >
          <ReaderIcon /> Logs
        </button>
      )}
      <button
        className="ap-btn ap-btn--sm"
        onClick={() => {
          useInvestigations.setState({ inspection: { cluster, id: issue.id, target, container, member } });
          void openInspector(cluster, target);
        }}
      >
        <EnterIcon /> Inspect
      </button>
      <button
        className="ap-btn ap-btn--sm"
        title="Save identifiers and counts on this device"
        onClick={() => {
          remember(cluster, issue, target, container);
          void openHealthPage(cluster, 'issues');
        }}
      >
        Save investigation
      </button>
      <AIButton label="Review AI context" seed={() => issueInvestigateSeed(cluster, subject)} />
      {!issue.affected?.length && issue.count === 1 && (
        <AIButton label="Prepare fix" seed={() => issueFixSeed(cluster, subject)} />
      )}
    </div>
  );
}

export const IssueRow: React.FC<{ cluster: string; issue: HealthIssue; compact?: boolean; now?: number }> = ({
  cluster,
  issue,
  compact,
  now,
}) => {
  const [open, setOpen] = useState(false);
  const [selected, setSelected] = useState('');
  const age = ageLabel(issue.since, now);
  const members = issue.affected || [];
  const target = members.length ? members.find((m) => m.name === selected) : issue.resource;
  return (
    <div className={`health-issue${open ? ' is-open' : ''}`}>
      <div className="health-issue-main">
        <SeverityDot severity={issue.severity} />
        <div className="health-issue-text">
          <button
            type="button"
            className="health-issue-title health-disclosure"
            aria-expanded={open}
            onClick={() => setOpen((v) => !v)}
          >
            <span aria-hidden>{open ? '▾' : '▸'}</span>
            <span>{issue.title}</span>
            {issue.trend && <span className="ap-badge ap-badge--sm">{issue.trend}</span>}
            {issue.virtualOwner && <span className="health-issue-ns">{issue.virtualOwner}</span>}
            <span className="health-issue-reason ap-mono">{issue.reason}</span>
            {issue.source === 'event' && <span className="ap-badge ap-badge--sm">event</span>}
          </button>
          {!compact && (
            <div className="health-issue-sub">
              <RefLink cluster={cluster} r={issue.resource} />
              <span className="health-issue-ns">{issue.resource.namespace}</span>
            </div>
          )}
        </div>
        {age && (
          <span className="health-issue-age" title={issue.since}>
            {age}
          </span>
        )}
      </div>
      {open && (
        <div className="health-issue-more">
          <div className="health-issue-msg">
            {members.length > 0 && <strong>Group example · </strong>}
            {issue.message}
            <button
              type="button"
              className="ap-btn ap-btn--sm"
              title="Copy issue message"
              onClick={() => void navigator.clipboard.writeText(issue.message)}
            >
              Copy
            </button>
          </div>
          {issue.hint && <div className="health-issue-hint">{issue.hint}</div>}
          {members.length > 0 && (
            <>
              {!issue.virtualOwner && issue.resource.kind === 'Service' && (
                <p>Shared host Service. These pods may belong to different virtual workloads.</p>
              )}
              <select
                className="ap-select"
                aria-label="Affected object"
                value={target?.name || ''}
                onChange={(e) => setSelected(e.target.value)}
              >
                <option value="">Choose one of {members.length} affected objects…</option>
                {members.map((m) => (
                  <option key={m.name} value={m.name}>
                    {m.kind} · {m.name}
                  </option>
                ))}
              </select>
              {!target && <AIButton label="Review group evidence" seed={() => issueInvestigateSeed(cluster, issue)} />}
            </>
          )}
          {target && <IssueActions key={target.name} cluster={cluster} issue={issue} target={target} />}
        </div>
      )}
    </div>
  );
};

export const HealthEmpty: React.FC<{ title: string; detail?: string; action?: React.ReactNode }> = ({
  title,
  detail,
  action,
}) => (
  <div className="health-empty">
    <div className="health-empty-title">{title}</div>
    {detail && <div className="health-empty-detail">{detail}</div>}
    {action}
  </div>
);

export const UnavailableNote: React.FC<{ kinds?: string[] }> = ({ kinds }) =>
  kinds && kinds.length > 0 ? (
    <div className="health-unavailable" role="note">
      <span className="ap-dot ap-dot--warning" />
      Could not read {kinds.join(', ')}; checks over them were skipped.
    </div>
  ) : null;
