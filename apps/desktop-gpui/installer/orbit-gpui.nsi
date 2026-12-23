; Orbit GPUI Windows 安装包（NSIS）
;
; 两种构建模式：
;   - 默认：侧装「Orbit GPUI」，安装到 %LOCALAPPDATA%\Orbit GPUI，
;     与已安装的 Tauri 版并存，便于 A/B 验收；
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
  !define SOURCE_EXE "..\target\release\orbit-gpui.exe"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "..\target\release\Orbit-GPUI_${VERSION}_x64-setup.exe"
!endif

!ifdef REPLACE
  !define PRODUCT_NAME "Orbit"
  !define APP_EXE "orbit.exe"
  !define INSTALL_SUBDIR "Orbit"
  !define UNINST_KEY "Orbit"
!else
  !define PRODUCT_NAME "Orbit GPUI"
  !define APP_EXE "orbit-gpui.exe"
  !define INSTALL_SUBDIR "Orbit GPUI"
  !define UNINST_KEY "Orbit GPUI"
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

; 安装/卸载前确保旧进程退出：运行中的 exe 会占用文件，覆盖安装会在 File 步骤失败。
; 静默安装（/S、/UPDATE、CI smoke）等 10 秒后直接 taskkill；交互安装弹重试/取消。
; 与 Tauri NSIS 模板的 CheckIfAppIsRunning 同语义（这里用系统自带 nsExec，
; 不依赖额外插件，Standalone NSIS 与 Tauri 自带 NSIS 都能编）。
!macro CheckAppRunningBody
  StrCpy $0 0
  check_app_loop:
    nsExec::ExecToStack 'cmd /c tasklist /FI "IMAGENAME eq ${APP_EXE}" /NH | find /i "${APP_EXE}"'
    Pop $1
    Pop $2
    ${If} $1 == 0
      IntOp $0 $0 + 1
      ${If} $0 > 20
        StrCpy $3 0
        ${If} $IsUpdate == "1"
          StrCpy $3 1
        ${ElseIf} ${Silent}
          StrCpy $3 1
        ${EndIf}
        ${If} $3 == "1"
          nsExec::ExecToStack 'cmd /c taskkill /F /IM ${APP_EXE}'
          Pop $1
          Pop $2
          Sleep 500
        ${Else}
          MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${PRODUCT_NAME} 正在运行，请关闭后重试。" IDRETRY check_app_loop
          Abort
        ${EndIf}
      ${Else}
        Sleep 500
        Goto check_app_loop
      ${EndIf}
    ${EndIf}
!macroend

Function CheckAppRunning
  !insertmacro CheckAppRunningBody
FunctionEnd

Function un.CheckAppRunning
  !insertmacro CheckAppRunningBody
FunctionEnd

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
  Call CheckAppRunning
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
  Call un.CheckAppRunning
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\uninstall.exe"
  Delete "$SMPROGRAMS\${PRODUCT_NAME}.lnk"
  Delete "$DESKTOP\${PRODUCT_NAME}.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINST_KEY}"
  DeleteRegKey HKCU "Software\${UNINST_KEY}"
  RMDir "$INSTDIR"
SectionEnd
