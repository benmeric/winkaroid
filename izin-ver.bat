@echo off
if "%~1"=="devam" goto basla
cmd /k ""%~f0" devam %~1"
exit
:basla
cd /d "%~dp0"
title WinKaroid - bildirim izni
set "PATH=%~dp0araclar\platform-tools;%~dp0platform-tools;%SystemRoot%\System32;%PATH%"
echo Bu dosya telefonunuzda WinKaroid'e BILDIRIM ERISIMI verir (bildirimlerinizi okuyabilir).
echo Istemiyorsaniz pencereyi kapatin. Geri almak icin: izin-ver.bat geri
echo.
where adb >nul 2>nul
if not errorlevel 1 goto telefon
echo Bunun icin Google'in "adb" araci gerekiyor, bilgisayarda yok.
echo Bir tusa basarsaniz dl.google.com adresinden (yaklasik 8 MB) indirilip bu klasordeki
echo araclar\platform-tools klasorune acilir. Istemiyorsaniz pencereyi kapatin.
pause
if not exist "araclar" mkdir "araclar"
curl.exe -fL -o "araclar\platform-tools.zip" "https://dl.google.com/android/repository/platform-tools-latest-windows.zip"
if errorlevel 1 goto inmedi
tar.exe -xf "araclar\platform-tools.zip" -C "araclar"
if errorlevel 1 goto inmedi
where adb >nul 2>nul
if errorlevel 1 goto inmedi
:telefon
echo.
echo TELEFONDA:
echo  1. Ayarlar - Telefon hakkinda - "Yapim numarasi"na 7 kez dokunun.
echo  2. Ayarlar - Sistem - Gelistirici secenekleri - "USB hata ayiklama"yi acin.
echo  3. Telefonu kabloyla baglayin, ekranda cikan "izin ver" sorusunu onaylayin.
pause
echo Telefon bekleniyor... (Uzun surerse kabloyu cikarip takin.)
adb wait-for-device
if errorlevel 1 goto hata
set "IS=allow_listener"
if /i "%~2"=="geri" set "IS=disallow_listener"
adb shell cmd notification %IS% com.rumer.winkaroid/com.rumer.winkaroid.Listener
if errorlevel 1 goto hata
echo.
echo TAMAM. Telefonda WinKaroid'i acin. Isiniz bitince "USB hata ayiklama"yi kapatin.
adb kill-server
exit /b 0
:inmedi
echo.
echo adb indirilemedi. Interneti denetleyip dosyayi yeniden acin.
exit /b 1
:hata
echo.
echo Olmadi. Bu pencerenin ekran goruntusunu gonderin.
exit /b 1
