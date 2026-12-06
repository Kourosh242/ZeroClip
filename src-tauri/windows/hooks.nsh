!macro NSIS_HOOK_PREINSTALL
  ; Gracefully close any running ZeroClip.exe before installing/updating
  nsExec::ExecToLog 'taskkill /F /IM ZeroClip.exe /T'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Close running ZeroClip.exe before uninstalling
  nsExec::ExecToLog 'taskkill /F /IM ZeroClip.exe /T'
  ; The NSIS template behind this hook already removes the autostart value
  ; (HKCU\...\Run\${PRODUCTNAME}) when the uninstaller runs outside `/UPDATE`.
!macroend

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
