DM NOTE startup diagnostics (GitHub issue #270)
================================================

This package is a temporary diagnostic build. It is not a release.
It was built by GitHub Actions from the public DmNote repository.

1. Extract ALL files in this zip into one folder (do not run from inside the zip).
2. (Recommended) Copy the DM NOTE exe you used before into the same folder and
   rename it to "DM.NOTE-original.exe" (any name except dm-note.exe works).
3. Close DM NOTE if it is running.
4. Double-click "dmnote-diag.exe". A console window opens.
5. If a UAC (administrator) prompt appears, click "Yes". If nothing appears, just wait.
   If a DM NOTE window opens during the test, leave it; the tool closes it.
6. Wait until the console says "DONE" (usually 2-5 minutes, at most about 10 minutes).
   If the console asks you to quit DM NOTE, quit it from the tray icon and press Enter.
   If nothing changes for more than 10 minutes, close the console window.
7. Attach "diag-log.txt" (in the same folder) to the GitHub issue.
   A partial log is still useful.

The log contains system information (Windows version, UAC/WebView2 settings,
security software names, folder paths). Please review it before uploading.

------------------------------------------------

DM NOTE 启动诊断（GitHub issue #270）
================================================

此压缩包是临时诊断版本，不是正式发布版本。
它由 GitHub Actions 从公开的 DmNote 仓库构建。

1. 将压缩包中的所有文件解压到同一个文件夹（请勿在压缩包内直接运行）。
2. （建议）将您之前使用的 DM NOTE exe 复制到同一文件夹，
   并重命名为 "DM.NOTE-original.exe"（除 dm-note.exe 以外的任何名称均可）。
3. 如果 DM NOTE 正在运行，请先关闭。
4. 双击 "dmnote-diag.exe"，会打开一个控制台窗口。
5. 如果出现 UAC（管理员权限）提示，请点击"是"。如果没有任何提示，请耐心等待。
   测试过程中如果打开了 DM NOTE 窗口，无需关闭，工具会自动关闭它。
6. 等待控制台显示 "DONE"（通常 2-5 分钟，最长约 10 分钟）。
   如果控制台提示退出 DM NOTE，请通过托盘图标退出后按回车键。
   如果超过 10 分钟没有任何变化，请直接关闭控制台窗口。
7. 将同一文件夹中的 "diag-log.txt" 上传到 GitHub issue。
   即使日志不完整也很有帮助。

日志包含系统信息（Windows 版本、UAC/WebView2 设置、安全软件名称、文件夹路径）。
上传前请先查看内容。
