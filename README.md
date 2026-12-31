# Aperio for the reMarkable

Aperio is a calendar, task and contact app. This repository is to become its app for the
reMarkable Paper Pro Move. What Aperio does is decided in its core, which its apps for the
desktop and the phone are built on as well; it is here as the submodule `core/`.

**There is no app yet.** What is here is its foundation, and a program that shows whether the
core works on the tablet.

- Website and guides: <https://aperiocal.app>
- The core, its documentation and the issues of all of Aperio:
  <https://github.com/aperio-cal/aperio>
- The other apps: <https://github.com/aperio-cal/desktop>, <https://github.com/aperio-cal/mobile>

## The probe

`aperio-probe` does with a database of its own what the app will do with yours: it opens and
writes it, reads while it writes, is killed while it writes, and looks whether all is still
there. It also asks the network for a page. It changes nothing on the tablet: all it writes is
in `aperio-probe-data` beside it.

It needs the tablet's developer mode, and the tablet on the USB cable, awake. The program is the
artifact `aperio-probe` of the workflow "CI"; put it into a folder of that name. With `-O`, `scp`
keeps to its old protocol, which makes that folder on the tablet.

```sh
scp -O -r aperio-probe root@10.11.99.1:/home/root/
ssh root@10.11.99.1 "chmod +x aperio-probe/aperio-probe && aperio-probe/aperio-probe"
```

Restart the tablet and run the last line once more: it then says whether what it wrote is still
there. To remove it, with everything it wrote:

```sh
ssh root@10.11.99.1 rm -r /home/root/aperio-probe
```

## Check it

```sh
git clone --recurse-submodules https://github.com/aperio-cal/remarkable
cd remarkable
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## The core and the adapters

`core` points at one commit of the core. To take a newer one, run
`git submodule update --remote core`, then the checks, and commit the new pointer. A rule that
every app needs belongs in the core.

`Cargo.toml` names each adapter with a tag. They are linked into the program.

## Licence

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), as you like.
