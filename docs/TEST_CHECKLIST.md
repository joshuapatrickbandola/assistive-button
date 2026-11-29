# Things to try by hand

The automated tests and the live tests run during development do not cover these. Some were never run; some could only be imitated. Tick what you have tried. If something fails, note the step, and look in `%APPDATA%\com.assistivebutton.app\app.log` (it can contain file paths, so read it before sharing).

**Before you start**

- Run one copy only: quit any other from the tray first.
- **If you uninstall, leave "Delete the application data" unticked.** It permanently deletes your settings and quick note.
- Use dummy text for anything about the clipboard or passwords.

## Installing

- [ ] **A clean setup.** On another PC, or in a new Windows account, download the installer from the release and run it. Windows should warn that it is unsigned (**More info > Run anyway**). The app should start with only a tray icon. A new account on the same PC does not show whether a new PC has everything the app needs.
- [ ] **Starting at sign-in.** Restart or sign in again. Only the tray icon should appear, and **Assistive Button** should be in Task Manager's startup list.
- [ ] **Turned off in Task Manager.** Turn it off there and restart: the app should not start, and Settings should say Windows has it off.
- [ ] **Installing over the top.** Run the installer again. Settings, quick note and startup choice should stay.
- [ ] **Uninstalling.** The app, its Start menu shortcut and its startup entry should go; the settings file and quick note should stay.

## Capture

- [ ] **Recording with the microphone.** Turn it on under Capture, record while speaking with sound playing, and check both can be heard, in time with the picture.
- [ ] **Low and High quality.** Record similar activity with each. High should give the larger, sharper file.
- [ ] **A folder you chose.** Pick it with **Choose folder**, take a screenshot and a short recording, and find both there.
- [ ] **The popup's buttons.** Try **Open** and **Show in folder**.
- [ ] **An unusable folder.** Choose a folder on a USB drive, remove the drive, then take a screenshot. The notice should say it was copied but not saved.

## Tools and system

- [ ] **Lock screen.**
- [ ] **Clipboard history with a password manager.** Copy a dummy password. It should not appear. If it does, that app does not mark its copies.
- [ ] **Clipboard history turned on from Settings.** Copy text and a picture; both should be listed. A screenshot taken by the app should be listed too.
- [ ] **Text from screen in another language,** such as Korean, chosen under Tools.
- [ ] **A Launch item made in Settings.** Add a folder, an app and a link, and open each.
- [ ] **Muted microphone.** While muted, change the default microphone in Windows: the indicator should clear and a notice appear. Also check **Hide button** while muted.
- [ ] **Brightness** and volume sliders, and the other System switches.

## Music

- [ ] **Spotify,** or your usual player: play, pause, next and previous.
- [ ] **Progress ring,** turned on under Tools while something plays.

## Button, tray and settings

- [ ] **A real fullscreen game,** and a fullscreen video in a browser: no bump, a visible button hides, the shortcut still works, and the button returns afterwards if a timer is running.
- [ ] **Pause for 1 hour,** left to run out.
- [ ] **The sliders** for hover delay, pull-out distance and absorb delay, the **Light** theme, and **Remove** for the shortcut.
- [ ] **Dragging in Settings:** an action within its group, and a drag far enough that the window has to scroll (move the pointer a little near the window's end).
- [ ] **After hours unused,** press the shortcut: see whether the button is slow to appear the first time.
- [ ] **Memory,** in Task Manager, a minute after the button was last used.

## Screens

- [ ] **A second monitor:** edges where monitors meet show no bump; the menu, captures and panels appear on the button's monitor.
- [ ] **Another display scale,** such as 125% or 150%: the button, menu and captures line up.

## For developers

- [ ] With the installed app set to start at sign-in, run `npm run tauri dev` and check the startup entry still points to the installed app.
