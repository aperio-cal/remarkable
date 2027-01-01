# Aperio for the reMarkable

Aperio is a calendar, task and contact app. This repository is to become its app for the
reMarkable Paper Pro Move. What Aperio does is decided in its core, which its apps for the
desktop and the phone are built on as well; it is here as the submodule `core/`.

**This is a beginning.** The app asks for your time zone, joins the sync of your other devices,
which brings your accounts, and shows a day or a week with your appointments and tasks, as a list
or on a grid of hours, and the task list. Appointments and tasks can be written, changed and
deleted, and tasks ticked off. Accounts can be added and changed on the tablet as well, and where
it syncs. Only those that sign in on a web page (Google, Microsoft, Webex, Dropbox) have to come
from another device.

- Website and guides: <https://aperiocal.app>
- The core, its documentation and the issues of all of Aperio:
  <https://github.com/aperio-cal/aperio>
- The other apps: <https://github.com/aperio-cal/desktop>, <https://github.com/aperio-cal/mobile>

## Try it

On a computer it runs in a terminal. What can be tapped on the tablet has a number there: `2`
taps, `1 Berlin` types into the first line. A task has two numbers, as in `3/4.`: one for its
box, one that opens it. Enter alone shows what is new.

```sh
cargo run -- --text some-folder en
```

On the tablet it needs the developer mode and AppLoad, which
[Vellum](https://github.com/vellum-dev/vellum) installs. The folder that AppLoad starts is the
file of a release, and between two of them the artifact `aperio` of the workflow "CI". With the
tablet on the USB cable:

```sh
scp -O aperio.tar root@10.11.99.1:/tmp/
ssh root@10.11.99.1 tar -xf /tmp/aperio.tar -C xovi/exthome/appload
```

Then open AppLoad on the tablet, tap on "Reload" there, and on Aperio. What it keeps is in
`/home/root/.local/share/aperio`.

## How it is made

- `src/app.rs` decides what is on the screen, and `src/screen.rs` says what a screen is made of.
- `src/calendar.rs` puts the days the core lays out into words and `src/layout.rs` onto the grid of
  hours, `src/tasks.rs` the task list as the core groups it. `src/shelf.rs` is what both read a row
  with, and `src/sources.rs` lists the calendars and task lists.
- `src/settings.rs` shows what is set for all devices, as far as the tablet follows it.
- `src/accounts.rs` lists the accounts and shows the form each adapter declares (`src/form.rs`),
  `src/syncing.rs` is how the tablet syncs and `src/join.rs` how it joins. `src/page.rs` says what
  the three are to the app.
- `src/event_editor.rs` is the form of an appointment and `src/task_editor.rs` that of a task;
  `src/editor.rs` says what both are to the app. `src/repeat.rs` holds the fields of a repetition,
  and `src/pick.rs` how a day, a time or a time zone is chosen.
- `src/errand.rs` goes over the network: it takes a while, and asks where the core has a question.
- `ui/` draws that in QML, inside the tablet's own software. `src/loader.rs` is the way there. The
  display there draws no layers: what needs one ends that software (`tests/interface.rs`). A
  screen that is a little too long is drawn smaller, so that it stays on one page (`ui/Body.qml`).
- `src/text.rs` draws the same in a terminal.
- `locales/` holds what only this app says. All other texts come from the core.
- `cargo xtask bundle` makes the folder for AppLoad. All of `ui/` but `Main.qml` gets a folder no
  other version has, as the tablet keeps what it once read of an interface.
- `tests/ui` draws and taps the interface in Qt. The pictures are an artifact of "CI".

## Check it

```sh
git clone --recurse-submodules https://github.com/aperio-cal/remarkable
cd remarkable
cargo fmt -p aperio-remarkable -p remarkable-xtask -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Release it

Raise `version` in `Cargo.toml` with a pull request, then push a tag of the same version, as
`v0.1.0`. The workflow "Release" makes a draft with the file to install. Say there what is new, and
publish it.

## The core and the adapters

`core` points at one commit of the core. To take a newer one, run
`git submodule update --remote core`, then the checks, and commit the new pointer. A rule that
every app needs belongs in the core.

`Cargo.toml` names each adapter with a tag. They are linked into the program.

## Licence

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), as you like.
