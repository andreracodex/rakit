@echo off
setlocal
cd /d "%~dp0"

echo ========================================
echo   Rakit - Test ^& Release Build
echo ========================================
echo.

tasklist /FI "IMAGENAME eq rakit.exe" 2>nul | find /I "rakit.exe" >nul
if not errorlevel 1 (
    echo [INFO] Menutup rakit.exe yang sedang berjalan agar binary bisa diperbarui...
    taskkill /IM rakit.exe /F >nul 2>&1
    timeout /t 1 /nobreak >nul
)

echo [1/2] Menjalankan unit test...
cargo +stable-x86_64-pc-windows-gnu test
if errorlevel 1 (
    echo.
    echo [GAGAL] Unit test gagal. Build dibatalkan.
    goto :end
)

echo.
echo [2/2] Mem-build binary release...
cargo +stable-x86_64-pc-windows-gnu build --release
if errorlevel 1 (
    echo.
    echo [GAGAL] Build release gagal.
    goto :end
)

echo.
echo [SUKSES] Build selesai:
echo   %~dp0target\release\rakit.exe

:end
echo %cmdcmdline% | find /i "%~0" >nul
if not errorlevel 1 pause
endlocal
