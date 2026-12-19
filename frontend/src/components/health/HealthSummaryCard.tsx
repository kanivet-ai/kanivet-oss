import React, { useEffect, useState } from 'react';
import { getHealthAudit } from '../../services/api/health';
import { useIssues } from './healthStore';
import { openHealthPage } from './healthActions';
import { IssueRow, ScoreRing } from './HealthParts';
import { getCisReport } from '../../services/api/cis';
import { openCisBenchmark } from './cis/openCis';
import './Health.css';
import './cis/CIS.css';

/** The overview's health card: open issues by severity, the top few, and the audit score. */
const HealthSummaryCard: React.FC<{ cluster: string }> = ({ cluster }) => {
  const { report, error,updatedAt } = useIssues(cluster);
  const [score, setScore] = useState<number | null>(null);
  useEffect(() => {
    let live = true;
    setScore(null);
    getHealthAudit(cluster).then((r) => { if (live) setScore(r.score); }).catch(() => {});
    return () => { live = false; };
  }, [cluster]);
  const [cis, setCis] = useState<number | null>(null);
  useEffect(() => {
    let live = true;
    setCis(null);
    getCisReport(cluster).then((r) => { if (live) setCis(r.score); }).catch(() => {});
    return () => { live = false; };
  }, [cluster]);

  if (error && !report) return <div role="alert">Issue check unavailable · {error}</div>;
  const s = report?.summary;
  return (
    <div className="health-summary">
      <div className="ap-card health-summary-card">
        <button type="button" className="health-summary-stats" onClick={() => void openHealthPage(cluster, 'issues')} title="Open Issues">
          <div className="health-summary-title">Issues</div>
          {updatedAt>0 && <span className="health-issue-age">Checked {new Date(updatedAt).toLocaleTimeString()}</span>}
          <div className="health-summary-counts">
            <span className="health-summary-count"><span className="ap-dot ap-dot--danger" /><b className="ap-tnum">{s ? s.critical : '–'}</b> critical</span>
            <span className="health-summary-count"><span className="ap-dot ap-dot--warning" /><b className="ap-tnum">{s ? s.warning : '–'}</b> warning</span>
            <span className="health-summary-count"><span className="ap-dot ap-dot--info" /><b className="ap-tnum">{s ? s.info : '–'}</b> info</span>
          </div>
        </button>
        <div className="health-summary-top">
          {error && <div role="alert">Update failed · showing earlier results</div>}
          {!!report?.unavailable?.length && <div role="status">Partial check · {report.unavailable.join(', ')} unavailable</div>}
          {report && report.issues.length === 0 && <div className="health-summary-ok">No issues in checked resources.</div>}
          {report?.issues.slice(0, 3).map((i) => <IssueRow key={i.id} cluster={cluster} issue={i} />)}
        </div>
        <div className="health-summary-scorecol">
          <button type="button" className="health-summary-score" onClick={() => void openHealthPage(cluster, 'audit')} title="Open Audit">
            {score !== null ? <ScoreRing score={score} size={52} label="Audit score" /> : <div className="ap-skeleton health-ring-skeleton" />}
            <span className="health-summary-title">Audit</span>
          </button>
          {cis !== null && (
            <button type="button" className="health-summary-cis" onClick={() => void openCisBenchmark(cluster)} title="Open the CIS benchmark">
              CIS {cis}%
            </button>
          )}
        </div>
      </div>
    </div>
  );
};

export default HealthSummaryCard;
