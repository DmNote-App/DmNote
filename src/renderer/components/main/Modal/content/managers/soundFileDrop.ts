// 백엔드 SUPPORTED_SOUND_EXTENSIONS와 같은 목록
const SUPPORTED_SOUND_EXTENSIONS = new Set([
  'wav',
  'mp3',
  'ogg',
  'flac',
  'm4a',
  'aac',
  'aif',
  'aiff',
]);

const extensionOf = (path: string): string | null => {
  const name = path.split(/[\\/]/).pop() ?? '';
  const dot = name.lastIndexOf('.');
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : null;
};

// 끌어놓은 파일 중 트림 시트가 받을 첫 오디오 파일
export const pickDroppedSoundPath = (paths: string[]): string | null =>
  paths.find((path) => {
    const extension = extensionOf(path);
    return extension !== null && SUPPORTED_SOUND_EXTENSIONS.has(extension);
  }) ?? null;
