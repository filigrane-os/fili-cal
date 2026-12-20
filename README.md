# Agenda (fili-cal)

<p align="center"><img src="docs/screenshot.png" alt="Agenda: the week view with events and reminders" width="820"></p>

The calendar and the reminders of [Filigrane](https://github.com/filigrane-os/filigrane), in one list: a reminder is an event
with an alert at its start. A Qt Quick window in the style of iCal, a little more modern.

## Features

**Views and navigation**
- Day, week, month, year and list views; week numbers, work week, "+n more" in a full day.
- Sidebar with a small month and what comes next; it folds to a rail (Ctrl+B, by itself below 900 px).
- Search.

**Writing events**
- One-line quick add (`tomorrow 14:30 Dentist`, `+30m Take the bread out`).
- Drag to create, move and resize (Alt copies, Esc cancels), also in the month view and over several days.
- Move, shorten, lengthen and select from the keyboard; copy, paste, duplicate, mark done, delete; undo and redo.
- A card to read an event, a form to edit it: repeat rules, time zone, several alerts, attachments, guests suggested from the
  address book, notes of several lines with links, place suggestions.
- Several calendars, in the colours of the theme.

**Alerts and meetings**
- Notifications with Snooze (10 minutes or 1 hour), Open and Join; alerts missed during a suspend are grouped.
- Travel time before an event; the hour of the alert of an all-day event.
- Join button for Teams, Meet, Zoom and Webex links (Ctrl+J, `fili-cal join`).

**With the other applications**
- Print a view (through Épreuve), Share an event (Facteur, Conversations, Bluetooth, LocalSend).
- Invitations received in Facteur are answered with Accept, Maybe or Decline; "Add to Agenda" from a message.
- Birthdays of Rolodex as a calendar; dates of Carnet notes as events; the clock of the fili-bar shows what comes next with
  Join.

**Files, accounts, scripts**
- Events are iCalendar files, one folder per calendar in `~/.local/share/filigrane/calendar/` (one `.ics` each): readable by any
  calendar program. Recurrence rules (`BYDAY`, `BYSETPOS`…), time zones, several alarms and the properties Agenda does not use are
  read and written back without loss.
- **Accounts without a daemon**: CalDAV (Nextcloud, Fastmail, iCloud, any server; push and pull with `ETag`s, password in the
  keyring) and read-only subscriptions by link (Proton, Google's secret address, any `.ics`), both through `curl`, started by
  `fili-cal tick`. Import and export of `.ics`, and Agenda is the handler of `text/calendar` and `webcal:`.
- No daemon: the fili-bar runs `fili-cal tick` every minute (alerts, fetches that are due, the file read by the clock card).
- The same program is the command line: `fili-cal add|quick|edit|rm|done|show|list|next|free|calendar|import|export|undo|redo|tick`
  (see `src/cli.rs`); Lia uses it to add and read events and to find free time (`shell/lia/fili-cal.md`).
- `fili-cal ctl action NAME` drives the open window (its menu in the fili-bar is `shell/appmenu/fili-cal.json`); the window tells
  `fili-context` what it shows.
- Settings: `~/.config/filigrane/fili-cal.toml`, section `[agenda]` ("Settings…" creates it with every key commented).
- Network: the place field suggests real places as you type by sending that text to a Photon server (OpenStreetMap data,
  `photon.komoot.io` by default). A line under the field says so, and the compass button next to it turns this off
  (`place_suggestions = false`); `place_search` points to another server, or `"none"`. Nothing else is sent anywhere except the
  calendars you subscribe to or connect.
- `fili-cal --new JSON`, `--goto DATE`, `--view NAME` open the window where you want it.
- Settings of `[agenda]`: first day of the week, 12 or 24 hours, default length and alert, first hour shown, work week, week
  numbers, travel time, place suggestions and their server.

## On the Filigrane desktop

- The whole menu of the window, shortcuts included, in the global menu of the fili-bar.
- **`ctl`**: `fili-cal ctl …` drives the open window with named commands, listed in `shell/ctl/` (`fili-api show fili-cal`) and
  checked against the code by the CI. Scripts and the assistant call a command by its name instead of reading screenshots or
  simulating keystrokes: faster, more reliable, and far fewer tokens.
- **Lia** (optional): the button of the header, "Ask Lia…" in the menu or Mod+Ctrl+Y opens a session scoped to this
  application, which already knows its commands.
- Named themes, light, dark and accent followed live; header and status bar can be hidden; window buttons, window actions
  panel and Minimize.
- Debug panel (Ctrl+Shift+L) and log; a real bug becomes an incident (nothing is reported without your agreement).
- About card, French translation, optional settings in `~/.config/filigrane/fili-cal.toml`.

## Build

```
make dev && make run        # fast build, QML read from the sources
make test                   # unit tests, the check of the bar menu, translations, the control catalog
make test-window            # drives the window offscreen through `fili-cal ctl` (after make dev)
sudo make install           # PREFIX=/usr for a package
fili-cal --view month --shot agenda.png     # picture of the window without a screen (QT_QPA_PLATFORM=offscreen)
```

GPL-3.0-or-later. The interface comes from the [fili-ui](https://github.com/filigrane-os/fili-ui) kit.

## Weight

Measured on each release, the window open and idle (resident memory, CPU averaged over 10 s).

| Version | Window RAM (RSS) | CPU idle |
|---|---|---|
| 0.2.2 | 122 MB | 1.0 % (just opened) |
| 0.8.0 | 198 MB | 0.9 % (open for 1.5 h) |
