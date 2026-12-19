import { useState } from 'react';
import { notifyApp } from '../../services/appNotifications';
import { getErrorMessage } from '../../utils/errorMessage';
import {
  matchesTarget,
  useForwards,
  changeForward,
  createForward,
  type Destination,
  localAddress,
} from './forwardStore';

export function ForwardButton(target: Destination & { protocol?: string }) {
  const { rows } = useForwards(target.cluster);
  const row = rows.find((item) => matchesTarget(item, target));
  const [pending, setPending] = useState(false);
  if (target.protocol && target.protocol !== 'TCP') return null;
  async function toggle() {
    setPending(true);
    try {
      if (row) await changeForward(row, row.active ? 'stop' : 'start');
      else await createForward(target);
    } catch (e) {
      notifyApp(
        'port-forward',
        {
          type: 'error',
          message: getErrorMessage(e, 'Could not forward port'),
        },
        { ignoreGlobalGap: true, cooldownMs: 0 },
      );
    } finally {
      setPending(false);
    }
  }
  return (
    <button
      type="button"
      className={`${target.kind === 'Service' ? 'port-fwd-btn' : 'port-btn'} ap-btn ap-btn--sm ${row?.active ? 'active' : ''}`}
      disabled={pending || row?.busy}
      onClick={(e) => {
        e.stopPropagation();
        void toggle();
      }}
      title={
        row?.active
          ? 'Stop forwarding ' + localAddress(row.localPort)
          : 'Forward port and manage it in Network → Port forwards'
      }
    >
      {pending || row?.busy ? '…' : row?.active ? row.localPort : 'Forward'}
    </button>
  );
}

export function ForwardCount({ cluster }: { cluster: string }) {
  const { rows } = useForwards(cluster);
  const count = rows.filter((r) => r.active).length;
  return count ? (
    <span
      className="ap-badge ap-badge--info ap-tnum"
      title="Active port forwards"
      aria-label={
        count + (count === 1 ? ' active port forward' : ' active port forwards')
      }
    >
      {count}
    </span>
  ) : null;
}
