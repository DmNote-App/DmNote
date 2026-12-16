import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { Op } from '@src/types/generated/elementDocument';

const mocks = vi.hoisted(() => ({
  scene: undefined as unknown,
  edit: vi.fn((_ops: Op[]) =>
    Promise.resolve({
      status: 'committed' as const,
      revision: 2,
      changes: { scenes: {} },
    }),
  ),
}));

vi.mock('@src/renderer/editor/document/elementDocumentRuntime', () => ({
  getElementDocumentStore: () => ({
    edit: mocks.edit,
    getScene: () => mocks.scene,
    // 거절된 넣기는 화면에서 빠진다
    getElement: () => undefined,
  }),
}));

import {
  groupDocumentElements,
  insertDocumentElement,
  insertLegacyShapedElement,
  moveDocumentElementTo,
  removeDocumentElements,
  stepDocumentElements,
} from './documentEditActions';
import { useDocumentSelectionStore } from '@stores/grid/useDocumentSelectionStore';

describe('트리 문서 편집 동작', () => {
  beforeEach(() => {
    mocks.edit.mockClear();
    mocks.scene = undefined;
  });

  it('지운 요소는 트리 선택에서 빠진다 - 다음 편집에 없는 id가 실리지 않게', async () => {
    useDocumentSelectionStore.getState().setSelection('4key', ['a', 'b']);
    await removeDocumentElements('4key', ['a']);
    expect(useDocumentSelectionStore.getState().selectedIds).toEqual(['b']);
    await removeDocumentElements('4key', ['b']);
    expect(useDocumentSelectionStore.getState().selectedIds).toEqual([]);
  });

  it('옛 위치 모양의 새 요소는 넣기와 같은 커밋에 값·공통 정보·키 슬롯을 싣는다', async () => {
    const id = await insertLegacyShapedElement(
      '4key',
      'key',
      {
        id: 'k-new',
        dx: 7.4,
        dy: 8.6,
        width: 60,
        height: 50,
        rotation: 0,
        hidden: false,
        layerName: '새 키',
        zIndex: 3,
      },
      'KeyA',
    );
    expect(id).toBe('k-new');
    const ops = mocks.edit.mock.calls[0][0];
    expect(ops[0]).toMatchObject({
      op: 'insert',
      parent: null,
      index: null,
      node: { id: 'k-new', kind: 'key', frame: { x: 7, y: 9, width: 60 } },
    });
    expect(ops).toContainEqual(
      expect.objectContaining({ op: 'setCommon', id: 'k-new', name: '새 키' }),
    );
    expect(ops.at(-1)).toEqual({
      op: 'setInput',
      scene: '4key',
      id: 'k-new',
      input: { type: 'key', slot: 'KeyA' },
    });
  });

  it('새 요소는 응답을 기다리지 않고 고른다, 붙지 못하면 선택에서 뺀다', async () => {
    useDocumentSelectionStore.getState().clear();
    let release!: (result: unknown) => void;
    mocks.edit.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          release = resolve as typeof release;
        }) as never,
    );
    const inserted = insertDocumentElement('4key', 'cursorTracker', {
      x: 0,
      y: 0,
    });
    const [id] = useDocumentSelectionStore.getState().selectedIds;
    expect(id).toEqual(expect.any(String));
    expect(mocks.edit.mock.calls[0][0][0]).toMatchObject({ node: { id } });
    release({ status: 'rejected', code: 'VIOLATION' });
    await expect(inserted).resolves.toBeNull();
    expect(useDocumentSelectionStore.getState().selectedIds).toEqual([]);
  });

  it('새 요소는 정의의 기본값을 채워 보내 응답 전에도 제대로 그린다', async () => {
    const id = await insertDocumentElement('4key', 'cursorTracker', {
      x: 10.4,
      y: 20.6,
    });
    expect(id).toEqual(expect.any(String));
    const [op] = mocks.edit.mock.calls[0][0];
    expect(op).toMatchObject({
      op: 'insert',
      node: {
        id,
        kind: 'cursorTracker',
        frame: { x: 10, y: 21, width: 120, height: 120, rotation: 0 },
        values: {
          mode: 'position',
          sensitivity: 1,
          returnMs: 150,
          monitor: null,
          dotColor: '#FFFFFF',
        },
      },
    });
  });

  it('하나만 골랐거나 이미 한 그룹 전체면 묶지 않는다', async () => {
    const tracker = (id: string) => ({
      type: 'element',
      id,
      kind: 'cursorTracker',
      frame: { x: 0, y: 0, width: 1, height: 1, rotation: 0 },
    });
    mocks.scene = {
      nodes: [
        tracker('a'),
        {
          type: 'group',
          id: 'G',
          name: 'G',
          children: [tracker('b'), tracker('c')],
        },
      ],
    };
    await groupDocumentElements('4key', ['a'], 'Group');
    await groupDocumentElements('4key', ['b', 'c'], 'Group');
    expect(mocks.edit).not.toHaveBeenCalled();
    await groupDocumentElements('4key', ['a', 'b', 'c'], 'Group');
    expect(mocks.edit.mock.calls[0][0][0]).toMatchObject({
      op: 'group',
      ids: ['a', 'G'],
    });
  });

  it('맨 앞·뒤로는 그룹 소속을 지킨 채 부모 안에서 옮긴다', async () => {
    const tracker = (id: string) => ({
      type: 'element',
      id,
      kind: 'cursorTracker',
      frame: { x: 0, y: 0, width: 1, height: 1, rotation: 0 },
    });
    mocks.scene = {
      nodes: [
        tracker('a'),
        {
          type: 'group',
          id: 'G',
          name: 'G',
          children: [tracker('b'), tracker('c')],
        },
      ],
    };
    await moveDocumentElementTo('4key', ['b', 'a'], 'front');
    expect(mocks.edit.mock.calls[0][0]).toEqual([
      { op: 'move', scene: '4key', ids: ['a'], parent: null, index: null },
      { op: 'move', scene: '4key', ids: ['b'], parent: 'G', index: null },
    ]);
  });

  it('한 칸 앞·뒤로는 부모 안에서 바로 위·아래 형제를 넘는다 (함께 고른 것끼리는 넘지 않는다)', async () => {
    const tracker = (id: string) => ({
      type: 'element',
      id,
      kind: 'cursorTracker',
      frame: { x: 0, y: 0, width: 1, height: 1, rotation: 0 },
    });
    mocks.scene = {
      nodes: ['a', 'b', 'c', 'd'].map(tracker),
    };
    await stepDocumentElements('4key', ['a', 'c'], 'forward');
    // 위에서부터: c는 d 위로(끝), a는 b 위로(원래 c 자리 앞)
    expect(mocks.edit.mock.calls[0][0]).toEqual([
      { op: 'move', scene: '4key', ids: ['c'], parent: null, index: null },
      { op: 'move', scene: '4key', ids: ['a'], parent: null, index: 2 },
    ]);
    mocks.edit.mockClear();
    await stepDocumentElements('4key', ['b', 'c'], 'backward');
    // 아래에서부터: b는 a 아래로, c는 a 다음(원래 b 자리)으로 - b를 넘지 않는다
    expect(mocks.edit.mock.calls[0][0]).toEqual([
      { op: 'move', scene: '4key', ids: ['b'], parent: null, index: 0 },
      { op: 'move', scene: '4key', ids: ['c'], parent: null, index: 1 },
    ]);
    mocks.edit.mockClear();
    // 이미 맨 위면 아무것도 보내지 않는다
    await stepDocumentElements('4key', ['d'], 'forward');
    expect(mocks.edit).not.toHaveBeenCalled();
  });

  it('키·플러그인 요소의 한 칸은 겹치는 키·플러그인 요소 바로 위·아래로 간다 (예전 동작) - 없으면 한 칸', async () => {
    const box = (
      id: string,
      kind: string,
      x: number,
    ): Record<string, unknown> => ({
      type: 'element',
      id,
      kind,
      frame: { x, y: 0, width: 10, height: 10, rotation: 0 },
    });
    mocks.scene = {
      nodes: [
        box('k1', 'key', 0),
        box('far', 'key', 500),
        box('t', 'cursorTracker', 0),
        box('k2', 'key', 5),
        box('p', 'plugin:demo', 5),
      ],
    };
    // k1과 겹치는 위쪽 키·플러그인 중 가장 가까운 k2 바로 위로 (트래커는 후보가 아니다)
    await stepDocumentElements('4key', ['k1'], 'forward');
    expect(mocks.edit.mock.calls[0][0]).toEqual([
      { op: 'move', scene: '4key', ids: ['k1'], parent: null, index: 4 },
    ]);
    mocks.edit.mockClear();
    // 플러그인 요소도 같은 규칙 - 뒤로는 겹치는 k2 바로 아래로
    await stepDocumentElements('4key', ['p'], 'backward');
    expect(mocks.edit.mock.calls[0][0]).toEqual([
      { op: 'move', scene: '4key', ids: ['p'], parent: null, index: 3 },
    ]);
    mocks.edit.mockClear();
    // 겹치는 요소가 없으면 한 칸
    await stepDocumentElements('4key', ['far'], 'forward');
    expect(mocks.edit.mock.calls[0][0]).toEqual([
      { op: 'move', scene: '4key', ids: ['far'], parent: null, index: 3 },
    ]);
  });
});
