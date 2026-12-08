# Design and architecture

This document describes the design and architecture of Babawus: how it is divided into layers, what each layer may do, and the rules that every change is reviewed against.

It is the baseline that later design decisions are tracked against (I-199). It describes the target design. Where the code does not follow it yet, bringing the code in line is tracked as tasks in [Now.md](../projectmgt/Now.md) or [Roadmap.md](../projectmgt/Roadmap.md). How Babawus behaves is described in [Requirements.md](../projectmgt/Requirements.md); this document describes how it is built.

## Changing the design

A change to this design is a decision. It is made the way every decision in the project is made: as an issue in Now.md, with the decision written under it as "**Decided (date):**" before anything is built. This document then changes in the same pull request, so its git history is the record of how the design has changed since the baseline.

## Three layers

To make Babawus as easy as possible to port to other platforms, it is split into three layers:

- The GUI layer (GUI)
- The core (Core)
- The platform layer (Platform)

```text
                 uses                                                 implements
  +-------+ ----------------> +-------------+------+-------------+ <---------------- +----------+
  |  GUI  |                   | G-interface | Core | P-interface |                   | Platform |
  +-------+                   +-------------+------+-------------+                   +----------+
      ^                                         ^                                          ^
      |                                         |                                          |
      +------------------------------------ App: main() -----------------------------------+
                          builds the GUI and the platform layer, and connects them to the core
```

The core is in the middle, and it owns both interfaces:

- The **G-interface** is what the core offers to a GUI.
- The **P-interface** is what the core needs from a platform.

The GUI layer uses the G-interface, and the platform layer implements the P-interface. Neither the GUI nor the platform layer knows about the other: they only meet in the **app**, a small `main()` that builds a GUI and a platform layer and connects them to the core. There is one app per supported combination, for example GTK on Linux.

Both interfaces are 100% platform agnostic. They have to be, for the core to be 100% platform agnostic.

## The core

The core contains all of Babawus's logic: versioning, the configuration, the log, the name rules, the verdicts, and what every screen shows. It is exactly the same on every platform.

### The G-interface: a presentation model

The core works out the state of each screen as plain data: what is shown, which buttons are enabled, and the texts in the user's language. The GUI draws that state, and sends back **intents**, such as "start backup" or "this stick was chosen". The core answers with the screen's new state.

So the GUI holds no logic of its own, every GUI shows the same words, and nearly all behaviour can be tested without a window.

### The P-interface: small ports

The P-interface is not one big interface but several small ones, called **ports**, one per area:

| Port | What it covers |
| --- | --- |
| Files | Reading, writing, renaming and removing files and folders, free space, and flushing a medium |
| Sticks | Listing, mounting, ejecting and formatting USB media |
| Identity | The computer's identity and name, the user, and whether the user is an administrator |
| Locations | Where the settings, the state, the autostart entry and the installed language files are |
| Clock | The current time, and how far local time is from UTC |
| Randomness | Random bytes, for example for run IDs |
| Locks | The computer lock, and whether the process holding a lock is still running |

Each port can be faked on its own, and a new platform can be brought up one port at a time.

### Concurrency

- **Long work runs in the core.** A backup, formatting a stick and counting files run on worker threads that the core starts itself, using only Rust's portable standard library. No async runtime is used.
- **Results come back as messages.** The worker sends messages, such as progress, done and error. Each GUI moves them onto its own main loop. The core knows nothing about any toolkit's event loop.
- **Cancelling** is a token that the worker checks at well-defined points, such as between files and between the chunks of a file.
- **Only fast calls are synchronous.** Anything that can block, such as a stick, the disk or a system service, is run as long work.

### Errors

The platform layer turns the operating system's errors into a small set of **domain errors** for the core, such as "medium gone", "busy", "no permission", "not supported" and "failed". The operating system's own text goes along as a detail, which is only written to stderr, with what was being done (T-205).

The GUI never sees an operating system's error. It gets verdicts and numbered messages from the core, so the user sees the same messages on every platform.

### Data at the interfaces, and names on the medium

Only plain, platform-agnostic data crosses an interface: no toolkit types and no operating system types.

File names need care, because the same stick may be used on different operating systems. Linux names are bytes, and Windows names are UTF-16 and forbid some characters and names. Names stored on the medium are therefore Unicode. The core holds one set of rules for names that every supported operating system can read, and says plainly when a source file's name can't be stored that way.

## The GUI layer

This contains all the code needed for user interaction: showing things on the screen and taking input from the keyboard and the mouse. It draws the screen states that the core gives it, and sends the user's intents back. It holds no logic of its own. There is one GUI layer per toolkit.

## The platform layer

This layer isolates the core from everything that depends on the platform: sticks, the computer's identity, where files are kept, flushing, file permissions, locks, and the operating system's errors. It implements the core's ports.

It does not wrap what Rust's standard library already does the same way on every platform, such as threads, timers and most file handling.

Platforms are grouped by **family**, and the code is shared as high up as it can be. Differences inside a family, such as which groups count as administrator, or whether a system service is there, are found at run time, by what the system can do, not by the name of the distribution. A separate module is added only where a difference can't be expressed as data.

For example:

```text
+-------------------------------+  +---------+
|             Unix              |  | Windows |
+-------------------------------+  +---------+
|  Linux (Mint, Ubuntu, Fedora) |
+-------------------------------+
```

## How the layers are enforced

Each layer is its own crate, so that Cargo itself refuses a dependency in the wrong direction:

- **The core** holds the logic and both interfaces. It depends on no GUI and no platform crate.
- **A platform crate per family** depends on the core, and implements its ports.
- **A GUI crate per toolkit** depends on the core only.
- **An app crate per supported combination** depends on the other three, and holds only `main()`.

CI checks that the core builds for every target operating system, so platform-specific code can't slip into it.

## Testing

Every layer can be tested on its own:

- **The core** has unit tests that run against fakes of its ports.
- **Each port** has a contract test suite, which runs the same tests against its fake and against every real implementation, so that a fake can't drift away from how the real thing behaves.
- **The platform layer** has integration tests on the real operating system, on the test VMs.
- **The GUI layer** has only a few smoke tests, since it holds no logic.

## Outside the layers

These are not part of the three layers, and this document does not cover them:

- **Packaging**: the `.deb`, the `.rpm`, and any later installer or zip.
- **Installing, updating and uninstalling** Babawus.
- **Desktop integration files**: the `.desktop` file, the icon and the metainfo. They are installed by the packages, and are not code.
- **The build, CI, the containers and the test VMs.**

## Non-goals

- **No plugins.** Babawus is not designed to be extended by others.
- **No platform chosen at run time.** Each app is built for one platform and one GUI.
- **No more than one GUI in one app.**

## Rules

Changes are reviewed against these rules. A rule's number never changes and is never reused.

| Rule | Why |
| --- | --- |
| **R-1** The core depends on no GUI and no platform code. | The core is the same on every platform, and can be tested without either. |
| **R-2** The GUI never calls the platform layer. Everything it needs comes through the G-interface. | A new GUI or a new platform then never needs changes in the other. |
| **R-3** The platform layer and the GUI meet only in the app's `main()`. | There is one place that decides what is built together. |
| **R-4** The P-interface is made of small ports, one per area. | Each port can be faked and ported on its own. |
| **R-5** The GUI holds no logic. It draws the screen state from the core, and sends intents back. | Behaviour is written once, tested without a window, and the same in every GUI. |
| **R-6** Translated texts come from the core. | Every GUI shows the same words. |
| **R-7** Long work runs on the core's own worker threads, reports by messages and stops on a cancel token. Only fast calls are synchronous. | The window never freezes, and no GUI has to repeat the threading. |
| **R-8** The core uses no async runtime, and knows no toolkit's event loop. | One threading model, which works with every toolkit. |
| **R-9** Operating system errors are turned into domain errors in the platform layer, and never reach the GUI. | The user sees the same messages on every platform. |
| **R-10** Only plain, platform-agnostic data crosses an interface. | Each layer can change without the others. |
| **R-11** Names on the medium are Unicode, and follow the core's rules for names every supported operating system can read. The one exception is an Ext4 stick whose setup allows names Windows can't read, which only Linux can read anyway. | A stick can be used on every supported platform. |
| **R-12** The platform layer does not wrap what Rust's standard library already does the same way on every platform. | Wrapping it adds code without making porting easier. |
| **R-13** Platforms are grouped by family. Differences inside a family are found at run time, by what the system can do, not by the distribution's name. | A new distribution or version then rarely needs new code. |
| **R-14** Each layer is its own crate, and the core builds for every target operating system. | The build, not review, catches a dependency in the wrong direction. |
| **R-15** Every port has a contract test suite, run against its fake and its real implementations. | The fakes stay honest. |
