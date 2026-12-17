import {
  pickSoundSource,
  readDroppedSoundSource,
  type SoundPickSourceResult,
} from '@api/modules/resources/resourceApi';
import { base64ToArrayBuffer } from './soundTrimModel';

const toSoundFile = (result: SoundPickSourceResult): File | null => {
  if (!result.success || !result.audioBase64) return null;
  return new File(
    [base64ToArrayBuffer(result.audioBase64)],
    result.fileName || 'sound',
  );
};

// 네이티브 대화상자로 원본 오디오 선택 - 취소 시 null
export const pickSoundSourceFile = async (): Promise<File | null> =>
  toSoundFile(await pickSoundSource());

// 메인 창에 끌어놓은 오디오 파일 읽기
export const readDroppedSoundFile = async (
  path: string,
): Promise<File | null> => toSoundFile(await readDroppedSoundSource(path));
