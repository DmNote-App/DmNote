import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { subscribe } from '@api/modules/shared';

// 백엔드 state/window/file_drop.rs의 FILE_DROP_EVENT
export const FILE_DROP_EVENT = 'main:file-drop';

export type FileDropPayload =
  | { type: 'enter' }
  | { type: 'leave' }
  | { type: 'drop'; paths: string[] };

interface UseSoundFileDropOptions {
  enabled: boolean;
  onDrop: (paths: string[]) => void;
}

// 메인 창에 파일을 끌어놓는 동안 상태와 놓인 경로 전달
export const useSoundFileDrop = ({
  enabled,
  onDrop,
}: UseSoundFileDropOptions) => {
  const [isDragOver, setIsDragOver] = useState(false);
  const onDropRef = useRef(onDrop);
  useLayoutEffect(() => {
    onDropRef.current = onDrop;
  });

  useEffect(() => {
    if (!enabled) return;
    const unsubscribe = subscribe<FileDropPayload>(
      FILE_DROP_EVENT,
      (payload) => {
        if (payload.type === 'enter') {
          setIsDragOver(true);
          return;
        }
        setIsDragOver(false);
        if (payload.type === 'drop') onDropRef.current(payload.paths);
      },
    );
    return () => {
      unsubscribe();
      setIsDragOver(false);
    };
  }, [enabled]);

  return enabled && isDragOver;
};
