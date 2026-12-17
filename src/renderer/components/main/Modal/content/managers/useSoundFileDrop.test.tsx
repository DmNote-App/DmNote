// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { FileDropPayload } from './useSoundFileDrop';

const events = vi.hoisted(() => ({
  listener: null as null | ((payload: FileDropPayload) => void),
  unsubscribe: vi.fn(),
  subscribedEvent: '' as string,
}));

vi.mock('@api/modules/shared', () => ({
  subscribe: (event: string, listener: (payload: FileDropPayload) => void) => {
    events.subscribedEvent = event;
    events.listener = listener;
    return () => {
      events.listener = null;
      events.unsubscribe();
    };
  },
}));

import { useSoundFileDrop, FILE_DROP_EVENT } from './useSoundFileDrop';

globalThis.IS_REACT_ACT_ENVIRONMENT = true;

describe('useSoundFileDrop', () => {
  let container: HTMLDivElement;
  let root: Root;
  const readDragOver = () =>
    container
      .querySelector('[data-drag-over]')
      ?.getAttribute('data-drag-over') === 'true';
  const onDrop = vi.fn();

  const Probe = ({ enabled }: { enabled: boolean }) => {
    const dragOver = useSoundFileDrop({ enabled, onDrop });
    return <div data-drag-over={String(dragOver)} />;
  };

  const render = (enabled: boolean) =>
    act(() => root.render(<Probe enabled={enabled} />));

  beforeEach(() => {
    vi.clearAllMocks();
    events.listener = null;
    container = document.createElement('div');
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
  });

  it('enter/leave로 끌기 상태를 켜고 끄며 drop은 경로를 넘긴다', () => {
    render(true);
    expect(events.subscribedEvent).toBe(FILE_DROP_EVENT);

    act(() => events.listener?.({ type: 'enter' }));
    expect(readDragOver()).toBe(true);
    act(() => events.listener?.({ type: 'leave' }));
    expect(readDragOver()).toBe(false);

    act(() => events.listener?.({ type: 'enter' }));
    act(() => events.listener?.({ type: 'drop', paths: ['/a/click.mp3'] }));
    expect(readDragOver()).toBe(false);
    expect(onDrop).toHaveBeenCalledWith(['/a/click.mp3']);
  });

  it('꺼지면 구독을 풀고 끌기 상태를 내린다', () => {
    render(true);
    act(() => events.listener?.({ type: 'enter' }));
    expect(readDragOver()).toBe(true);

    render(false);
    expect(events.unsubscribe).toHaveBeenCalledTimes(1);
    expect(events.listener).toBeNull();
    expect(readDragOver()).toBe(false);
  });
});
