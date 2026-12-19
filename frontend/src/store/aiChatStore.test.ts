import { describe, it, expect, vi } from 'vitest';
import { useAIChatStore } from './aiChatStore';
import { aiChatApi } from '../services/api/aiChat';
vi.mock('../services/api/aiChat', () => ({ aiChatApi: { create: vi.fn() } }));
const state = useAIChatStore.getState;
const seed = {
  cluster: 'sbx',
  source: 'issues',
  text: 'Diagnose pod',
  chips: [{ cluster: 'sbx', type: 'text' as const, label: 'symptom', text: 'waiting' }],
};
describe('AI request boundaries', () => {
  it('defaults the panel and palette to drafts and does not send a fix', () => {
    state().open(seed);
    expect(state().draftText).toBe(seed.text);
    state().openSheet(seed);
    expect(state().sheetOpen).toBe(false);
    state().open({ ...seed, intent: 'fix' });
    expect(state().pendingFix?.cluster).toBe('sbx');
    expect(aiChatApi.create).not.toHaveBeenCalled();
  });
  it('rejects mixed scope before calling the backend', async () => {
    state().open({ ...seed, chips: [{ ...seed.chips[0], cluster: 'other' }] });
    await state().send(seed.text);
    expect(aiChatApi.create).not.toHaveBeenCalled();
    expect(state().error).toMatch(/different clusters/);
  });
  it('retains user edits and selected evidence when creation fails', async () => {
    vi.mocked(aiChatApi.create).mockRejectedValueOnce(new Error('Unavailable'));
    state().open(seed);
    state().setDraft('Edited');
    await state().send('Edited');
    expect(state().error).toBe('Unavailable');
    expect(state().draftText).toBe('Edited');
    expect(state().draftChips).toEqual(seed.chips);
  });
});

it('sends an overview question immediately and keeps it available on failure', async () => {
  const create = vi.mocked(aiChatApi.create);
  create.mockClear().mockRejectedValueOnce(new Error('Offline'));
  const chips = [{ type: 'cluster' as const, cluster: 'sbx', label: 'sbx' }];
  state().open({ ...seed, source: 'cluster-overview', chips, autoSend: true });
  expect(create).toHaveBeenCalledTimes(1);
  expect(create).toHaveBeenCalledWith(expect.objectContaining({
    mode: 'ask', cluster: 'sbx', text: seed.text, context: chips,
  }));
  await vi.waitFor(() => expect(state().error).toBe('Offline'));
  expect(state().draftText).toBe(seed.text);
  expect(state().draftChips).toEqual(chips);
});
