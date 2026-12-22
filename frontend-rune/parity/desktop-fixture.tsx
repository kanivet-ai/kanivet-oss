// Mimic preload timing. spaces/bridge.ts reads electronAPI once at import time.
// The fixture exposes only offline stand-ins and never opens a terminal.
export {};
const nil = async () => {};
const empty = async () => [];
window.electronAPI = {
  herdr: { request: empty, listen: () => () => {}, input: () => {} },
  tray: { updateTabs: nil, updateSSOSessions: nil },
  writeLog: nil,
};
