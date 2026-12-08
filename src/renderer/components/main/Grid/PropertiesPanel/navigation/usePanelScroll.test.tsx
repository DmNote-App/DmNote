// @vitest-environment jsdom
import React, { act, useEffect, useState } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { TABS, type TabType } from '../types';
import { usePanelScroll } from './usePanelScroll';

const { destroyMock } = vi.hoisted(() => ({
  destroyMock: vi.fn(),
}));

vi.mock('lenis', () => ({
  default: class {
    raf = vi.fn();
    resize = vi.fn();
    scrollTo = vi.fn();
    destroy = destroyMock;
  },
}));

const PanelHarness = ({
  mode,
  tabs,
}: {
  mode: 'single' | 'batch';
  tabs: TabType[];
}) => {
  const { batchScrollRefFor, singleScrollRefFor } = usePanelScroll();
  const [tick, setTick] = useState(0);
  const scrollRefFor =
    mode === 'single' ? singleScrollRefFor : batchScrollRefFor;

  return (
    <div>
      <button type="button" onClick={() => setTick((n) => n + 1)}>
        {tick}
      </button>
      {tabs.map((tab) => (
        <div key={tab} ref={scrollRefFor(tab)}>
          {tab}-{tick}
        </div>
      ))}
    </div>
  );
};

describe('usePanelScroll', () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    destroyMock.mockClear();
    vi.stubGlobal(
      'requestAnimationFrame',
      vi.fn(() => 1),
    );
    vi.stubGlobal('cancelAnimationFrame', vi.fn());
    host = document.createElement('div');
    document.body.appendChild(host);
    root = createRoot(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
    vi.unstubAllGlobals();
  });

  it('같은 탭에 대해 호출마다 동일한 ref 콜백 참조를 반환한다', () => {
    const captured: Array<(node: HTMLDivElement | null) => void> = [];

    const Probe = () => {
      const { batchScrollRefFor, singleScrollRefFor } = usePanelScroll();
      const firstSingle = singleScrollRefFor(TABS.STYLE);
      const secondSingle = singleScrollRefFor(TABS.STYLE);
      const firstBatch = batchScrollRefFor(TABS.NOTE);
      const secondBatch = batchScrollRefFor(TABS.NOTE);
      useEffect(() => {
        captured.push(firstSingle, secondSingle, firstBatch, secondBatch);
      }, [firstSingle, secondSingle, firstBatch, secondBatch]);
      return null;
    };

    act(() => {
      root.render(<Probe />);
    });

    expect(captured).toHaveLength(4);
    expect(captured[0]).toBe(captured[1]);
    expect(captured[2]).toBe(captured[3]);
  });

  it('단일·일괄 패널 리렌더 시 기존 Lenis ref를 해제하지 않는다', () => {
    act(() => {
      root.render(
        <PanelHarness
          mode="batch"
          tabs={[TABS.STYLE, TABS.NOTE, TABS.COUNTER]}
        />,
      );
    });

    destroyMock.mockClear();

    const button = host.querySelector('button')!;
    act(() => {
      button.click();
    });

    expect(button.textContent).toBe('1');
    expect(destroyMock).not.toHaveBeenCalled();
  });
});
