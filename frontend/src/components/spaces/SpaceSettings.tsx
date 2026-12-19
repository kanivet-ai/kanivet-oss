import { change, defaults, playChime, usePreferences } from './preferences';
import './SpaceSettings.css';
export default function SpaceSettings() {
  const p = usePreferences();
  return (
    <section className="space-settings" aria-label="Spaces and terminals">
      <header>
        <strong>Spaces &amp; terminals</strong>
        <button className="ap-btn ap-btn--sm" onClick={() => change(defaults)}>
          Reset preferences
        </button>
      </header>
      <div className="ap-card">
        {(
          [
            [
              'chime',
              'Chime for background completions and requests for input',
            ],
            ['alerts', 'Show background agent notifications'],
            ['groupBySpace', 'Group agents by space instead of status'],
            ['keep', 'Recover new sessions after restart'],
            ['cursorBlink', 'Blink terminal cursor'],
            ['scrollbars', 'Show terminal scrollbars'],
          ] as const
        ).map(([k, label]) => (
          <label key={k} className="ap-card-row">
            {label}
            <input
              type="checkbox"
              checked={p[k]}
              onChange={(e) => change({ [k]: e.target.checked })}
            />
          </label>
        ))}
        <div className="ap-card-row">
          <label htmlFor="ks-volume">Chime volume · {p.volume}%</label>
          <input
            id="ks-volume"
            type="range"
            min="0"
            max="100"
            value={p.volume}
            onChange={(e) => change({ volume: +e.target.value })}
          />
          <button
            className="ap-btn ap-btn--sm"
            onClick={() => void playChime()}
          >
            Ready
          </button>
          <button
            className="ap-btn ap-btn--sm"
            onClick={() => void playChime(true)}
          >
            Needs input
          </button>
        </div>
        {(
          [
            ['scrollSpeed', 'Scroll speed', 0.25, 5, 0.25, '×'],
            ['fontSize', 'Terminal text', 10, 24, 1, 'px'],
            ['lineHeight', 'Line height', 1, 1.6, 0.05, '×'],
            ['scrollback', 'Scrollback', 1000, 100000, 1000, ' rows'],
          ] as const
        ).map(([k, label, min, max, step, suffix]) => (
          <label className="ap-card-row" key={k}>
            {label}
            <input
              type="range"
              min={min}
              max={max}
              step={step}
              value={p[k]}
              onChange={(e) => change({ [k]: +e.target.value })}
            />
            <output>
              {p[k]}
              {suffix}
            </output>
          </label>
        ))}
      </div>
    </section>
  );
}
