# Releases

The server and the three libraries each have their own version. The Rust library can be 1.0 while the Android library is still a beta.

| Part | Published as | Tag |
| --- | --- | --- |
| `server` | `ghcr.io/aiyu-ayaan/dwell-server` | `server-v1.2.3` |
| `rust` | `dwell` and `dwell-contract` on crates.io, always with the same version | `rust-v1.2.3` |
| `web` | `dwell-sdk` on npm | `web-v1.2.3` |
| `android` | `io.github.aiyu-ayaan:dwell` and `dwell-feedback` on Maven Central | `android-v1.2.3` |

## Make a release

1. Get a commit into `master` whose subject starts with a marker and the parts it is for, for example `!feat(rust) !beta(web,android): follow the login of the app`. `master` takes changes through pull requests, so squash or rebase one with such a commit.

2. The workflow opens the pull request `release/next` with the new versions and changelogs. Edit the changelogs there if they read badly.
3. Merge it. All checks run, then every part is published, and gets its tag and its release on GitHub.

**A version on crates.io, npm or Maven Central can never be taken back or used again.** Until the merge nothing is published.

| Marker | From | To |
| --- | --- | --- |
| `!alpha` | not released | `0.1.0-alpha.1` |
| `!alpha` | `0.1.0-alpha.1` | `0.1.0-alpha.2` |
| `!beta` | `0.1.0-alpha.2` | `0.1.0-beta.1` |
| `!beta` | `1.4.2` | `1.4.3-beta.1` |
| `!stable` | `0.1.0-beta.2` | `0.1.0` |
| `!fix` | `1.4.2` | `1.4.3` |
| `!feat` | `1.4.2` | `1.5.0` |
| `!major` | `1.4.2` | `2.0.0` |
| `!skip` | | takes back the markers before it that are not released yet |

A marker without parts, or with an unknown part, does nothing. All markers since the last tag of a part count, and the strongest wins.

If publishing fails, the part has no tag and stays due. Run the workflow **Release** again: what is already published is left out.

## Secrets of the repository

| Secret | For |
| --- | --- |
| `CARGO_REGISTRY_TOKEN` | crates.io, may publish new crates and new versions |
| `NPM_TOKEN` | npm, may read and write packages, and goes past the second factor |
| `MAVEN_CENTRAL_USERNAME`, `MAVEN_CENTRAL_PASSWORD` | the user token of central.sonatype.com, not the login |
| `SIGNING_KEY`, `SIGNING_PASSWORD` | the private GPG key as text, and its passphrase |

The Android libraries are signed with the key `E21D 3810 EF57 FDB9 9E46 0779 F5CC 5B99 EC6D 00AC`, which is on keyserver.ubuntu.com. Its public half has to stay there, and the key is the same for every version.

The image needs none. GitHub Actions must be allowed to open pull requests (Settings, Actions, General).
