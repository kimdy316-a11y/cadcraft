@echo off
rem CADCraft 업데이트: GitHub(kimdy316-a11y/cadcraft)의 최신 버전을 받아 빌드하고 실행합니다.
rem 이 파일은 한글 Windows 명령 창의 기본 글자표(CP949)로 저장되어 있습니다.
rem 받는 도중에 이 파일이 새 버전으로 바뀌어도 꼬이지 않도록, 임시 폴더의 복사본으로 실행합니다.
if /i not "%~1"=="--run" (
  copy /y "%~f0" "%TEMP%\cadcraft-update.bat" >nul
  "%TEMP%\cadcraft-update.bat" --run "%~dp0"
  exit /b
)
title CADCraft 업데이트
cd /d "%~2"

tasklist /fi "imagename eq cadcraft.exe" 2>nul | find /i "cadcraft.exe" >nul
if not errorlevel 1 (
  echo.
  echo  CADCraft가 켜져 있습니다. 저장하고 닫은 다음 아무 키나 누르세요.
  pause >nul
  tasklist /fi "imagename eq cadcraft.exe" 2>nul | find /i "cadcraft.exe" >nul
  if not errorlevel 1 (
    echo  아직 켜져 있습니다. CADCraft를 닫고 다시 실행하세요.
    pause
    exit /b 1
  )
)

echo.
echo  [1/3] GitHub에서 최신 버전 받는 중...
git fetch --depth 1 origin main
if errorlevel 1 goto fail_git
git reset --hard origin/main >nul
if errorlevel 1 goto fail_git

echo  [2/3] 빌드 중... (몇 분 걸릴 수 있습니다. 창을 닫지 마세요)
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin"
set "CRAFT_FONTS_DIR=C:\cad\craft-fonts"
cargo build --release -p cadcraft
if errorlevel 1 goto fail_build

echo  [3/3] 완료! CADCraft를 실행합니다.
start "" "%CD%\target\release\cadcraft.exe"
timeout /t 3 >nul
exit /b 0

:fail_git
echo.
echo  GitHub에서 받지 못했습니다. 인터넷 연결을 확인하고 다시 실행하세요.
echo  계속 안 되면 이 창을 캡처해서 Claude에게 보내 주세요.
pause
exit /b 1

:fail_build
echo.
echo  빌드에 실패했습니다. 이 창의 error 줄부터 캡처해서 Claude에게 보내 주세요.
pause
exit /b 1
