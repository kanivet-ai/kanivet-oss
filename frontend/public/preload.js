const { contextBridge, ipcRenderer, webUtils } = require('electron');

contextBridge.exposeInMainWorld('electronAPI', {
  herdr: {
    filePath: (file) => webUtils?.getPathForFile(file) || file.path || '',
    request: (action, params) => ipcRenderer.invoke('herdr:request', action, params),
    input: (id, action, value) => ipcRenderer.send('herdr:input', id, action, value),
    listen: (callback, viewer) => {
      // Filter before contextBridge copies the payload into the page.
      const listener = (_, id, event, data) => {
        if (viewer === undefined || viewer === id) callback(id, event, data);
      };
      ipcRenderer.on('herdr:stream', listener);
      return () => ipcRenderer.removeListener('herdr:stream', listener);
    },
  },
  writeLog: (message) => ipcRenderer.invoke('write-log', message),
  ai: {
    pickFolder: () => ipcRenderer.invoke('dialog:pickFolder'),
    openEditorUrl: (url) => ipcRenderer.invoke('shell:openEditorUrl', url),
  },
  backend: {
    getPort: () => ipcRenderer.invoke('backend:getPort'),
    onPortChanged: (callback) => {
      const listener = (_, port) => callback(port);
      ipcRenderer.on('backend:port-changed', listener);
      return () => ipcRenderer.removeListener('backend:port-changed', listener);
    },
  },
  onClearCache: (callback) => {
    ipcRenderer.on('clear-cache', callback);
    return () => ipcRenderer.removeListener('clear-cache', callback);
  },
  security: {
    getSessionSecret: () => ipcRenderer.invoke('security:getSessionSecret'),
  },

  updater: {
    getAppVersion: () => ipcRenderer.invoke('updater:getAppVersion'),
    checkForUpdates: () => ipcRenderer.invoke('updater:checkForUpdates'),
    downloadUpdate: () => ipcRenderer.invoke('updater:downloadUpdate'),
    installUpdate: () => ipcRenderer.invoke('updater:installUpdate'),
    getDownloadProgress: () => ipcRenderer.invoke('updater:getDownloadProgress'),
    onUpdateAvailable: (callback) => ipcRenderer.on('updater:update-available', (_, info) => callback(info)),
    onUpdateDownloaded: (callback) => ipcRenderer.on('updater:update-downloaded', (_, info) => callback(info)),
    onDownloadProgress: (callback) => ipcRenderer.on('updater:download-progress', (_, progress) => callback(progress)),
    onError: (callback) => ipcRenderer.on('updater:error', (_, error) => callback(error)),
    onMenuCheckForUpdates: (callback) => {
      ipcRenderer.on('menu:check-for-updates', callback);
      return () => ipcRenderer.removeListener('menu:check-for-updates', callback);
    },
    removeAllListeners: () => {
      ipcRenderer.removeAllListeners('updater:update-available');
      ipcRenderer.removeAllListeners('updater:update-downloaded');
      ipcRenderer.removeAllListeners('updater:download-progress');
      ipcRenderer.removeAllListeners('updater:error');
      ipcRenderer.removeAllListeners('menu:check-for-updates');
    },
  },
  tray: {
    updateTabs: (tabs) => ipcRenderer.invoke('tray:updateTabs', tabs),
    updateSSOSessions: (sessions) => ipcRenderer.invoke('tray:updateSSOSessions', sessions),
    onSwitchTab: (callback) => {
      const listener = (_, tabId) => callback(tabId);
      ipcRenderer.on('tray:switchTab', listener);
      return () => ipcRenderer.removeListener('tray:switchTab', listener);
    },
    onOpenSettings: (callback) => {
      ipcRenderer.on('tray:openSettings', callback);
      return () => ipcRenderer.removeListener('tray:openSettings', callback);
    },

    onSignInSSO: (callback) => {
      const listener = (_, startUrl) => callback(startUrl);
      ipcRenderer.on('tray:signInSSO', listener);
      return () => ipcRenderer.removeListener('tray:signInSSO', listener);
    },
    onOpenCloudAccounts: (callback) => {
      ipcRenderer.on('tray:openCloudAccounts', callback);
      return () => ipcRenderer.removeListener('tray:openCloudAccounts', callback);
    },
  },
});
