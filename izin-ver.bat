@echo off
cd /d "%~dp0"
set "PATH=%PATH%;%LOCALAPPDATA%\Microsoft\WinGet\Links;%~dp0platform-tools"
echo Bu dosya telefonunuzda WinKaroid'e BILDIRIM ERISIMI verir (bildirimlerinizi okuyabilir).
echo Istemiyorsaniz pencereyi kapatin. Geri almak icin: izin-ver.bat geri
echo.
where adb >nul 2>nul
if not errorlevel 1 goto telefon
echo Bilgisayarda Google'in "adb" araci yok. Bir tusa basarsaniz Windows'un kendi
echo magazasindan (winget) kurulur. Istemiyorsaniz pencereyi kapatin.
pause
winget install --id Google.PlatformTools -e
where adb >nul 2>nul
if not errorlevel 1 goto telefon
echo.
echo Kurulum bitti ama adb henuz gorunmuyor. Pencereyi kapatip dosyayi yeniden acin.
pause
exit /b 1
:telefon
echo TELEFONDA: Ayarlar - Telefon hakkinda - "Yapim numarasi"na 7 kez dokunun.
echo Sonra Ayarlar - Sistem - Gelistirici secenekleri - "USB hata ayiklama"yi acin.
echo Telefonu kabloyla baglayin, ekranda cikan "izin ver" sorusunu onaylayin.
pause
echo Telefon bekleniyor...
adb wait-for-device
set IS=allow_listener
if /i "%~1"=="geri" set IS=disallow_listener
adb shell cmd notification %IS% com.rumer.winkaroid/com.rumer.winkaroid.Listener
if errorlevel 1 goto hata
echo.
echo Tamam. Telefonda WinKaroid'i acin. Isiniz bitince "USB hata ayiklama"yi kapatabilirsiniz.
pause
exit /b 0
:hata
echo.
echo Olmadi. Yukaridaki yaziyi bana gonderin.
pause
exit /b 1
