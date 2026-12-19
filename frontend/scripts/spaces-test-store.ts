const state = {
  activeTabs: [],
  currentTab: null,
  getCurrentTabState: () => null,
};
export const useStore = (selector: any) => selector(state);
