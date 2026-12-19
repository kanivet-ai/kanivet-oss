import type { MetricType } from './metricsFormat';

type Chart = {
  cluster: string;
  namespace: string;
  name: string;
  metric: MetricType;
  range: string;
};
let pending: Chart | undefined;
export const chartEvent = 'kanivet:show-pod-chart';
export function revealChart(chart: Chart) {
  pending = chart;
  window.dispatchEvent(new Event(chartEvent));
  window.setTimeout(() => {
    if (pending === chart) pending = undefined;
  }, 15000);
}
export function takeChart(cluster: string, namespace: string, name: string) {
  if (
    !pending ||
    pending.cluster !== cluster ||
    pending.namespace !== namespace ||
    pending.name !== name
  )
    return;
  const chart = pending;
  pending = undefined;
  return chart;
}
