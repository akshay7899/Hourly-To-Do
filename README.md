# Hourly To-Do

A lightweight Windows desktop to-do list with configurable reminders. Tasks and settings are stored locally on your PC.

## Features in version 0.2.1

- Add, complete, and delete tasks.
- Reminders can be set from **5 minutes to 4 hours** in 5-minute increments.
- Choose a snooze period from **5 to 120 minutes**.
- Adjust text size from **12 to 28 points**.
- Closing the window can hide the app in the Windows notification area (system tray) instead of exiting.
- Restore the app from the tray icon. Right-click the tray icon for **Open** and **Exit**. Tray callbacks wake the app even while its window is hidden.
- Only one app process runs at a time. Launching the Start menu shortcut again brings the existing app window back instead of creating duplicates.
- Optional launch at Windows sign-in. When enabled, the app starts hidden in the tray.
- Application, window, tray, installer, and shortcut icons are included.
- The reminder countdown starts when the first pending task is added, and changing the reminder interval restarts the countdown.
- Existing task lists from earlier versions are retained; settings are added to the same local data file.

## Important behavior

Hourly To-Do must remain running to deliver reminders. Clicking **X** hides it in the system tray when *Keep running in the system tray* is enabled. Use **Settings → Exit Hourly To-Do** or the tray menu's **Exit** command to stop the app completely. Reminders do not run after the app has been fully exited or while Windows is shut down.

When a reminder is due and there are pending tasks, the app brings its reminder window to the front and displays the incomplete tasks. It does not currently use Windows Action Center toast notifications.

## Install

Download `HourlyTodo-Setup.exe` from the GitHub Actions artifact or a GitHub Release, run it, and follow the installer. The installer creates a Start Menu shortcut and offers an optional desktop shortcut.

## Build on Windows

Install the stable Rust toolchain and Inno Setup, then run:

```powershell
cargo build --release --target x86_64-pc-windows-msvc
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer.iss
```

The installer is created at `output\HourlyTodo-Setup.exe`.

## Local data

Tasks and preferences are stored in:

`%LOCALAPPDATA%\HourlyTodo\tasks.json`

## Support

Buy Me a Coffee: https://buymeacoffee.com/akextensions
