# Releasing

Releases are built, signed and published by the [Release workflow](../.github/workflows/release.yml). It runs on `main` and needs write access to the repository.

## Versions

| File | Purpose |
|---|---|
| `launcher/src-tauri/Cargo.toml`, `Cargo.lock`, `tauri.conf.json` | The launcher's version, which is also the release's |
| `engine/SCUBA_VERSION` | The engine's version. Raise it only when the engine changes: a release with the same number uses the engine already published |

## Publishing a release

1. Raise the versions above and add a section for the release to `CHANGELOG.md`. It becomes the text of the release page.
2. Run the tests and merge to `main`.
3. Start **Actions > Release > Run workflow** on `main`.

The workflow refuses a version that is already published. When it finishes, the launcher offers the update.

Do not delete earlier releases: the current one may refer to an engine that was published with one of them.

## The Scuba Hyperdrive package

The files of Scuba Hyperdrive are not in this repository. `scripts/package-hyperdrive.py` downloads each part from its author, checks it against a fixed SHA-256 and packs them unchanged. The launcher accepts only the package whose size and SHA-256 are in `launcher/src-tauri/hyper-release.json`; with `{}` there, Hyperdrive is not offered.

To change a part: edit the script, raise its `TAG`, run it, copy the `hyper-release.json` it writes to `launcher/src-tauri`, and merge. Then start **Actions > Hyperdrive package > Run workflow** on `main`, which builds the same package and publishes it on a page of its own. Do this before the launcher's own release: the Release workflow stops while the package is missing.

## How updates are trusted

Each release contains `stable.json`, which lists the current launcher and engine with their size and SHA-256, and `stable.json.sig`, its Ed25519 signature. The launcher installs only files named in a list signed with a key in `launcher/src-tauri/update-keys.txt`, and only from the repository in `launcher/src-tauri/update-repo.txt`.

The private key is stored only as the repository secret `UPDATE_KEY`. It must never be committed or shared. If it is lost, existing installations cannot receive further updates.

## File names

`Scuba-Launcher.exe` is the file to download by hand. `Scuba-Private-Launcher.exe` is the same program under the project's earlier name, and `Scuba-Private-Engine-<version>.zip` keeps that name too: launchers up to 2.1.3 only accept updates under these names.

## Setting up a fork

A fork needs its own repository address and signing key. `scripts/Set up updates.ps1 -Repo owner/name` writes both public files and creates the private key, which is then added as the secret `UPDATE_KEY`.
