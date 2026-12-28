; ZeroClip NSIS hooks.
;
; `NSIS_HOOK_*` macros are called by the Tauri NSIS template
; (crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi).
; This file is included at the top of the generated installer.nsi, before the
; pages are declared, so defines made here reach the page macros.

; ---------------------------------------------------------------------------
; 1. Close a running instance before install/uninstall
; ---------------------------------------------------------------------------
!macro NSIS_HOOK_PREINSTALL
  ; Gracefully close any running ZeroClip.exe before installing/updating.
  nsExec::ExecToLog '"$SYSDIR\taskkill.exe" /F /IM ZeroClip.exe /T'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Close running ZeroClip.exe before uninstalling
  nsExec::ExecToLog '"$SYSDIR\taskkill.exe" /F /IM ZeroClip.exe /T'
  ; The NSIS template behind this hook already removes the autostart value
  ; (HKCU\...\Run\${PRODUCTNAME}) when the uninstaller runs outside `/UPDATE`.
!macroend

; ---------------------------------------------------------------------------
; 2. Install folder selection (reported: "Browse does not work / path is ignored")
; ---------------------------------------------------------------------------
; What this file can and cannot change (read from tauri-cli 2.13's
; `installer.nsi` and NSIS MUI2's `Pages/Directory.nsh`):
;
;  * The picker belongs to NSIS's own directory page and cannot be disabled by
;    the app, so "Browse" does open a dialog — `SHBrowseForFolder`, the old tree
;    without an address bar or drive dropdown. On Windows 11 that looks broken
;    and getting to another drive is near impossible.
;  * A path the user types *is* honoured and is written to
;    `${MANUPRODUCTKEY}` by `installer.nsi`, so later updates keep that folder
;    (`RestorePreviousInstallLocation`). Only a folder setup cannot write is
;    rejected, and NSIS's default `DirVerify auto` keeps "Next" disabled there.
;
; So the useful change here is to tell the user they can type the path. This
; file is included before the pages are declared (installer.nsi line 49), which
; is what makes the defines below reach `!insertmacro MUI_PAGE_DIRECTORY`
; (MUI2's defaults are `!ifndef`-guarded, so they do not overwrite them).
!define MUI_DIRECTORYPAGE_TEXT_TOP "ZeroClip will be installed in the folder below.$\r$\nYou can type any folder (for example D:\Apps\ZeroClip) or click Browse.$\r$\nSetup runs without Administrator rights, so folders such as C:\Program Files are not writable."
!define MUI_DIRECTORYPAGE_TEXT_DESTINATION "Destination folder"

; ---------------------------------------------------------------------------
; 3. Uninstall: leave the data alone
; ---------------------------------------------------------------------------
; Nothing is done here on purpose. Two things were wrong in earlier versions:
;
;  * The template already draws a `Delete app data` checkbox on the uninstaller's
;    confirmation page (pages/uninstall-confirm.nsh) and removes
;    `%APPDATA%\<identifier>` and `%LOCALAPPDATA%\<identifier>` when it is ticked
;    (`$DeleteAppDataCheckboxState`, installer.nsi). A second prompt here asked the
;    same question again.
;  * That second prompt had no timeout (`/SD`) and no silent-mode check, so a
;    silent or passive uninstall could block forever waiting for an answer that
;    nobody can give. It also fired during a *manual* upgrade: choosing "uninstall
;    before installing" on the reinstall page runs `uninstall.exe` without
;    `/UPDATE` (reinstall.nsh appends it only when `$UpdateMode = 1`), so the old
;    uninstaller would ask "delete the history?" in the middle of an upgrade.
;  * The registry value below never removed the encryption key: the `keyring`
;    crate stores a **generic credential** in the Windows Credential Manager, not
;    a registry value. For `Entry::new("com.kourosh242.zeroclip", "master_key")`
;    keyring's Windows backend uses the credential *target name*
;    `master_key.com.kourosh242.zeroclip` (keyring-rs `src/windows.rs`: "the
;    concatenated string `username.service`"). That lives in
;    `%APPDATA%\Microsoft\Credentials` (DPAPI-protected), not in
;    `Software\Microsoft\Windows\CurrentVersion\Credentials`.
;
; Deleting the master key from an installer script is also the wrong place for it:
; NSIS cannot decrypt and delete a Credential Manager entry, and a failed guess
; would be misleading. Leaving a stale key behind is harmless (the database it
; protected is gone), while deleting the wrong thing is not. Users who moved the
; app's data aside can remove the entry from Control Panel -> Credential Manager
; -> Windows Credentials (target `master_key.com.kourosh242.zeroclip`).
!macro NSIS_HOOK_POSTUNINSTALL
!macroend
