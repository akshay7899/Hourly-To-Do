# Hourly To-Do

A small Rust + egui Windows desktop to-do list.

## Features
- Add, complete, and delete tasks.
- Saves tasks locally as JSON under your Windows local application data folder.
- Opens a pending-task reminder after 60 minutes while the app is running.
- Snooze for 15 minutes.
- Buy Me a Coffee link: https://buymeacoffee.com/akextensions
- No account, cloud sync, ads, or subscription.

## Build a Windows installer without installing Rust on your PC
1. Create a **public** repository on GitHub and upload the contents of this folder.
2. Open **Actions** and enable workflows if GitHub asks.
3. Select **Build Windows Installer** and click **Run workflow**.
4. When it finishes, open the workflow run and download `HourlyTodo-Windows-Setup`.
5. Extract the artifact and run `HourlyTodo-Setup.exe`.

GitHub's Windows runner installs Rust and builds the app remotely. Your PC only needs the resulting installer.

To publish a public download, create a tag such as `v0.1.0` and push it; the workflow attaches the installer to a GitHub Release.

## Important limitations in this first build
- Keep the app running (minimized is fine) for reminders. Closing it stops reminders.
- The reminder interval starts when the app launches; this first version does not yet provide Windows startup registration.
- The app is not digitally signed. Windows SmartScreen may show an unfamiliar-app warning.
- This project package has not been compiled or tested on Windows in this environment. Verify the GitHub Actions build before distributing it.
