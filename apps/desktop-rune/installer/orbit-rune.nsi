; Orbit Rune Windows 安装包（NSIS）
;
; 两种构建模式：
;   - 默认：侧装「Orbit Rune」，安装到 %LOCALAPPDATA%\Orbit Rune，
;     与已安装的 Tauri/GPUI 版并存，便于 A/B 验收；
;   - /DREPLACE：替换模式，安装到 %LOCALAPPDATA%\Orbit 并把二进制命名为
;     orbit.exe，覆盖 Tauri 主程序，复用同一份用户数据目录。
;
; 更新语义与 tauri-plugin-updater 的 Windows 路径一致：安装器收到 /UPDATE
; 时静默覆盖安装（保留用户数据），安装完成后重新拉起应用。

Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!ifndef SOURCE_EXE
  !define SOURCE_EXE "..\target\release\orbit-rune.exe"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "..\target\release\Orbit-Rune_${VERSION}_x64-setup.exe"
!endif

!ifdef REPLACE
  !define PRODUCT_NAME "Orbit"
  !define APP_EXE "orbit.exe"
  !define INSTALL_SUBDIR "Orbit"
  !define UNINST_KEY "Orbit"
!else
  !define PRODUCT_NAME "Orbit Rune"
  !define APP_EXE "orbit-rune.exe"
  !define INSTALL_SUBDIR "Orbit Rune"
  !define UNINST_KEY "Orbit Rune"
!endif

Name "${PRODUCT_NAME}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\${INSTALL_SUBDIR}"
InstallDirRegKey HKCU "Software\${UNINST_KEY}" "InstallDir"
RequestExecutionLevel user
SetCompressor /FINAL /SOLID lzma
SetCompressorDictSize 64
ShowInstDetails show
ShowUninstDetails show

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"

Var IsUpdate

Function .onInit
  ; 与 Tauri NSIS 模板一致：更新时 /UPDATE 触发静默覆盖安装。
  ; 只有 /UPDATE 才在装完后重新拉起应用；/S 静默安装（含 CI smoke）不启动。
  StrCpy $IsUpdate "0"
  ${GetParameters} $R0
  ${GetOptions} $R0 "/UPDATE" $R1
  ${IfNot} ${Errors}
    StrCpy $IsUpdate "1"
    SetSilent silent
  ${EndIf}
  ; 安装/升级 smoke：CI 无交互桌面，/UPDATE 装完不得拉起应用。
  ReadEnvStr $R2 "ORBIT_INSTALL_SMOKE"
  ${If} $R2 == "1"
    StrCpy $IsUpdate "0"
  ${EndIf}
FunctionEnd

Section "Install"
  SetOutPath "$INSTDIR"
  File "/oname=${APP_EXE}" "${SOURCE_EXE}"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateShortCut "$SMPROGRAMS\${PRODUCT_NAME}.lnk" "$INSTDIR\${APP_EXE}"
  CreateShortCut "$DESKTOP\${PRODUCT_NAME}.lnk" "$INSTDIR\${APP_EXE}"

  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINST_KEY}" "DisplayName" "${PRODUCT_NAME}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINST_KEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINST_KEY}" "NoRepair" 1
  WriteRegStr HKCU "Software\${UNINST_KEY}" "InstallDir" "$INSTDIR"

  ; 仅 /UPDATE 更新后重新拉起应用；交互安装交给完成页的“运行”按钮。
  ${If} $IsUpdate == "1"
    ExecShell "" "$INSTDIR\${APP_EXE}"
  ${EndIf}
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\uninstall.exe"
  Delete "$SMPROGRAMS\${PRODUCT_NAME}.lnk"
  Delete "$DESKTOP\${PRODUCT_NAME}.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINST_KEY}"
  DeleteRegKey HKCU "Software\${UNINST_KEY}"
  RMDir "$INSTDIR"
SectionEnd
