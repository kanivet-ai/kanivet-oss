import { useInvestigations, caseKey, type Investigation } from './investigation';
import { openHealthPage } from './healthActions';

export function CaseLink({
  cluster,
  label,
  focus,
}: {
  cluster: string;
  label: string;
  focus: (item: Investigation) => void;
}) {
  const item = useInvestigations((s) => s.cases.find((c) => c.cluster === cluster && caseKey(c) === s.active[cluster]));
  if (!item) return null;
  return (
    <div
      style={{
        display: 'flex',
        gap: 8,
        flexWrap: 'wrap',
        alignItems: 'center',
        padding: '6px 12px',
        fontSize: 12,
        overflowWrap: 'anywhere',
      }}
    >
      <button className="ap-btn ap-btn--sm" onClick={() => void openHealthPage(cluster, 'issues')}>
        Return to investigation
      </button>
      <span>
        {item.target.namespace}/{item.target.name} · host {item.owner.kind} {item.owner.name}
        {item.virtualOwner
          ? ' · virtual controller at save time ' + item.virtualOwner
          : item.owner.kind === 'Service'
            ? ' · workload unconfirmed'
            : ''}
      </span>
      {item.target.namespace && (
        <button className="ap-btn ap-btn--sm" onClick={() => focus(item)}>
          {label}
        </button>
      )}
    </div>
  );
}
