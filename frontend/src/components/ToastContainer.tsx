import { useEffect, useState } from 'react';
import type { AppNotice } from '../services/appNotifications';
import './ToastContainer.css';

interface ToastContainerProps {
  children: React.ReactNode;
}

const ToastContainer = ({ children }: ToastContainerProps) => {
  const [notice, setNotice] = useState<AppNotice | null>(null);
  useEffect(() => {
    let timer: number | undefined;
    const show = (event: Event) => {
      const next = (event as CustomEvent<AppNotice>).detail;
      clearTimeout(timer);
      setNotice(next);
      timer = window.setTimeout(() => setNotice(null), next.duration ?? 4000);
    };
    window.addEventListener('kanivet:notice', show);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('kanivet:notice', show);
    };
  }, []);
  return (
    <div className="toast-container">
      {children}
      {notice && (
        <div className="app-notice ap-card" role="status" data-type={notice.type}>
          {notice.message}
          <button className="ap-icon-btn" aria-label="Dismiss notification" onClick={() => setNotice(null)}>×</button>
        </div>
      )}
    </div>
  );
};

export default ToastContainer;
