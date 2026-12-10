import { createRequire } from 'node:module';
import { describe, expect, it } from 'vitest';

// 릴리즈 본문의 Windows 서명 안내 계약
// 2.1.0까지 Windows 자산은 미서명이라 refresh로 다시 써도 서명 문구가 붙으면 안 된다

interface ReleaseNotesModule {
  buildReleaseNotes: (input: {
    version: string;
    assets: string[];
    contributors: string[];
  }) => string;
  expectedAssets: (version: string) => string[];
}

const require = createRequire(import.meta.url);
const { buildReleaseNotes, expectedAssets } =
  require('../scripts/lib/release-notes.js') as ReleaseNotesModule;

const POLICY_LINK =
  /\[Code signing policy\]\(https:\/\/[^)\s]+\/blob\/main\/CODE_SIGNING_POLICY\.md\)/;

const notesFor = (version: string, assets = expectedAssets(version)) =>
  buildReleaseNotes({ version, assets, contributors: [] });

describe('release notes code signing line', () => {
  it('2.1.0 이하 Windows 릴리즈에는 서명 안내를 붙이지 않는다', () => {
    expect(notesFor('2.1.0')).not.toMatch(POLICY_LINK);
    expect(notesFor('2.0.2')).not.toMatch(POLICY_LINK);
    expect(notesFor('2.1.0')).not.toContain('SignPath');
  });

  it('2.1.0 다음 Windows 릴리즈부터 정책 링크를 붙인다', () => {
    expect(notesFor('2.1.1')).toMatch(POLICY_LINK);
    expect(notesFor('2.2.0')).toMatch(POLICY_LINK);
    expect(notesFor('3.0.0')).toMatch(POLICY_LINK);
  });

  it('Windows 자산이 없는 릴리즈에는 붙이지 않는다', () => {
    expect(notesFor('2.2.0', ['DM.NOTE_2.2.0_universal.dmg'])).not.toMatch(
      POLICY_LINK,
    );
  });

  it('서명 안내는 기여자 섹션보다 앞의 안내 목록에 둔다', () => {
    const notes = buildReleaseNotes({
      version: '2.2.0',
      assets: expectedAssets('2.2.0'),
      contributors: ['@someone 님이 제보해주셨습니다. 🎉'],
    });
    const policyAt = notes.search(POLICY_LINK);
    expect(policyAt).toBeGreaterThan(notes.indexOf('## 다운로드'));
    expect(policyAt).toBeLessThan(notes.indexOf('## 기여자'));
  });
});
