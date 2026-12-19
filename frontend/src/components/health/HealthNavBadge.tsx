import React from 'react';
import { useIssues } from './healthStore';
import { badgeFor } from './healthView';
import './Health.css';

/** The Issues sidebar row's live count: critical issues, else warnings. */
const HealthNavBadge: React.FC<{ cluster?: string }> = ({ cluster }) => {
  const { report, error } = useIssues(cluster, true);
  if (error) return <span role="status" title={error}>Stale</span>;
  if(report?.unavailable?.length)return <span role="status" title={report.unavailable.join(', ') + ' unavailable'}>Partial</span>;
  const b = badgeFor(report?.summary);
  if (!b) return null;
  return (
    <span title="Checks every minute, or every 20 seconds while viewing health details" className={`health-nav-badge health-nav-badge--${b.tone} ap-tnum`} aria-label={`${b.count} ${b.tone === 'danger' ? 'critical' : 'warning'} issues`}>
      {b.count > 99 ? '99+' : b.count}
    </span>
  );
};

export default HealthNavBadge;
