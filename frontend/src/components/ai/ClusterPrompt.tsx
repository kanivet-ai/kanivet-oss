import { useEffect, useRef, useState } from 'react';
import { ArrowRightIcon } from '@radix-ui/react-icons';
import { useAIChatStore } from '../../store/aiChatStore';
import { SparkleIcon } from './AIIcons';
import { askAI, clusterChip } from './aiContext';

const suggestions = [
  ['Triage issues', 'Which cluster issues should I investigate first, and why?'],
  ['Check CIS scores', 'How is this cluster scoring against the CIS benchmarks? Which checks are failing?'],
  ['Review changes', 'What changed in this cluster over the last 24 hours?'],
];

// Two interwoven ribbons. Only their transforms animate, outside React.
const ribbons = (
  <div className="cluster-prompt-art" aria-hidden="true">
    {[0, 1].map((layer) => (
      <svg key={layer} viewBox="0 0 640 100" preserveAspectRatio="none" fill="none" stroke="currentColor">
        {Array.from({ length: 19 }, (_, i) => (
          <path
            key={i}
            strokeWidth=".8"
            opacity={0.28 + i * 0.025}
            d={`M0 65 C110 ${10 + i * 4} 160 ${110 - i * 3} 270 ${50 - i}
                S410 ${8 + i * 6} 490 ${49 + i} S590 ${95 - i * 6} 660 28`}
          />
        ))}
      </svg>
    ))}
  </div>
);

export default function ClusterPrompt({ cluster }: { cluster: string }) {
  const [question, setQuestion] = useState('');
  const input = useRef<HTMLInputElement>(null);
  const form = useRef<HTMLFormElement>(null);
  const busy = useAIChatStore((state) => state.busy);
  const text = question.trim();
  const chip = clusterChip(cluster);

  useEffect(() => {
    const element = form.current;
    if (!element) return;
    const observer = new IntersectionObserver(([entry]) => {
      element.classList.toggle('in-view', entry.isIntersecting);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  return (
    <form
      ref={form}
      className="cluster-prompt"
      aria-label="Ask AI about this cluster"
      onSubmit={(event) => {
        event.preventDefault();
        if (!text || useAIChatStore.getState().busy) return;
        askAI({
          source: 'cluster-overview',
          cluster,
          text,
          chips: [chip],
          intent: 'ask',
          surface: 'panel',
          autoSend: true,
        });
        setQuestion('');
      }}
    >
      {ribbons}
      <h3><span><SparkleIcon size={22} /></span>Ask AI</h3>
      <div className="cluster-prompt-field">
        <input
          ref={input}
          aria-label={`Question about ${chip.label}`}
          placeholder="What would you like to know about this cluster?"
          autoComplete="off"
          value={question}
          onChange={(event) => setQuestion(event.target.value)}
        />
        <button
          type="submit"
          className="ap-btn ap-btn--primary"
          disabled={!text || busy}
          title="Send question (Enter)"
        >
          Send <ArrowRightIcon />
        </button>
      </div>
      <div className="cluster-prompt-suggestions">
        {suggestions.map(([label, prompt]) => (
          <button type="button" key={label} onClick={() => {
            setQuestion(prompt);
            input.current?.focus();
          }}>
            {label}
          </button>
        ))}
      </div>

    </form>
  );
}
