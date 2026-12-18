# Hourly To-Do v0.2.1 bug fixes

This source update addresses three reported problems:

1. **Repeated Start-menu launches:** a Windows named mutex enforces one running instance. A second launch signals the existing process to restore its window and then exits.
2. **Tray Open/Exit menu responsiveness:** tray and menu callbacks send actions to the UI and request a repaint, rather than relying on polling alone while the window is hidden.
3. **Reminders while hidden:** a lightweight one-second repaint worker keeps the egui timer loop awake when the main window is hidden in the notification area. The reminder countdown also starts when the first pending task is added.

Reminders appear as an in-app reminder window after Hourly To-Do brings its main window back. This build does not add Windows Action Center toast notifications.

## Build verification

The source was not compiled in this environment because the Rust toolchain is not installed here. Use the repository's GitHub Actions workflow to build the Windows installer and confirm that the run succeeds before distributing it.
