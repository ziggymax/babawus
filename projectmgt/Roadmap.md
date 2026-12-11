# Babawus roadmap

Later releases and ideas, highest priority first. When work on one begins, its scope moves to [Now.md](Now.md) and it gets tasks there. An interim version on the way to a release is numbered as a pre-release of it, such as 1.3.0-alpha.1, and is tagged but not released.

1. **Windows.** Built from the same code on main, with Windows' own implementation of the platform layer. To settle first:
    - **The UI toolkit**, the first decision: GTK 4 runs on Windows but is heavy to bundle and looks foreign there; another toolkit would be a second UI crate on the same `babawus-core`. If GTK 4, build it with gvsbuild and MSVC, not MSYS2.
    - **Sticks** through Windows' own interfaces instead of udisks2; formatting needs administrator rights; exFAT only.
    - **Sticks used on both Linux and Windows:** names Windows doesn't allow, paths in the configuration, and how computers and accounts are identified.
    - **Development:** two Windows guests under libvirt, one with the build tools and a clean one for the package; CI on GitHub's Windows runner.
    - **The package:** zip or installer, and signing.
2. **Accessible names** for the widgets in every language, so that a screen reader can say what each is (T-177).
3. **"Check this medium"**, for example with stored checksums (T-027).
4. **Detect moved files**, so they aren't stored twice. An APT repository, so that updates arrive through the Update Manager, could come at the same time (T-028).
5. **Enter in Help's search after the focus comes back:** on Ubuntu 26.04 and Fedora 45 (GNOME, Wayland), Enter and Shift+Enter stop going to the next and the match before once the focus has left the window and come back; the ↑ and ↓ buttons still work, and typing the search again mends it. Not seen on Mint. Find out whether it is Babawus, GTK or the input method, also outside a VM (T-223).
6. **One order for the log:** oldest first, top to bottom, everywhere, as the log file is. The history shown without Advanced has the newest at the top, while "Show log" under Advanced has it at the bottom; the history should open scrolled to the newest at the bottom instead (T-221).
7. **Seconds in times shown:** the last backup's time, and the suggested name of a folder to restore into, which otherwise repeats within the same minute (T-222).
