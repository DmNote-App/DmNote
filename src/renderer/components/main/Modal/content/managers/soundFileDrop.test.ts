import { describe, expect, it } from 'vitest';
import { pickDroppedSoundPath } from './soundFileDrop';

describe('pickDroppedSoundPath', () => {
  it('지원 확장자 중 첫 파일을 고른다 (대소문자 무시)', () => {
    expect(
      pickDroppedSoundPath([
        'C:\\a\\notes.txt',
        'C:\\a\\Click.MP3',
        '/b/x.wav',
      ]),
    ).toBe('C:\\a\\Click.MP3');
  });

  it('지원 파일이 없으면 null', () => {
    expect(pickDroppedSoundPath([])).toBeNull();
    expect(pickDroppedSoundPath(['/a/readme', '/a/image.png'])).toBeNull();
  });

  it('폴더 이름의 점은 확장자로 보지 않는다', () => {
    expect(pickDroppedSoundPath(['/a/sounds.wav/file'])).toBeNull();
    expect(pickDroppedSoundPath(['C:\\v1.mp3\\aiff'])).toBeNull();
  });
});
