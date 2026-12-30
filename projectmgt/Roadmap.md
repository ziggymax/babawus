# Babawus roadmap

Later releases and ideas, highest priority first. When work on one begins, its scope moves to [Now.md](Now.md) and it gets tasks there. An interim version on the way to a release is numbered as a pre-release of it, such as 1.3.0-alpha.1, and is tagged but not released.

1. **Windows,** after 2.0.0 (I-207). Built from the same code on main, with Windows' own implementation of the platform layer. To settle first:
    - **The UI toolkit**, the first decision: GTK 4 runs on Windows but is heavy to bundle and looks foreign there; another toolkit would be a second UI crate on the same `babawus-core`. A small prototype on Windows, tried with a screen reader, settles it. If GTK 4, build it with gvsbuild and MSVC, not MSYS2.
    - **Sticks** through Windows' own interfaces instead of udisks2; formatting probably needs administrator rights, which the prototype checks.
    - **Using a stick that is exFAT already, without formatting it** (decided under I-210). To design: sticks with other files on them, with several partitions, or with errors.
    - **Sticks used on both Linux and Windows:** names Windows doesn't allow, paths in the configuration, and how computers and accounts are identified.
    - **Development:** two Windows guests under libvirt, one with the build tools and a clean one for the package; CI on GitHub's Windows runner.
    - **The package:** zip or installer, and signing.
2. **Accessible names** for the widgets in every language, so that a screen reader can say what each is (T-177).
3. **"Check this medium"**, for example with stored checksums (T-027).
4. **Detect moved files**, so they aren't stored twice. An APT repository, so that updates arrive through the Update Manager, could come at the same time (T-028).
