import { useCallback } from 'react';
import { useLenis } from '@hooks/useLenis';
import { TABS, TabType } from '../types';

interface UsePanelScrollReturn {
  // 탭별 keepalive 뷰포트에 Lenis 스무스 스크롤 연결
  batchScrollRefFor: (tab: TabType) => (node: HTMLDivElement | null) => void;
  singleScrollRefFor: (tab: TabType) => (node: HTMLDivElement | null) => void;
}

const noopScrollRef = () => {};

export function usePanelScroll(): UsePanelScrollReturn {
  // 탭별 6개 인스턴스 (batch 3 + single 3) — 뷰포트가 keepalive라 각자 유지
  const { scrollContainerRef: batchLenisStyleRef } = useLenis();
  const { scrollContainerRef: batchLenisNoteRef } = useLenis();
  const { scrollContainerRef: batchLenisCounterRef } = useLenis();
  const { scrollContainerRef: singleLenisStyleRef } = useLenis();
  const { scrollContainerRef: singleLenisNoteRef } = useLenis();
  const { scrollContainerRef: singleLenisCounterRef } = useLenis();

  // useLenis의 안정 callback ref를 그대로 반환해 매 렌더 ref detach/reattach 루프 방지
  const batchScrollRefFor = useCallback(
    (tab: TabType) => {
      if (tab === TABS.STYLE) return batchLenisStyleRef;
      if (tab === TABS.NOTE) return batchLenisNoteRef;
      if (tab === TABS.COUNTER) return batchLenisCounterRef;
      return noopScrollRef;
    },
    [batchLenisStyleRef, batchLenisNoteRef, batchLenisCounterRef],
  );

  const singleScrollRefFor = useCallback(
    (tab: TabType) => {
      if (tab === TABS.STYLE) return singleLenisStyleRef;
      if (tab === TABS.NOTE) return singleLenisNoteRef;
      if (tab === TABS.COUNTER) return singleLenisCounterRef;
      return noopScrollRef;
    },
    [singleLenisStyleRef, singleLenisNoteRef, singleLenisCounterRef],
  );

  return { batchScrollRefFor, singleScrollRefFor };
}
