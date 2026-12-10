# Code signing policy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

## Scope

DM NOTE uses Authenticode signing for the Windows application executable built by the official [`DmNote-App/DmNote`](https://github.com/DmNote-App/DmNote) repository. This policy covers Windows releases only.

Each Windows release distributes the same signed executable in two forms:

- `DM.NOTE.exe`, used by the in-app Windows updater
- `dm-note.exe` inside `DM.NOTE.v.<version>.zip`, used for portable installations

The two files differ only by filename and have identical contents. The portable ZIP also contains CSS and plugin examples and the third-party notice for the current build. These additional text assets are not signed.

Windows assets of DM NOTE 2.1.0 and earlier were published before the production certificate was issued and are not signed.

## Build and approval process

1. A release starts when a version commit is pushed to the default branch, or to a `release/X.Y.x` branch for a patch of an earlier version. GitHub Actions builds the executable from that commit on a GitHub-hosted Windows runner.
2. The unsigned executable is uploaded as a GitHub Actions artifact and submitted through the SignPath GitHub integration, which verifies that it was built by this repository's workflow.
3. SignPath requires the product name `DM NOTE` and the release version in the executable metadata, as defined in the [artifact configuration](.signpath/artifact-configurations/windows-exe.xml).
4. An approver manually reviews and approves every release signing request in SignPath before it is signed.
5. The workflow verifies the Authenticode signature and timestamp, then attaches the signed executable in both forms to a draft GitHub Release. If signing or verification fails, no Windows assets are uploaded.
6. A maintainer publishes the draft after the Windows and macOS assets are attached.

A self-signed test certificate is used only to validate changes to the build pipeline. Test-signed files stay in short-lived workflow artifacts and are never published.

## Team roles

- Committers and reviewers: [DM NOTE organization members](https://github.com/orgs/DmNote-App/people)
- Approvers: [@eun-yeon](https://github.com/eun-yeon)

Changes from contributors outside the organization are reviewed by an organization member before they are merged. Team members with repository or signing access are required to use multi-factor authentication for GitHub and SignPath.

## Privacy policy and network communication

DM NOTE does not include analytics or telemetry and does not send personal information to DM NOTE-operated servers.

The application may make the following network connections:

- It requests public release metadata from the GitHub API to check for updates.
- When the user starts an automatic update, it downloads release assets from GitHub Releases.
- Some optional built-in fonts are downloaded from the jsDelivr CDN. The default font is bundled with the application.
- User-configured CSS, fonts, or plugins may request resources from URLs selected by the user.
- The V-Archive example plugin in the portable ZIP sends the nickname entered by the user to `v-archive.net` after the user adds and configures it ([V-Archive privacy notice](https://v-archive.net/info/manual/privacy)).
- OBS mode starts a local or LAN WebSocket bridge only when the user enables it.

These services handle requests under their own privacy policies, including the [GitHub General Privacy Statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement) and the [jsDelivr privacy policy](https://www.jsdelivr.com/terms/privacy-policy-jsdelivr-net).

## Verification

On Windows, the Authenticode signature can be inspected with PowerShell:

```powershell
Get-AuthenticodeSignature -LiteralPath .\DM.NOTE.exe | Format-List
```

Windows releases after 2.1.0 report a `Valid` status with SignPath Foundation as the signer.
