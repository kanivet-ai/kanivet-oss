import { create } from 'zustand';

export const useStore = create((set) => ({
  activeTabs: [{ id: 'alpha' }, { id: 'beta' }],
  currentTab: 'alpha',
  setCurrentTab: (currentTab: string) => set({ currentTab }),
  clusterAliases: {},
  clusterProviders: {},
  clusterErrors: {},
  getCurrentTabState: () => null,
}));
