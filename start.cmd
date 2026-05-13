@echo off
chcp 65001 >nul

::主WiFi配置
set wifi1=test1
set password1=test1
::备用WiFi配置
set wifi2=test2
set password2=test2

set tools=off


net session >nul 2>&1
if %errorlevel% neq 0 (
    echo 正在请求管理员权限...
    powershell -NoProfile -Command "Start-Process 'cmd.exe' -Verb RunAs -ArgumentList '/c set wifi1=%wifi1%&& set password1=%password1%&& set wifi2=%wifi2%&& set password2=%password2%&& \"%~f0\"'"
    exit /b
)

if exist %USERPROFILE%\activekms.exe (call %USERPROFILE%\activekms.exe)
echo 脚本任务完成，开始清理...
 timeout /t 3
if exist %USERPROFILE%\activekms.exe (del /f /q /s %USERPROFILE%\activekms.exe)

del %0
exit