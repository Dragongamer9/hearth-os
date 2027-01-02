@echo off
rem Checks itself: what .bat files of installers and build tools count on. It ends with 78 when all is right.
rem It only makes and takes away things in a new folder of its own, "bat here". That whole drives and your own folder are refused is checked in files.rs, without trying it.
setlocal
set wrong=0
if exist "bat here" (echo "bat here" is there already& exit /b 1)
md "bat here\in\deep" && cd "bat here"
:: names and parts of them
set a=one two
set "b=x=y" & rem what is after the quotes does not count
call :same "%a:~0,3%|%a:~-3%|%a:~4,-1%" "one|two|tw" part
call :same "%a:one=1%|%a:*e =%|%b%|%not_there%" "1 two|two|x=y|" with
call :same "%~n0%~x0|%1|%~2" "cmd.bat|first|second one" own
call :more a "b c",d;e
call :same "%ERRORLEVEL%" "5" from_call
set n=7
set /a n+=3, m=n*2, k=(1+2)*3 %% 4
call :same "%n% %m% %k%" "10 20 1" sums
set /a "x=6&3|8", y=0x10 + 010, z=-7/2
call :same "%x% %y% %z%" "10 24 -3" more_sums
set /a 1/0 2>nul
if %ERRORLEVEL% equ 0 call :bad by_zero
:: in brackets a name has the value from before
set v=before
if 1==1 (
    set v=after
    call :same "%v%" "before" in_brackets
)
call :same "%v%" "after" after_brackets
setlocal enabledelayedexpansion
set all=
for %%i in (a b "c d") do set all=!all!%%i,
call :same "!all:"=!" "a,b,c d," for_words
set inner=gone
endlocal & set kept=%all%
call :same "%inner%|%kept:"=%" "|a,b,c d," setlocal
:: if
if not exist nothing.txt (if /i ABC==abc (set r=1) else set r=2) else (set r=3)
call :same "%r%" "1" if_else
if 10 gtr 9 if "a b" neq "a c" if a lss b set r=4
call :same "%r%" "4" compare
if defined r (if not defined rr set r=5)
call :same "%r%" "5" defined
if exist in\ if exist in\nul if not exist in\x\nul set r=6
call :same "%r%" "6" exist_folder
:: for
set all=
for /l %%i in (10,-3,1) do call set all=%%all%%%%i.
call :same "%all%" "10.7.4.1." count
(echo one,1;x& echo ; a remark& echo.& echo two,2;y z)> list.txt
set all=
for /f "tokens=1,2* delims=,;" %%a in (list.txt) do call :add "%%a-%%b-%%c"
call :same "%all%" "one-1-x two-2-y z " lines
for /f "usebackq skip=3 tokens=2 delims=;" %%a in ("list.txt") do set r=%%a
call :same "%r%" "y z" usebackq
for /f "delims=" %%a in ('ver ^| for /f "delims=" %%x in ^('ver'^) do @echo %%x') do set r=%%a
call :same "%r:~0,17%" "Microsoft Windows" command
for /f "tokens=1-3 delims=." %%a in ("1.22.333") do set r=%%c%%b%%a
call :same "%r%" "333221" text
echo.>in\1.c& echo.>in\deep\2.c& echo.>in\deep\3.h
set all=
for /r %%f in (*.c) do call :add "%%~nxf"
call :same "%all%" "1.c 2.c " tree
for %%f in (in\*.c) do set all=%%f %%~xf %%~nf
call :same "%all%" "in\1.c .c 1" files
for /d %%d in (in\*) do set all=%%d
call :same "%all%" "in\deep" folders
for %%f in ("in\1.c") do set all=%%~dpf %%~zf
call :same "%all%" "%CD%\in\ 2" parts
:: files
echo first> 1.txt
echo second>>1.txt
copy /y 1.txt 2.txt >nul && copy /b 1.txt+2.txt 3.txt >nul
set c=0
for /f %%l in (3.txt) do set /a c+=1
call :same "%c%" "4" copy_joined
copy *.txt in >nul & if not exist in\3.txt call :bad copy_many
copy nothing.txt x 2>nul && call :bad copy_nothing
move 3.txt in\deep\ >nul & if exist 3.txt call :bad move
if not exist in\deep\3.txt call :bad moved
ren in\*.txt *.bak & if not exist in\2.bak call :bad ren
del in\2.bak & if exist in\2.bak call :bad del
del nothing.txt 2>nul || call :bad del_nothing
rd in 2>nul && call :bad rd_full
dir /b /s /a-d in > found.txt & set c=0
for /f "delims=" %%l in (found.txt) do set /a c+=1
call :same "%c%" "7" dir
dir nothing.at.all >nul 2>&1 && call :bad dir_nothing
md a\b\c & rd a\b\c & if not exist a\b call :bad md
if exist a\b\c call :bad rd
md a 2>nul && call :bad md_twice
pushd a\b & for %%d in (.) do set r=%%~nxd
popd
call :same "%r%|%CD%" "b|%~dp0bat here" pushd
:: what goes where
(echo out& echo err 1>&2)>o.txt 2>e.txt
set /p o=<o.txt
set /p e=<e.txt
call :same "%o%|%e%" "out|err " turned
echo one| (set /p p=& call echo got %%p%%)> o.txt
set /p o=<o.txt
call :same "%o%" "got one" pipe
:: programs, and what they end with
"%small%" y > o.txt
call :same "%ERRORLEVEL%" "9" program
set /p o=<o.txt
call :same "%o%" "small: y" said
set "PATH=%PATH%;%small_in%" & set MINE=/seen
set r=
small z >nul || set r=along
call :same "%r%" "along" along_path
(echo @echo %%~1 %%MINE%%& echo @exit /b 3010)> other.bat
call other "a b" > o.txt
call :same "%ERRORLEVEL%" "3010" call
set /p o=<o.txt
call :same "%o%" "a b /seen" called
cmd /c "other.bat x" > nul
call :same "%ERRORLEVEL%" "3010" cmd
%ComSpec% /s /c "echo "q" & exit 4" > o.txt
call :same "%ERRORLEVEL%" "4" cmd_s
start "" /wait /b small.exe > nul
call :same "%ERRORLEVEL%" "9" start
not_a_program 2>nul
call :same "%ERRORLEVEL%" "9009" nobody
powershell x 2> e.txt
set /p e=<e.txt
call :same "%e:~0,12%" "'powershell'" not_yet
rem the small programs beside it
echo one two> f.txt
echo Three x3>> f.txt
echo c:\dir>> f.txt
findstr two f.txt > o.txt & set /p o=<o.txt
call :same "%o%" "one two" findstr
findstr /in "nothing three" f.txt > o.txt & set /p o=<o.txt
call :same "%o%" "2:Three x3" findstr_words
findstr /r /c:"^[a-z]* two$" f.txt > o.txt & set /p o=<o.txt
call :same "%o%" "one two" findstr_pattern
type f.txt | findstr /x "c:\\dir" > o.txt & set /p o=<o.txt
call :same "%o%" "c:\dir" findstr_whole
findstr /m /c:"one two" *.txt | findstr /b f.txt > o.txt & set /p o=<o.txt
call :same "%o%" "f.txt" findstr_names
findstr nowhere f.txt && call :bad findstr_none
for /f %%n in ('type f.txt ^| find /v /c ""') do set r=%%n
call :same "%r%" "3" find_count
for /f "tokens=3" %%n in ('find /c "e" f.txt') do set r=%%n
call :same "%r%" "2" find_in_file
find /i "THREE" < f.txt > o.txt & set /p o=<o.txt
call :same "%o%" "Three x3" find
where small > o.txt & set /p o=<o.txt
call :same "%o%" "%small%" where
where nothing_at_all 2>nul && call :bad where_none
md from\sub\empty & echo a> from\a.txt& echo b> from\sub\b.txt
xcopy from to /e /i /q >nul
call :same "%ERRORLEVEL%" "0" xcopy
if not exist to\sub\b.txt call :bad xcopy_deep
if not exist to\sub\empty\nul call :bad xcopy_empty
echo f| xcopy from\a.txt new.txt >nul
if not exist new.txt call :bad xcopy_asks
echo changed> from\a.txt
xcopy from\*.txt to /y /s > nul & set /p o=<to\a.txt
call :same "%o%" "changed" xcopy_over
xcopy from from\in /s /i >nul 2>&1
call :same "%ERRORLEVEL%" "4" xcopy_cyclic
xcopy nothing.txt to >nul 2>&1
call :same "%ERRORLEVEL%" "4" xcopy_none
timeout /t 0 /nobreak >nul || call :bad timeout
set k=HKCU\Software\Tried here
reg add "%k%" /v Name /d "a b" /f >nul && reg add "%k%\Under" /v N /t REG_DWORD /d 31 /f >nul || call :bad reg_add
for /f "tokens=2*" %%a in ('reg query "%k%" /v name ^| findstr REG_SZ') do set r=%%a %%b
call :same "%r%" "REG_SZ a b" reg_query
for /f "tokens=3" %%a in ('reg query "%k%" /s ^| find "REG_DWORD"') do set r=%%a
call :same "%r%" "0x1f" reg_number
reg export "%k%" kept.reg /y >nul && reg delete "%k%" /f >nul || call :bad reg_export
reg query "%k%" >nul 2>&1 && call :bad reg_gone
reg import kept.reg >nul & reg query "%k%\Under" /v N >nul || call :bad reg_import
reg query "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion" /v ProductName | find "Windows" >nul || call :bad reg_windows
tasklist /nh /fi "imagename eq tasklist.exe" | find /i "tasklist.exe" >nul || call :bad tasklist
(echo b2& echo A3& echo c1)> s.txt
sort s.txt /o o.txt & set /p o=<o.txt
call :same "%o%" "A3" sort
sort /r < s.txt > o.txt & set /p o=<o.txt
call :same "%o%" "c1" sort_back
sort /+2 s.txt > o.txt & set /p o=<o.txt
call :same "%o%" "c1" sort_from
type s.txt | more +2 > o.txt & set /p o=<o.txt
call :same "%o%" "c1" more
attrib +r s.txt & attrib s.txt | findstr /c:" R " >nul || call :bad attrib
del s.txt 2>nul & if not exist s.txt call :bad attrib_keeps
attrib -r s.txt & del s.txt & if exist s.txt call :bad attrib_off
attrib nowhere.txt >nul 2>&1 && call :bad attrib_none
echo n| choice /m "Well" >nul
call :same "%ERRORLEVEL%" "2" choice
choice /c abc /t 0 /d c /n >nul
call :same "%ERRORLEVEL%" "3" choice_time
md robo\sub & echo one> robo\1.txt& echo two> robo\sub\2.log
robocopy robo copied /e > nul
call :same "%ERRORLEVEL%" "1" robocopy
if not exist copied\sub\2.log call :bad robocopy_deep
robocopy robo copied /e > nul
call :same "%ERRORLEVEL%" "0" robocopy_again
echo more> copied\extra.txt& echo kept> copied\kept.ini
robocopy robo copied /mir /xf *.ini > o.txt
call :same "%ERRORLEVEL%" "2" robocopy_mirror
if exist copied\extra.txt call :bad robocopy_takes
if not exist copied\kept.ini call :bad robocopy_leaves
robocopy nowhere copied /mir > nul 2>&1
call :same "%ERRORLEVEL%" "16" robocopy_none
if not exist copied\1.txt call :bad robocopy_empties
robocopy robo robo\in /e > nul 2>&1
call :same "%ERRORLEVEL%" "16" robocopy_in_itself
robocopy robo taken *.txt /mov > nul
if exist robo\1.txt call :bad robocopy_moves
start "" /b cmd /c "timeout /t 30 /nobreak >nul"
timeout /t 2 /nobreak >nul
taskkill /im timeout.exe >nul 2>&1 && call :bad taskkill_asks
taskkill /f /im timeout.exe | find "SUCCESS" >nul || call :bad taskkill
taskkill /f /im timeout.exe >nul 2>&1
call :same "%ERRORLEVEL%" "128" taskkill_none
goto over
call :bad went_on
:over
set c=0
:again
set /a c+=1
if %c% lss 20 goto again
call :same "%c%" "20" goto
shift
call :same "%~1" "second one" shift
cd ..
if %wrong% neq 0 (echo %wrong% WRONG& exit /b 1)
echo ALL RIGHT
exit /b 78

:add
set "all=%all%%~1 "
goto :eof
:more
call :same "%0|%1|%~4|%3" ":more|a|e|d" given
exit /b 5
:same
if [%1]==[%2] exit /b 0
echo %3: %1 and not %2
set /a wrong+=1
exit /b 0
:bad
echo %1 went wrong
set /a wrong+=1
exit /b 0
