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
  nsExec::ExecToLog 'taskkill /F /IM ZeroClip.exe /T'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Close running ZeroClip.exe before uninstalling
  nsExec::ExecToLog 'taskkill /F /IM ZeroClip.exe /T'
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
; 3. Uninstall: optional data removal (unchanged behaviour, kept for /UPDATE)
; ---------------------------------------------------------------------------
!macro NSIS_HOOK_POSTUNINSTALL
  ; `$UpdateMode` is declared by the Tauri NSIS template (tauri-cli >= 2.x) and set
  ; by the updater's `/UPDATE` flag. Never make the updater wait for an answer:
  ; in update mode the template keeps `%APPDATA%\com.kourosh242.zeroclip` and the
  ; Credential Manager key, so history and the encryption key survive the update.
  StrCmp $UpdateMode "1" un_skip_data_delete

  MessageBox MB_YESNO|MB_ICONQUESTION "Do you want to permanently delete your encrypted ZeroClip clipboard history and settings?$\r$\nآیا می‌خواهید تاریخچه رمزنگاری‌شده کلیپ‌بورد و تنظیمات ZeroClip را برای همیشه پاک کنید؟" IDNO un_skip_data_delete
    RMDir /r "$APPDATA\com.kourosh242.zeroclip"
    RMDir /r "$LOCALAPPDATA\com.kourosh242.zeroclip"
    ; Master key: the Windows Credential Manager entry is written by the `keyring`
    ; crate for service "com.kourosh242.zeroclip", user "master_key". The exact
    ; on-disk blob name/target below is NOT verified by the app's tests; if a
    ; future keyring version renames it, the entry stays and must be removed
    ; manually (Settings -> Credentials / "Windows Credentials").
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Credentials\com.kourosh242.zeroclip" "master_key"

  un_skip_data_delete:
!macroend
