!macro NSIS_HOOK_PREINSTALL
  ; Gracefully close any running ZeroClip.exe before installing/updating
  nsExec::ExecToLog 'taskkill /F /IM ZeroClip.exe /T'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Close running ZeroClip.exe before uninstalling
  nsExec::ExecToLog 'taskkill /F /IM ZeroClip.exe /T'
  ; Remove Windows Startup registry entry if present
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ZeroClip"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Ask user whether to delete encrypted clipboard history & settings
  MessageBox MB_YESNO|MB_ICONQUESTION "Do you want to permanently delete your encrypted ZeroClip clipboard history and settings?$\r$\nآیا می‌خواهید تاریخچه رمزنگاری‌شده کلیپ‌بورد و تنظیمات ZeroClip را برای همیشه پاک کنید؟" IDNO skip_data_delete
    RMDir /r "$APPDATA\com.kourosh242.zeroclip"
    RMDir /r "$LOCALAPPDATA\com.kourosh242.zeroclip"
  skip_data_delete:
!macroend
