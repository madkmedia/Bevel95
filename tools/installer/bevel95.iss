; Bevel95's installer (Inno Setup 6). decisions.md, "The installer is Inno Setup".
;
; Inno only unpacks. Bevel95 does everything else in its own code:
;   - before any file is copied, the NEW bevel95.exe (extracted to Inno's temporary folder, with
;     its bevel95.dat) runs `--prepare-install`: it closes the installed copy's open programs after
;     asking, closes the running bar (Windows' taskbar given back) and sets the art file aside;
;     its exit code decides whether the install goes on;
;   - after every file is in place, the installed bevel95.exe runs `--finish-install`: the desktop
;     shortcuts, the installed-apps entry (Bevel95's own, `...\Uninstall\Bevel95`, whose Uninstall
;     runs this installer's uninstaller, unins000.exe /SILENT), and the bar started again through
;     Explorer when the install closed it. It asks nothing: since 2026-12-04 the bar's first start
;     shows its welcome window.
; Inno's Finished page is the only closing page, with "Start Bevel95" ticked (through Explorer,
; never as the installer's child). Inno writes no registry value of its own, closes no program
; (Windows' Restart Manager would end the bar without giving Windows' taskbar back), and never
; touches settings.txt or any other data file: they are not in its list.
; Its uninstaller (unins000.exe) runs `bevel95.exe --prepare-uninstall` before it deletes anything:
; Remove's questions, the open programs, the bar (Windows' taskbar given back), the data files,
; shortcuts and Start with Windows; then it deletes the program files and Bevel95's entry.
;
; Built by tools\release.ps1:
;   ISCC.exe /DAppVersion=<version> /DSourceDir=<folder of the built programs> /DOutputDir=<folder>
;            /DOutputBase=<file name without .exe> /DSetupIcon=<bevel95-setup.ico> tools\installer\bevel95.iss
; Trials on a scratch place (never the person's own copy): BEVEL95_SETUP_TEST and a scratch
; LOCALAPPDATA in the environment, then
;   Bevel95-<version>.exe /VERYSILENT /SUPPRESSMSGBOXES /DIR="<scratch LOCALAPPDATA>\Bevel95"
; (/VERYSILENT, or /SILENT with /SUPPRESSMSGBOXES, makes Bevel95's own steps silent too.)

#ifndef AppVersion
  #error Pass the version: ISCC /DAppVersion=0.1.12 bevel95.iss (tools\release.ps1 does)
#endif
#ifndef SourceDir
  #define SourceDir "..\..\target\release"
#endif
#ifndef OutputDir
  ; (relative to SourceDir, as Inno reads it)
  #define OutputDir "..\installer"
#endif
#ifndef OutputBase
  #define OutputBase "Bevel95-" + AppVersion
#endif

[Setup]
AppId={{6E0B5C2A-95B5-4E1D-9A57-BE7E1950A95A}
AppName=Bevel95
AppVersion={#AppVersion}
AppVerName=Bevel95 {#AppVersion}
AppPublisher=madkmedia
AppPublisherURL=https://github.com/madkmedia/Bevel95
; The installer's own version information, as every program's (tools\build\program_icon.rs).
VersionInfoVersion={#AppVersion}.0
VersionInfoTextVersion={#AppVersion}.0
VersionInfoCompany=madkmedia
VersionInfoDescription=Bevel95 Setup
VersionInfoProductName=Bevel95
VersionInfoProductVersion={#AppVersion}.0
VersionInfoProductTextVersion={#AppVersion}.0
SourceDir={#SourceDir}
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBase}
#ifdef SetupIcon
; Bevel95's own silver B (core/examples/setup_icon.rs, from the project's own picture).
SetupIconFile={#SetupIcon}
#endif
; For the person's own account only. An elevated start of the person signed in (User Account Control
; off, the built-in Administrator, their own "Run as administrator") installs for them as ever; one
; running as another user than the signed-in shell's is refused by --prepare-install (the review of
; 2026-12-05, W2).
PrivilegesRequired=lowest
; Always Bevel95's own folder: %LOCALAPPDATA%\Bevel95 as Bevel95's programs find it (the
; environment's LOCALAPPDATA, else Windows' own folder for it).
DefaultDirName={%LOCALAPPDATA|{localappdata}}\Bevel95
UsePreviousAppDir=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=yes
DisableReadyPage=no
DisableFinishedPage=no
; Inno's own uninstaller (unins000.exe and unins000.dat in {app}), but no entry of Inno's own (it would be
; ...\Uninstall\{AppId}_is1, a second line in Windows' list): Bevel95's --finish-install keeps its one entry,
; ...\Uninstall\Bevel95, whose Uninstall runs this uninstaller. The uninstaller runs Bevel95's
; --prepare-uninstall first (its questions; everything but the program files), then deletes the program
; files ([UninstallDelete]) and the entry ([Code]).
Uninstallable=yes
CreateUninstallRegKey=no
; Inno closes nothing: Bevel95's --prepare-install does, its own way.
CloseApplications=no
RestartApplications=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
Compression=lzma2
SolidCompression=yes

[Files]
; The art file first, then the bar (Setup's order: an old bar beside a new art file still finds its own,
; renamed aside by --prepare-install, by its fingerprint), the companions last. Never taken away by
; Inno's roll-back of a failed install (uninsneveruninstall): what was put in place stays a fitting pair.
; The uninstaller deletes them all the same, by [UninstallDelete] below, which only the uninstaller does.
Source: "bevel95.dat"; DestDir: "{app}"; Flags: ignoreversion uninsneveruninstall; BeforeInstall: WaitForFile('bevel95.dat')
Source: "bevel95.exe"; DestDir: "{app}"; Flags: ignoreversion uninsneveruninstall; BeforeInstall: WaitForFile('bevel95.exe')
; A program the person left open keeps its old file (and its old version, which still opens).
Source: "bevel-help.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('bevel-help.exe'); BeforeInstall: WaitForFile('programs\bevel-help.exe')
Source: "folders.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('folders.exe'); BeforeInstall: WaitForFile('programs\folders.exe')
Source: "minefield.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('minefield.exe'); BeforeInstall: WaitForFile('programs\minefield.exe')
Source: "solitaire.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('solitaire.exe'); BeforeInstall: WaitForFile('programs\solitaire.exe')
Source: "hearts.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('hearts.exe'); BeforeInstall: WaitForFile('programs\hearts.exe')
Source: "calculator.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('calculator.exe'); BeforeInstall: WaitForFile('programs\calculator.exe')
Source: "explorer-web.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('explorer-web.exe'); BeforeInstall: WaitForFile('programs\explorer-web.exe')
Source: "paint.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('paint.exe'); BeforeInstall: WaitForFile('programs\paint.exe')
Source: "notepad.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('notepad.exe'); BeforeInstall: WaitForFile('programs\notepad.exe')
Source: "mail.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('mail.exe'); BeforeInstall: WaitForFile('programs\mail.exe')

[UninstallDelete]
; The program files, by name (the [Files] above carry uninsneveruninstall, for the roll-back), the old art
; files an update kept for a program left open (bevel95.old.<fingerprint>.dat), and the two folders when
; empty. Never a data file: --prepare-uninstall removed Bevel95's own by name, and kept what the person
; chose to keep (then the folder stays).
Type: files; Name: "{app}\bevel95.exe"
Type: files; Name: "{app}\bevel95.dat"
Type: files; Name: "{app}\bevel95.old.*.dat"
Type: files; Name: "{app}\programs\bevel-help.exe"
Type: files; Name: "{app}\programs\folders.exe"
Type: files; Name: "{app}\programs\minefield.exe"
Type: files; Name: "{app}\programs\solitaire.exe"
Type: files; Name: "{app}\programs\hearts.exe"
Type: files; Name: "{app}\programs\calculator.exe"
Type: files; Name: "{app}\programs\explorer-web.exe"
Type: files; Name: "{app}\programs\mail.exe"
Type: files; Name: "{app}\programs\notepad.exe"
Type: files; Name: "{app}\programs\paint.exe"
Type: dirifempty; Name: "{app}\programs"
Type: dirifempty; Name: "{app}"

[Run]
; The Finished page's "Start Bevel95", ticked: through Explorer, so the bar is an ordinary program of
; the person's and not the installer's child (directly in Bevel95's test mode, which keeps its scratch
; place). Not offered when the finish step started the bar again or failed.
Filename: "{code:StartFile}"; Parameters: "{code:StartParams}"; WorkingDir: "{app}"; Description: "Start Bevel95"; Flags: postinstall nowait skipifsilent; Check: StartOffered

[Messages]
; A file that could not be replaced and the install given up: nothing of the person's is lost (the
; settings are not in the list), and every program left old still finds its own pictures
; (bevel95.old.<fingerprint>.dat); running the installer again repairs it.
SetupAborted=Bevel95 was not installed completely.%n%nRun this installer again to repair it. Your settings are kept.

[Code]
const
  { --prepare-install's and --finish-install's exit codes (platform/win/src/install.rs: PREPARED and
    the others) }
  Prepared = 0;
  PreparedBarClosed = 10;
  PrepareCancelled = 1;
  PrepareCannot = 2;
  PrepareRefused = 3;
  FinishFailedCode = 4;
  FinishNotDone = 5;
  { The installer's own exit code when the finish step failed (GetCustomSetupExitCode). }
  ExitFinishFailed = 9;
  { --prepare-uninstall's exit codes (platform/win/src/install.rs: UNINSTALL_PREPARED and the others) }
  UninstallPrepared = 0;
  UninstallCancelled = 1;
  UninstallStopped = 2;
  UninstallRefused = 3;
  { The bar's window class (platform/win/src/bar.rs: BAR_CLASS). }
  BarClass = 'Bevel95Bar';

var
  Answer: TArrayOfString;
  WasInstalled: Boolean;
  BarWasClosed: Boolean;
  FinishRan: Boolean;
  FinishFailed: Boolean;
  { The finish step got as far as the bar and decided about it itself (0 or FinishFailedCode). }
  FinishHandledBar: Boolean;
  { --prepare-uninstall's answer file: the closing words ("done", "say" and "warn" lines). }
  UninstallAnswer: TArrayOfString;

function HasParam(Name: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), Name) = 0 then
      Result := True;
end;

{ Bevel95's own steps ask nothing and show nothing under /VERYSILENT, and under /SILENT with
  /SUPPRESSMSGBOXES (the review of 2026-12-04, S1: an unattended install waited for a person). A
  first install then takes the defaults; open programs are left open. /SILENT alone still shows
  Bevel95's own question about open programs. }
function BevelSilent: Boolean;
begin
  Result := HasParam('/VERYSILENT') or (HasParam('/SILENT') and HasParam('/SUPPRESSMSGBOXES'));
end;

{ Starts the installed bar through Explorer, as the desktop shortcut starts it (directly in
  Bevel95's test mode, so that its scratch place is kept). }
procedure StartBar;
var
  Code: Integer;
begin
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Exec(ExpandConstant('{app}\bevel95.exe'), '', ExpandConstant('{app}'), SW_SHOWNORMAL, ewNoWait, Code)
  else
    Exec(ExpandConstant('{win}\explorer.exe'), '"' + ExpandConstant('{app}\bevel95.exe') + '"', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

function BarRuns: Boolean;
begin
  Result := FindWindowByClassName(BarClass) <> 0;
end;

{ Asks the installed bar whether its art file fits it, as its own start would find it (S5, W8):
  bevel95.exe --art-fits answers 0 then. It starts nothing; an older bar that does not know the
  question answers 2, and is not started. }
function InstalledBarFits: Boolean;
var
  Code: Integer;
begin
  Result := Exec(ExpandConstant('{app}\bevel95.exe'), '--art-fits', ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  if not Result then
    Log('the installed bar does not say its pictures fit it; it is not started');
end;

{ The only way the script starts the bar after files may have changed: when its art file fits it. }
procedure StartBarIfItFits;
begin
  if InstalledBarFits then
    StartBar;
end;

{ A file to be replaced that something holds for a moment (an antivirus scan) is waited for, up to
  3 seconds, before Inno replaces it; still held, Inno's own error follows (Try again, Skip, Cancel). }
procedure WaitForFile(Name: String);
var
  Path: String;
  I: Integer;
  Stream: TFileStream;
  Free: Boolean;
begin
  Path := ExpandConstant('{app}\' + Name);
  if not FileExists(Path) then
    Exit;
  for I := 1 to 12 do
  begin
    Free := True;
    try
      Stream := TFileStream.Create(Path, fmOpenReadWrite or fmShareExclusive);
      Stream.Free;
    except
      Free := False;
    end;
    if Free then
      Exit;
    Sleep(250);
  end;
  Log('still held after 3 seconds: ' + Name);
end;

function NotLeftOpen(FileName: String): Boolean;
var
  I: Integer;
begin
  Result := True;
  for I := 0 to GetArrayLength(Answer) - 1 do
    if CompareText(Trim(Answer[I]), 'left ' + FileName) = 0 then
      Result := False;
end;

{ The words of --prepare-install's answer file ("say" lines), one paragraph a line. }
function Said: String;
var
  I: Integer;
  Line: String;
begin
  Result := '';
  for I := 0 to GetArrayLength(Answer) - 1 do
  begin
    Line := Answer[I];
    if (Copy(Line, 1, 4) = 'say ') or (Line = 'say') then
    begin
      if Result <> '' then
        Result := Result + #13#10;
      Result := Result + Copy(Line, 5, Length(Line));
    end;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Bar, AnswerFile, Params: String;
  Code: Integer;
  BarRanBefore: Boolean;
begin
  Result := '';
  SetArrayLength(Answer, 0);
  BarWasClosed := False;
  WasInstalled := FileExists(ExpandConstant('{app}\bevel95.exe'));
  { (Whether a bar ran before: a prepare step that crashed after closing it starts it again, S2.) }
  BarRanBefore := BarRuns;
  ExtractTemporaryFile('bevel95.exe');
  ExtractTemporaryFile('bevel95.dat');
  Bar := ExpandConstant('{tmp}\bevel95.exe');
  AnswerFile := ExpandConstant('{tmp}\prepare-answer.txt');
  DeleteFile(AnswerFile);
  Params := '--prepare-install "' + ExpandConstant('{app}') + '" "' + AnswerFile + '"';
  if BevelSilent then
    Params := Params + ' --silent';
  if not Exec(Bar, Params, ExpandConstant('{tmp}'), SW_SHOWNORMAL, ewWaitUntilTerminated, Code) then
  begin
    Result := 'Bevel95 could not prepare the installation (' + SysErrorMessage(Code) + '). Nothing was changed.';
    Exit;
  end;
  if FileExists(AnswerFile) then
    LoadStringsFromFile(AnswerFile, Answer);
  case Code of
    Prepared: ;
    PreparedBarClosed: BarWasClosed := True;
    PrepareCancelled, PrepareCannot:
      begin
        Result := Said;
        if Result = '' then
          Result := 'Bevel95 cannot be installed just now. Nothing was changed.';
      end;
    PrepareRefused:
      Result := 'Bevel95 installs only into its own folder,' + #13#10 + ExpandConstant('{app}') + #13#10 + 'which must be a plain folder, not a link to another place.' + #13#10#13#10 + 'Nothing was changed.';
  else
    begin
      { It crashed or was ended: it may have closed the bar and set the art file aside already, so
        nothing is claimed about what changed; a bar that ran before and runs no more is started
        again (S2). }
      if WasInstalled and BarRanBefore and not BarRuns then
        StartBarIfItFits;
      Result := 'Bevel95 could not prepare the installation (it ended with code ' + IntToStr(Code) + ').' + #13#10#13#10 + 'Run this installer again. Your settings are kept.';
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Params: String;
  Code: Integer;
begin
  if CurStep <> ssPostInstall then
    Exit;
  if WasInstalled then
    Params := '--finish-install update'
  else
    Params := '--finish-install first';
  if BevelSilent then
    Params := Params + ' --silent';
  if BarWasClosed then
    Params := Params + ' --bar-was-running';
  { Any code but 0 is a failure (the review of 2026-12-04, M1): FinishFailedCode and FinishNotDone
    are Bevel95's own, which said what failed; any other comes from a program that did not carry the
    step out at all (an old bevel95.exe left in place by Skip answers an argument it does not know
    with 2, a crash). }
  FinishHandledBar := False;
  if Exec(ExpandConstant('{app}\bevel95.exe'), Params, ExpandConstant('{app}'), SW_SHOWNORMAL, ewWaitUntilTerminated, Code) then
  begin
    FinishRan := True;
    FinishHandledBar := (Code = 0) or (Code = FinishFailedCode);
    if Code <> 0 then
    begin
      FinishFailed := True;
      Log('bevel95.exe --finish-install ended with code ' + IntToStr(Code));
      if (Code <> FinishFailedCode) and (Code <> FinishNotDone) then
        SuppressibleMsgBox('Bevel95''s files were copied, but its last installation step did not finish (code ' + IntToStr(Code) + ').' + #13#10#13#10 + 'Run this installer again to repair it. Your settings are kept.', mbError, MB_OK, IDOK);
    end;
  end
  else
  begin
    FinishRan := True;
    FinishFailed := True;
    SuppressibleMsgBox('Bevel95''s files were copied, but its last installation step could not be run (' + SysErrorMessage(Code) + ').' + #13#10#13#10 + 'Run this installer again to repair it. Your settings are kept.', mbError, MB_OK, IDOK);
  end;
  { The bar the install closed comes back only when the finish step did not get as far as deciding
    about it, and only when the installed bar says its pictures fit it (the review of 2026-12-05,
    W8; S5). After FinishFailedCode the step already started it, or knew it must not (its pictures do
    not fit), or asked Explorer for it and it was slow: never a second start. }
  if FinishFailed and not FinishHandledBar and BarWasClosed and not BarRuns then
    StartBarIfItFits;
end;

{ The Finished page never says it installed when the last step failed (M1). }
procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpFinished) and FinishFailed then
  begin
    WizardForm.FinishedHeadingLabel.Caption := 'Bevel95 was not installed completely';
    WizardForm.FinishedLabel.Caption := 'Its files were copied, but its last installation step failed.' + #13#10#13#10 + 'Run this installer again to repair it. Your settings are kept.';
  end;
end;

{ The installer's exit code is not 0 when the finish step failed (M2). }
function GetCustomSetupExitCode: Integer;
begin
  if FinishFailed then
    Result := ExitFinishFailed
  else
    Result := 0;
end;

{ "Start Bevel95" on the Finished page: offered unless the finish step already started the bar again
  (the install had closed it) or failed. }
function StartOffered: Boolean;
begin
  Result := not FinishFailed and not BarWasClosed;
end;

function StartFile(Param: String): String;
begin
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Result := ExpandConstant('{app}\bevel95.exe')
  else
    Result := ExpandConstant('{win}\explorer.exe');
end;

function StartParams(Param: String): String;
begin
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Result := ''
  else
    Result := '"' + ExpandConstant('{app}\bevel95.exe') + '"';
end;

{ The bar was closed for the install, which then did not get as far as --finish-install (it was
  cancelled or failed while copying): the installed bar is started again. }
procedure DeinitializeSetup;
begin
  if BarWasClosed and not FinishRan then
    StartBarIfItFits;
end;

{ ---- The uninstaller (decisions.md, "Bevel95 Setup": Inno Setup's uninstaller removes the files) ----
  Bevel95's installed-apps entry runs it with /SILENT, so Inno's own "Are you sure" is skipped and
  Bevel95's own question (No the default) comes instead; Bevel95's questions are silent only under
  /VERYSILENT, or /SILENT with /SUPPRESSMSGBOXES (BevelSilent, as for the installer). The order:
  --prepare-uninstall (usUninstall, before anything is deleted; anything but 0 ends the uninstaller
  with nothing deleted by it), then Inno deletes the program files ([UninstallDelete]) and its own
  files, then the entry goes (usPostUninstall), then the closing words (usDone). }

{ A message of the uninstaller's own, never under BevelSilent. }
procedure TellUninstall(Text: String; Typ: TMsgBoxType);
begin
  if not BevelSilent then
    MsgBox(Text, Typ, MB_OK);
end;

procedure PrepareUninstall;
var
  AnswerFile, Params: String;
  Code: Integer;
  BarRanBefore: Boolean;
begin
  SetArrayLength(UninstallAnswer, 0);
  AnswerFile := ExpandConstant('{tmp}\uninstall-answer.txt');
  DeleteFile(AnswerFile);
  BarRanBefore := BarRuns;
  Params := '--prepare-uninstall "' + ExpandConstant('{app}') + '" "' + AnswerFile + '"';
  if BevelSilent then
    Params := Params + ' --silent';
  if not Exec(ExpandConstant('{app}\bevel95.exe'), Params, ExpandConstant('{tmp}'), SW_SHOWNORMAL, ewWaitUntilTerminated, Code) then
  begin
    TellUninstall('Bevel95''s program could not be started to prepare its removal (' + SysErrorMessage(Code) + ').' + #13#10#13#10 + 'Nothing was removed.', mbError);
    Abort;
  end;
  case Code of
    UninstallPrepared:
      if FileExists(AnswerFile) then
        LoadStringsFromFile(AnswerFile, UninstallAnswer);
    { No, Cancel, or something that stopped it: Bevel95 said so itself (unless silent). }
    UninstallCancelled, UninstallStopped:
      Abort;
    UninstallRefused:
      begin
        TellUninstall('This uninstaller belongs to Bevel95 in' + #13#10 + ExpandConstant('{app}') + #13#10 + 'which is not Bevel95''s own folder for this account (or not a plain folder).' + #13#10#13#10 + 'Nothing was removed.', mbError);
        Abort;
      end;
  else
    begin
      { It crashed or was ended part way: nothing is claimed about what it removed. A bar that ran
        before and runs no more is started again. }
      if BarRanBefore and not BarRuns then
        StartBarIfItFits;
      TellUninstall('Bevel95 could not prepare its removal (it ended with code ' + IntToStr(Code) + ').' + #13#10#13#10 + 'Its program files were not removed. Run the uninstaller again.', mbError);
      Abort;
    end;
  end;
end;

{ Bevel95's own installed-apps entry, as Bevel95 writes it (platform/win/src/install.rs: entry_key;
  under the scratch key in Bevel95's test mode). }
function EntryKey: String;
begin
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Result := 'Software\' + GetEnv('BEVEL95_SETUP_TEST') + '\Uninstall\Bevel95'
  else
    Result := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Bevel95';
end;

{ The entry goes last, and only when it names this folder (as Bevel95's own remove_entry). }
procedure RemoveEntry;
var
  Location: String;
begin
  if RegQueryStringValue(HKCU, EntryKey, 'InstallLocation', Location) then
  begin
    if CompareText(RemoveBackslashUnlessRoot(Location), RemoveBackslashUnlessRoot(ExpandConstant('{app}'))) = 0 then
    begin
      if not RegDeleteKeyIncludingSubkeys(HKCU, EntryKey) then
        Log('the installed-apps entry could not be removed');
    end
    else
      Log('the installed-apps entry names another folder; it was left');
  end;
end;

{ The program files still there after the uninstaller (held by something else), one a line. }
procedure NoteIfLeft(var List: String; Name: String);
begin
  if FileExists(ExpandConstant('{app}\' + Name)) then
    List := List + #13#10 + ExpandConstant('{app}\' + Name);
end;

function LeftFiles: String;
begin
  Result := '';
  NoteIfLeft(Result, 'bevel95.exe');
  NoteIfLeft(Result, 'bevel95.dat');
  NoteIfLeft(Result, 'programs\bevel-help.exe');
  NoteIfLeft(Result, 'programs\folders.exe');
  NoteIfLeft(Result, 'programs\minefield.exe');
  NoteIfLeft(Result, 'programs\solitaire.exe');
  NoteIfLeft(Result, 'programs\hearts.exe');
  NoteIfLeft(Result, 'programs\calculator.exe');
  NoteIfLeft(Result, 'programs\explorer-web.exe');
  NoteIfLeft(Result, 'programs\paint.exe');
  NoteIfLeft(Result, 'programs\notepad.exe');
  NoteIfLeft(Result, 'programs\mail.exe');
end;

{ The closing words: what --prepare-uninstall said, or, when a program file could not be deleted, which. }
procedure ShowClosingWords;
var
  Head, Notes, Line, Left: String;
  I: Integer;
  Warn: Boolean;
begin
  Head := '';
  Notes := '';
  Warn := False;
  for I := 0 to GetArrayLength(UninstallAnswer) - 1 do
  begin
    Line := UninstallAnswer[I];
    if (Copy(Line, 1, 5) = 'done ') or (Line = 'done') then
    begin
      if Head <> '' then
        Head := Head + #13#10;
      Head := Head + Copy(Line, 6, Length(Line));
    end
    else if (Copy(Line, 1, 4) = 'say ') or (Line = 'say') then
    begin
      if Notes <> '' then
        Notes := Notes + #13#10;
      Notes := Notes + Copy(Line, 5, Length(Line));
    end
    else if Line = 'warn' then
      Warn := True;
  end;
  Left := LeftFiles;
  if Left <> '' then
  begin
    Log('program files left after the uninstaller:' + Left);
    Warn := True;
    Head := 'Bevel95''s settings and shortcuts were removed, but these of its program files could not be:' + Left + #13#10#13#10 + 'Delete them by hand once nothing uses them.';
  end;
  if Head = '' then
    Head := 'Bevel95 was removed from this computer.';
  if Notes <> '' then
    Head := Head + #13#10#13#10 + Notes;
  if Warn then
    TellUninstall(Head, mbError)
  else
    TellUninstall(Head, mbInformation);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  case CurUninstallStep of
    usUninstall: PrepareUninstall;
    usPostUninstall: RemoveEntry;
    usDone: ShowClosingWords;
  end;
end;
